// SPDX-License-Identifier: AGPL-3.0-or-later
//! Tauri backend: exposes the GA300 (via `icatch-ptpip`) to the web UI.
//!
//! The camera library is blocking, so every command runs on a blocking thread
//! and holds the session lock only for the duration of one exchange.

mod live;
mod merge;
mod tracks;

use icatch_ptpip::Camera;
use icatch_ptpip::client::mode;
use icatch_ptpip::ftp::Ftp;
use icatch_ptpip::ptp::{self, PropForm, PropValue, PtpError};
use icatch_ptpip::ptpip;
use serde::Serialize;
use serde_json::Value;
use std::net::{Shutdown, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Emitter, Manager};

/// Settings shown in the UI, in display order. Only those the camera reports
/// as supported are returned.
const SETTINGS: &[u16] = &[
    0xD605, // video size / fps
    0x5003, // photo size
    0xD724, // image stabilisation
    0x5005, // white balance
    0x500F, // ISO
    0xD723, // exposure compensation (the vendor app uses this, not 0x5010)
    0xD727, // wind noise reduction
    0xD725, // video file length (loop)
    0xD726, // fast-motion movie
    0xD615, // slow motion
    0x5012, // self-timer
    0x5018, // burst
    0x501B, // timelapse interval
    0x501A, // timelapse duration
    0xD606, // light frequency
    0xD607, // date stamp
    0xD720, // screen saver
];

struct Session {
    id: u64,
    host: String,
    cam: Camera,
    events: TcpStream,
    properties: Vec<u16>,
}

#[derive(Default)]
struct AppState {
    session: Mutex<Option<Session>>,
    /// Stop flag of the running live view, if any.
    live: Mutex<Option<Arc<AtomicBool>>>,
    /// Cancel flag of the running file download, if any.
    transfer: Mutex<Option<Arc<AtomicBool>>>,
    /// Cancel flag of the running video merge, if any.
    merge: Mutex<Option<Arc<AtomicBool>>>,
    next_id: AtomicU64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConnectInfo {
    model: String,
    firmware: String,
    clock: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    mode: u16,
    recording: bool,
    battery: Option<u8>,
    free_bytes: Option<u64>,
    max_bytes: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Setting {
    code: u16,
    writable: bool,
    current: Value,
    options: Vec<Value>,
    range: Option<[Value; 3]>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CameraEvent {
    code: u16,
    name: &'static str,
    params: Vec<u32>,
}

fn to_json(v: &PropValue) -> Value {
    match v {
        PropValue::Int(i) => Value::from(*i),
        PropValue::Uint(u) => Value::from(*u),
        PropValue::Str(s) => Value::from(s.clone()),
    }
}

fn from_json(datatype: u16, v: &Value) -> Result<PropValue, String> {
    let text = match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        other => return Err(format!("unsupported value: {other}")),
    };
    PropValue::parse(datatype, &text).map_err(|e| e.to_string())
}

fn prop_string(cam: &mut Camera, code: u16) -> String {
    match cam.get_prop(code, ptp::DT_STR) {
        Ok(PropValue::Str(s)) => s,
        _ => String::new(),
    }
}

/// Runs `f` on the current session in a blocking thread. A network error
/// ends the session and tells the UI.
async fn with_session<T, F>(app: AppHandle, f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(&mut Session) -> ptp::Result<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut guard = state.session.lock().map_err(|e| e.to_string())?;
        let session = guard.as_mut().ok_or("not connected")?;
        match f(session) {
            Ok(v) => Ok(v),
            Err(PtpError::Io(e)) => {
                if let Some(s) = guard.take() {
                    let _ = s.events.shutdown(Shutdown::Both);
                }
                let _ = app.emit("camera-disconnected", e.to_string());
                Err(format!("connection lost: {e}"))
            }
            Err(e) => Err(e.to_string()),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Connects, opens a session and, if `local_time` is given
/// (`YYYYMMDDThhmmss`, the device's local clock), sets the camera clock.
#[tauri::command]
async fn connect(
    app: AppHandle,
    host: String,
    local_time: Option<String>,
) -> Result<ConnectInfo, String> {
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app2.state::<AppState>();
        if let Some(old) = state.session.lock().map_err(|e| e.to_string())?.take() {
            let _ = old.events.shutdown(Shutdown::Both);
        }

        let (mut cam, events) = Camera::connect(&host, "GA300Lab").map_err(|e| e.to_string())?;
        cam.set_timeout(Duration::from_secs(10))
            .map_err(|e| e.to_string())?;
        let info = cam.device_info().map_err(|e| e.to_string())?;
        cam.open_session().map_err(|e| e.to_string())?;

        let mut clock = None;
        if let Some(t) = local_time {
            let dt = chrono::NaiveDateTime::parse_from_str(&t, "%Y%m%dT%H%M%S")
                .map_err(|e| e.to_string())?;
            cam.set_datetime(&dt).map_err(|e| e.to_string())?;
            clock = Some(prop_string(&mut cam, 0x5011));
        }
        let model = prop_string(&mut cam, 0x501E);
        let firmware = prop_string(&mut cam, 0x501F);

        let id = state.next_id.fetch_add(1, Ordering::SeqCst);
        let mut reader = events.try_clone().map_err(|e| e.to_string())?;
        let app3 = app2.clone();
        std::thread::spawn(move || {
            while let Ok(e) = ptpip::read_event(&mut reader) {
                let _ = app3.emit(
                    "camera-event",
                    CameraEvent {
                        code: e.code,
                        name: ptp::event_name(e.code),
                        params: e.params,
                    },
                );
            }
            // The event channel closed: if this session is still the current
            // one, the camera went away (Wi-Fi off, out of range, power off).
            let state = app3.state::<AppState>();
            let mut lost = false;
            if let Ok(mut g) = state.session.lock()
                && g.as_ref().is_some_and(|s| s.id == id)
            {
                g.take();
                lost = true;
            }
            if lost {
                let _ = app3.emit("camera-disconnected", "event channel closed");
            }
        });

        *state.session.lock().map_err(|e| e.to_string())? = Some(Session {
            id,
            host: host.clone(),
            cam,
            events,
            properties: info.properties,
        });
        Ok(ConnectInfo {
            model,
            firmware,
            clock,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The address to suggest in the connection form. Sends nothing.
#[tauri::command]
fn guess_host() -> String {
    icatch_ptpip::discover::guess()
}

/// Looks for the camera on the networks of this device. With `scan`, if the
/// likely addresses do not answer, the whole local network is tried.
#[tauri::command]
async fn find_camera(scan: bool) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if icatch_ptpip::discover::local_addresses().is_empty() {
            return Err("not connected to any Wi-Fi or local network".to_string());
        }
        Ok(
            icatch_ptpip::discover::find(scan, Duration::from_millis(700))
                .into_iter()
                .map(|a| a.to_string())
                .collect(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn disconnect(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        stop_live(&state);
        if let Ok(g) = state.transfer.lock()
            && let Some(f) = g.as_ref()
        {
            f.store(true, Ordering::Relaxed);
        }
        if let Some(s) = state.session.lock().map_err(|e| e.to_string())?.take() {
            let _ = s.events.shutdown(Shutdown::Both);
            // Camera's Drop closes the PTP session.
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn stop_live(state: &AppState) {
    if let Ok(mut g) = state.live.lock()
        && let Some(flag) = g.take()
    {
        flag.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Starts the live view. Frames arrive on `on_frame` (see `live.rs`); the
/// event `live-ended` is emitted when the stream stops by itself.
#[tauri::command]
async fn live_start(
    app: AppHandle,
    width: u32,
    height: u32,
    on_frame: Channel<InvokeResponseBody>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let host = state
            .session
            .lock()
            .map_err(|e| e.to_string())?
            .as_ref()
            .map(|s| s.host.clone())
            .ok_or("not connected")?;
        stop_live(&state);
        let stream = live::open(&host, width, height)?;
        let stop = Arc::new(AtomicBool::new(false));
        *state.live.lock().map_err(|e| e.to_string())? = Some(stop.clone());
        let app2 = app.clone();
        std::thread::spawn(move || {
            let reason = live::run(stream, stop.clone(), |m| {
                on_frame.send(InvokeResponseBody::Raw(m)).is_ok()
            });
            // Clear the handle only if it is still ours.
            let state = app2.state::<AppState>();
            if let Ok(mut g) = state.live.lock()
                && g.as_ref().is_some_and(|f| Arc::ptr_eq(f, &stop))
            {
                g.take();
            }
            let _ = app2.emit("live-ended", reason);
        });
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn live_stop(app: AppHandle) {
    stop_live(&app.state::<AppState>());
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteFile {
    name: String,
    path: String,
    size: u64,
    /// Date as the camera's FTP server prints it, e.g. `Dec 12 17:36`.
    date: String,
    /// `video` or `photo`.
    kind: &'static str,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct FileProgress {
    path: String,
    done: u64,
    total: u64,
}

fn session_host(state: &AppState) -> Result<String, String> {
    state
        .session
        .lock()
        .map_err(|e| e.to_string())?
        .as_ref()
        .map(|s| s.host.clone())
        .ok_or_else(|| "not connected".to_string())
}

/// Photos and videos on the camera's card, newest first (the camera numbers
/// files upward). Uses its own FTP connection.
#[tauri::command]
async fn files_list(app: AppHandle) -> Result<Vec<RemoteFile>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let host = session_host(&app.state::<AppState>())?;
        let mut ftp = Ftp::connect(&host).map_err(|e| e.to_string())?;
        let all = ftp.walk("/").map_err(|e| e.to_string())?;
        ftp.quit();
        let mut out: Vec<RemoteFile> = all
            .into_iter()
            .filter_map(|e| {
                let kind = match ga300_geo::media::kind_of(std::path::Path::new(&e.name))? {
                    ga300_geo::media::Kind::Photo => "photo",
                    ga300_geo::media::Kind::Video => "video",
                };
                Some(RemoteFile {
                    name: e.name,
                    path: e.path,
                    size: e.size,
                    date: e.date,
                    kind,
                })
            })
            .collect();
        out.reverse();
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Downloads one file into `<Downloads>/GA300Lab/files` and returns its path.
/// Progress is emitted as `file-progress`; a partial file is resumed.
#[tauri::command]
async fn file_download(app: AppHandle, path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let host = session_host(&state)?;
        let name = std::path::Path::new(&path)
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("bad file name")?
            .to_string();
        let dir = files_dir(&app)?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let dest = dir.join(&name);

        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut g = state.transfer.lock().map_err(|e| e.to_string())?;
            if g.is_some() {
                return Err("another download is running".to_string());
            }
            *g = Some(cancel.clone());
        }
        let result = (|| {
            let mut ftp = Ftp::connect(&host).map_err(|e| e.to_string())?;
            let mut last = std::time::Instant::now() - Duration::from_secs(1);
            let r = ftp.download_with(&path, &dest, |done, total| {
                if last.elapsed() >= Duration::from_millis(300) || done == total {
                    last = std::time::Instant::now();
                    let _ = app.emit(
                        "file-progress",
                        FileProgress {
                            path: path.clone(),
                            done,
                            total,
                        },
                    );
                }
                !cancel.load(Ordering::Relaxed)
            });
            match r {
                Ok(_) => {
                    ftp.quit();
                    Ok(dest.display().to_string())
                }
                Err(icatch_ptpip::ftp::FtpError::Io(e))
                    if e.kind() == std::io::ErrorKind::Interrupted =>
                {
                    Err("cancelled".to_string())
                }
                Err(e) => Err(e.to_string()),
            }
        })();
        if let Ok(mut g) = state.transfer.lock() {
            g.take();
        }
        result
    })
    .await
    .map_err(|e| e.to_string())?
}

/// `<Downloads>/GA300Lab/files`: where downloads from the camera go.
fn files_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.state::<TrackState>()
        .tracks_dir
        .parent()
        .map(|p| p.join("files"))
        .ok_or_else(|| "no download folder".to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FfmpegStatus {
    available: bool,
    version: Option<String>,
}

/// Whether videos can be joined here: needs `ffmpeg` on this computer
/// (not possible on phones).
#[tauri::command]
fn ffmpeg_status() -> FfmpegStatus {
    let found = if cfg!(mobile) {
        None
    } else {
        merge::find_ffmpeg()
    };
    FfmpegStatus {
        available: found.is_some(),
        version: found.map(|(_, v)| v),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LocalVideo {
    name: String,
    size: u64,
}

/// Videos already downloaded from the camera, by name.
#[tauri::command]
fn local_videos(app: AppHandle) -> Result<Vec<LocalVideo>, String> {
    let dir = files_dir(&app)?;
    let mut out: Vec<LocalVideo> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter(|e| {
                    ga300_geo::media::kind_of(&e.path()) == Some(ga300_geo::media::Kind::Video)
                })
                .filter_map(|e| {
                    Some(LocalVideo {
                        name: e.file_name().into_string().ok()?,
                        size: e.metadata().ok()?.len(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct MergeProgress {
    fraction: Option<f64>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct MergeDone {
    path: Option<String>,
    error: Option<String>,
}

/// Joins the downloaded videos `names` (in this order) into one file in
/// `<Downloads>/GA300Lab/merged`, converting as the preset says. Progress
/// comes as `merge-progress`, the end as `merge-done`.
#[tauri::command]
async fn merge_start(
    app: AppHandle,
    names: Vec<String>,
    preset: String,
    output: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let preset = merge::preset(&preset).ok_or("unknown format")?;
        let (ffmpeg, _) = merge::find_ffmpeg().ok_or("ffmpeg is not installed")?;
        let dir = files_dir(&app)?;
        let mut inputs = Vec::new();
        for n in &names {
            // Names only: nothing outside the downloads folder.
            if std::path::Path::new(n).file_name().and_then(|s| s.to_str()) != Some(n.as_str()) {
                return Err(format!("bad file name: {n}"));
            }
            let p = dir.join(n);
            if !p.is_file() {
                return Err(format!("{n} is not downloaded"));
            }
            inputs.push(p);
        }
        if inputs.is_empty() {
            return Err("choose at least one video".to_string());
        }
        let out_dir = dir.parent().ok_or("no folder")?.join("merged");
        std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
        let out = merge::output_path(&out_dir, &output, preset.ext);

        let state = app.state::<AppState>();
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut g = state.merge.lock().map_err(|e| e.to_string())?;
            if g.is_some() {
                return Err("another merge is running".to_string());
            }
            *g = Some(cancel.clone());
        }
        let app2 = app.clone();
        std::thread::spawn(move || {
            let mut last = std::time::Instant::now() - Duration::from_secs(1);
            let r = merge::run(&ffmpeg, &inputs, preset, &out, &cancel, |fraction| {
                if last.elapsed() >= Duration::from_millis(300) {
                    last = std::time::Instant::now();
                    let _ = app2.emit("merge-progress", MergeProgress { fraction });
                }
            });
            if let Ok(mut g) = app2.state::<AppState>().merge.lock() {
                g.take();
            }
            let done = match r {
                Ok(()) => MergeDone {
                    path: Some(out.display().to_string()),
                    error: None,
                },
                Err(e) => MergeDone {
                    path: None,
                    error: Some(e),
                },
            };
            let _ = app2.emit("merge-done", done);
        });
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn merge_cancel(app: AppHandle) {
    if let Ok(g) = app.state::<AppState>().merge.lock()
        && let Some(f) = g.as_ref()
    {
        f.store(true, Ordering::Relaxed);
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeleteResult {
    path: String,
    error: Option<String>,
}

/// Only photos and videos in the card's folders may be deleted: a path made
/// of plain components, no hidden folders and no `..`.
fn deletable(path: &str) -> bool {
    path.starts_with('/')
        && !path
            .split('/')
            .skip(1)
            .any(|c| c.is_empty() || c == ".." || c.starts_with('.'))
        && ga300_geo::media::kind_of(std::path::Path::new(path)).is_some()
}

/// Deletes files from the card, one by one, and reports each result.
/// Irreversible; refused while recording.
#[tauri::command]
async fn files_delete(app: AppHandle, paths: Vec<String>) -> Result<Vec<DeleteResult>, String> {
    let recording =
        with_session(app.clone(), |s| Ok(s.cam.camera_mode()? == mode::VIDEO_ON)).await?;
    if recording {
        return Err("recording in progress".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let host = session_host(&app.state::<AppState>())?;
        let mut ftp = Ftp::connect(&host).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for path in paths {
            let error = if !deletable(&path) {
                Some("not a photo or video on the card".to_string())
            } else {
                ftp.delete(&path).err().map(|e| e.to_string())
            };
            out.push(DeleteResult { path, error });
        }
        ftp.quit();
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LocalFile {
    name: String,
    size: u64,
}

/// Files already downloaded from the camera (name and size), to mark them.
#[tauri::command]
fn local_files(app: AppHandle) -> Result<Vec<LocalFile>, String> {
    let dir = files_dir(&app)?;
    Ok(std::fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter_map(|e| {
                    Some(LocalFile {
                        name: e.file_name().into_string().ok()?,
                        size: e.metadata().ok()?.len(),
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

#[tauri::command]
fn file_cancel(app: AppHandle) {
    if let Ok(g) = app.state::<AppState>().transfer.lock()
        && let Some(f) = g.as_ref()
    {
        f.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
async fn status(app: AppHandle) -> Result<Status, String> {
    with_session(app, |s| {
        let mode = s.cam.camera_mode()?;
        let battery = s.cam.battery_level().ok();
        let card = s.cam.card_info().ok();
        Ok(Status {
            mode,
            recording: mode == mode::VIDEO_ON,
            battery,
            free_bytes: card.as_ref().map(|c| c.free_bytes),
            max_bytes: card.as_ref().map(|c| c.max_capacity),
        })
    })
    .await
}

#[tauri::command]
async fn rec_start(app: AppHandle) -> Result<u16, String> {
    with_session(app, |s| {
        s.cam.start_recording()?;
        s.cam.camera_mode()
    })
    .await
}

#[tauri::command]
async fn rec_stop(app: AppHandle) -> Result<u16, String> {
    with_session(app, |s| {
        s.cam.stop_recording()?;
        s.cam.camera_mode()
    })
    .await
}

/// "video" or "photo".
#[tauri::command]
async fn set_mode(app: AppHandle, target: String) -> Result<u16, String> {
    let m = match target.as_str() {
        "video" => mode::VIDEO_OFF,
        "photo" => mode::CAMERA,
        other => return Err(format!("unknown mode: {other}")),
    };
    with_session(app, move |s| {
        if s.cam.camera_mode()? == mode::VIDEO_ON {
            return Err(PtpError::Protocol("recording in progress".into()));
        }
        s.cam.set_camera_mode(m)?;
        s.cam.camera_mode()
    })
    .await
}

/// Takes a photo, switching to photo mode first if needed.
#[tauri::command]
async fn capture(app: AppHandle) -> Result<(), String> {
    with_session(app, |s| {
        let m = s.cam.camera_mode()?;
        if m == mode::VIDEO_ON {
            return Err(PtpError::Protocol("recording in progress".into()));
        }
        if m != mode::CAMERA {
            s.cam.set_camera_mode(mode::CAMERA)?;
            std::thread::sleep(Duration::from_millis(500));
        }
        s.cam.capture()
    })
    .await
}

#[tauri::command]
async fn settings(app: AppHandle) -> Result<Vec<Setting>, String> {
    with_session(app, |s| {
        let mut out = Vec::new();
        for &code in SETTINGS {
            if !s.properties.contains(&code) {
                continue;
            }
            let Ok(d) = s.cam.prop_desc(code) else {
                continue;
            };
            let (options, range) = match &d.form {
                PropForm::Enum(v) => {
                    let mut opts: Vec<Value> = Vec::new();
                    for x in v.iter().map(to_json) {
                        if !opts.contains(&x) {
                            opts.push(x);
                        }
                    }
                    (opts, None)
                }
                PropForm::Range { min, max, step } => {
                    (vec![], Some([to_json(min), to_json(max), to_json(step)]))
                }
                PropForm::None => (vec![], None),
            };
            out.push(Setting {
                code,
                writable: d.writable,
                current: to_json(&d.current),
                options,
                range,
            });
        }
        Ok(out)
    })
    .await
}

#[tauri::command]
async fn set_setting(app: AppHandle, code: u16, value: Value) -> Result<Value, String> {
    if matches!(code, 0xD801 | 0xD83E) {
        return Err("refusing to write the firmware file property".into());
    }
    with_session(app, move |s| {
        let d = s.cam.prop_desc(code)?;
        let v = from_json(d.datatype, &value).map_err(PtpError::Protocol)?;
        s.cam.set_prop(code, d.datatype, &v)?;
        Ok(to_json(&s.cam.get_prop(code, d.datatype)?))
    })
    .await
}

// ---- GPS track recording -------------------------------------------------

struct TrackState {
    recorder: Mutex<Option<tracks::Recorder>>,
    /// Live recordings (app data, not user-visible).
    live_dir: PathBuf,
    /// Finished GPX files: `<Downloads>/GA300Lab/tracks`.
    tracks_dir: PathBuf,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TrackStatus {
    recording: bool,
    points: usize,
    folder: String,
}

fn track_status_of(st: &TrackState) -> Result<TrackStatus, String> {
    let r = st.recorder.lock().map_err(|e| e.to_string())?;
    Ok(TrackStatus {
        recording: r.is_some(),
        points: r.as_ref().map_or(0, |r| r.points),
        folder: st.tracks_dir.display().to_string(),
    })
}

#[tauri::command]
fn track_status(st: tauri::State<'_, TrackState>) -> Result<TrackStatus, String> {
    track_status_of(&st)
}

#[tauri::command]
fn track_start(st: tauri::State<'_, TrackState>) -> Result<TrackStatus, String> {
    {
        let mut r = st.recorder.lock().map_err(|e| e.to_string())?;
        if r.is_none() {
            *r = Some(tracks::Recorder::start(&st.live_dir).map_err(|e| e.to_string())?);
        }
    }
    track_status_of(&st)
}

/// Appends points; returns the total number of points kept so far.
#[tauri::command]
fn track_add(
    st: tauri::State<'_, TrackState>,
    points: Vec<tracks::PointIn>,
) -> Result<usize, String> {
    let mut r = st.recorder.lock().map_err(|e| e.to_string())?;
    let rec = r.as_mut().ok_or("not recording")?;
    rec.add(&points).map_err(|e| e.to_string())?;
    Ok(rec.points)
}

/// Stops and writes the GPX; `None` if no point was recorded.
#[tauri::command]
fn track_stop(st: tauri::State<'_, TrackState>) -> Result<Option<tracks::TrackFile>, String> {
    let rec = st.recorder.lock().map_err(|e| e.to_string())?.take();
    match rec {
        Some(r) => r.finish(&st.tracks_dir).map_err(|e| e.to_string()),
        None => Ok(None),
    }
}

#[tauri::command]
fn track_list(st: tauri::State<'_, TrackState>) -> Vec<tracks::TrackFile> {
    tracks::list(&st.tracks_dir)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Opens links (release page, APK download) in the system browser.
    let builder = tauri::Builder::default().plugin(tauri_plugin_opener::init());
    // The plugin only works on Android and iOS; desktop uses the webview's
    // geolocation, if any.
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_geolocation::init());
    // Automatic updates, always confirmed by the user (desktop only: Android
    // gets a notice that opens the new APK in the browser).
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init());
    builder
        .manage(AppState::default())
        .setup(|app| {
            let paths = app.path();
            let live_dir = paths.app_data_dir()?.join("live-tracks");
            let tracks_dir = paths
                .download_dir()
                .or_else(|_| paths.home_dir())
                .or_else(|_| paths.app_data_dir())?
                .join("GA300Lab")
                .join("tracks");
            tracks::recover(&live_dir, &tracks_dir);
            app.manage(TrackState {
                recorder: Mutex::new(None),
                live_dir,
                tracks_dir,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            connect,
            guess_host,
            find_camera,
            disconnect,
            live_start,
            live_stop,
            files_list,
            file_download,
            file_cancel,
            files_delete,
            local_files,
            ffmpeg_status,
            local_videos,
            merge_start,
            merge_cancel,
            status,
            rec_start,
            rec_stop,
            set_mode,
            capture,
            settings,
            set_setting,
            track_status,
            track_start,
            track_add,
            track_stop,
            track_list
        ])
        .run(tauri::generate_context!())
        .expect("error while running GA300Lab");
}

#[cfg(test)]
mod delete_tests {
    use super::deletable;

    #[test]
    fn only_plain_media_paths_can_be_deleted() {
        assert!(deletable("/JPG/20261212_173640.JPG"));
        assert!(deletable("/VIDEO/clip.mov"));
        assert!(!deletable("JPG/a.JPG"));
        assert!(!deletable("/JPG/../a.JPG"));
        assert!(!deletable("/.Trash-1000/files/a.JPG"));
        assert!(!deletable("/JPG//a.JPG"));
        assert!(!deletable("/JPG/notes.txt"));
        assert!(!deletable("/"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_roundtrip() {
        assert_eq!(
            from_json(ptp::DT_STR, &Value::from("1920x1080 30")).unwrap(),
            PropValue::Str("1920x1080 30".into())
        );
        assert_eq!(
            from_json(ptp::DT_UINT16, &Value::from(17)).unwrap(),
            PropValue::Uint(17)
        );
        assert_eq!(
            from_json(ptp::DT_INT16, &Value::from(-1000)).unwrap(),
            PropValue::Int(-1000)
        );
        assert_eq!(to_json(&PropValue::Int(-2000)), Value::from(-2000));
        assert!(from_json(ptp::DT_UINT8, &Value::Bool(true)).is_err());
    }
}
