// SPDX-License-Identifier: AGPL-3.0-or-later
//! Tauri backend: exposes the GA300 (via `icatch-ptpip`) to the web UI.
//!
//! The camera library is blocking, so every command runs on a blocking thread
//! and holds the session lock only for the duration of one exchange.

use icatch_ptpip::Camera;
use icatch_ptpip::client::mode;
use icatch_ptpip::ptp::{self, PropForm, PropValue, PtpError};
use icatch_ptpip::ptpip;
use serde::Serialize;
use serde_json::Value;
use std::net::{Shutdown, TcpStream};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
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
    cam: Camera,
    events: TcpStream,
    properties: Vec<u16>,
}

#[derive(Default)]
struct AppState {
    session: Mutex<Option<Session>>,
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

#[tauri::command]
async fn disconnect(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        if let Some(s) = state.session.lock().map_err(|e| e.to_string())?.take() {
            let _ = s.events.shutdown(Shutdown::Both);
            // Camera's Drop closes the PTP session.
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            connect,
            disconnect,
            status,
            rec_start,
            rec_stop,
            set_mode,
            capture,
            settings,
            set_setting
        ])
        .run(tauri::generate_context!())
        .expect("error while running GA300Lab");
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
