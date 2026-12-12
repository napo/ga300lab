// SPDX-License-Identifier: AGPL-3.0-or-later
//! `ga300`: command-line control of the Wolfang GA300 action camera over Wi-Fi.

mod i18n;

use i18n::{Lang, Texts, fill};
use icatch_ptpip::client::mode;
use icatch_ptpip::ftp::Ftp;
use icatch_ptpip::ptp::{self, PropValue, event_name, op_name, parse_int, response_name};
use icatch_ptpip::{Camera, DEFAULT_HOST, ptpip};
use std::path::PathBuf;
use std::time::{Duration, Instant};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let lang = take_lang(&mut args).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        std::process::exit(2);
    });
    let t = lang.t();
    if let Err(e) = run(args, t) {
        eprintln!("{}: {e}", t.error);
        std::process::exit(1);
    }
}

/// Removes `--lang X` from the arguments, falling back to the environment.
fn take_lang(args: &mut Vec<String>) -> Result<Lang, String> {
    if let Some(i) = args.iter().position(|a| a == "--lang") {
        let v = args
            .get(i + 1)
            .cloned()
            .ok_or("missing language after --lang")?;
        args.drain(i..=i + 1);
        return Lang::parse(&v).ok_or_else(|| fill(Lang::from_env().t().invalid_lang, &[&v]));
    }
    Ok(Lang::from_env())
}

fn run(mut args: Vec<String>, t: &'static Texts) -> Res<()> {
    let mut host = std::env::var("GA300_HOST").unwrap_or_else(|_| DEFAULT_HOST.into());
    let mut force = false;
    while let Some(a) = args.first().cloned() {
        match a.as_str() {
            "--host" => {
                args.remove(0);
                host = args.first().cloned().ok_or(t.missing_host)?;
                args.remove(0);
            }
            "--force" => {
                force = true;
                args.remove(0);
            }
            _ => break,
        }
    }
    let Some(cmd) = args.first().cloned() else {
        println!("{}", t.usage);
        return Ok(());
    };
    if matches!(cmd.as_str(), "--version" | "-V" | "version") {
        println!("ga300 {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if matches!(cmd.as_str(), "help" | "-h" | "--help") {
        println!("{}", t.usage);
        return Ok(());
    }
    let rest = &args[1..];

    // Commands that do not need the camera.
    if cmd == "geotag" {
        return geotag(rest, t);
    }
    if cmd == "find" {
        return find_camera(rest);
    }

    let (mut cam, ev) = Camera::connect(&host, "GA300Lab")?;
    eprintln!(
        "{}",
        fill(t.connected, &[&host, &ptpip::PORT, &cam.connection_number])
    );
    spawn_event_logger(ev, t);
    let info = cam.device_info()?;
    cam.open_session()?;

    let show_mode = |cam: &mut Camera| -> Res<()> {
        let m = cam.camera_mode()?;
        println!("{}", fill(t.mode, &[&m, &t.mode_name(m)]));
        Ok(())
    };

    match cmd.as_str() {
        "info" => {
            println!("{}", t.info_ids);
            println!(
                "PTP {:#06x}  vendor ext {:#010x} v{} '{}'",
                info.standard_version,
                info.vendor_ext_id,
                info.vendor_ext_version,
                info.vendor_ext_desc
            );
            println!(
                "Manufacturer '{}'  Model '{}'  Version '{}'  Serial '{}'",
                info.manufacturer, info.model, info.device_version, info.serial
            );
            println!("\n{}", fill(t.info_ops, &[&info.operations.len()]));
            for c in &info.operations {
                println!("  0x{c:04x} {}", op_name(*c));
            }
            println!("\n{}", fill(t.info_events, &[&info.events.len()]));
            for c in &info.events {
                println!("  0x{c:04x} {}", event_name(*c));
            }
            println!("\n{}", fill(t.info_props, &[&info.properties.len()]));
            for c in &info.properties {
                println!("  0x{c:04x} {}", ptp::prop_name(*c));
            }
            let cf = format!("{:x?}", info.capture_formats);
            let ff = format!("{:x?}", info.image_formats);
            println!("\n{}", fill(t.info_formats, &[&cf, &ff]));
        }
        "props" => {
            for c in &info.properties {
                match cam.prop_desc(*c) {
                    Ok(d) => println!("{d}"),
                    Err(e) => println!("0x{c:04x} {:<28} -- {e}", ptp::prop_name(*c)),
                }
            }
        }
        "get" => {
            let code = code_arg(rest.first(), t)?;
            println!("{}", cam.prop_desc(code)?);
        }
        "set" => {
            let code = code_arg(rest.first(), t)?;
            let raw = rest.get(1).ok_or(t.missing_value)?;
            let hex = format!("{code:04x}");
            if matches!(code, 0xD801 | 0xD83E) && !force {
                return Err(fill(t.firmware_guard, &[&hex]).into());
            }
            let desc = cam.prop_desc(code)?;
            if !desc.writable {
                return Err(fill(t.read_only, &[&hex]).into());
            }
            let v = PropValue::parse(desc.datatype, raw)?;
            if let ptp::PropForm::Enum(allowed) = &desc.form
                && !allowed.contains(&v)
                && !force
            {
                return Err(fill(t.not_allowed, &[&v]).into());
            }
            println!("{} {}", t.before, desc.current);
            cam.set_prop(code, desc.datatype, &v)?;
            println!("{} {}", t.after, cam.get_prop(code, desc.datatype)?);
        }
        "sync-time" => {
            let dt = match rest.first() {
                Some(s) => chrono::NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%S")?,
                None => chrono::Local::now().naive_local(),
            };
            cam.set_datetime(&dt)?;
            println!("{}", fill(t.clock, &[&cam.get_prop(0x5011, ptp::DT_STR)?]));
        }
        "mode" => {
            if let Some(arg) = rest.first() {
                let m = match arg.as_str() {
                    "video" => mode::VIDEO_OFF,
                    "photo" | "foto" => mode::CAMERA,
                    n => parse_int(n).ok_or(t.invalid_mode)? as u16,
                };
                cam.set_camera_mode(m)?;
            }
            show_mode(&mut cam)?;
        }
        "rec-start" => {
            cam.start_recording()?;
            show_mode(&mut cam)?;
            std::thread::sleep(Duration::from_secs(1));
        }
        "rec-stop" => {
            cam.stop_recording()?;
            show_mode(&mut cam)?;
            std::thread::sleep(Duration::from_secs(2));
        }
        "capture" => {
            // Same steps as the app, in one session: refuse while recording,
            // switch to photo mode if needed and give the camera a moment.
            // A mode change in one session and the capture in the next one
            // froze the camera.
            let m = cam.camera_mode()?;
            if m == mode::VIDEO_ON {
                return Err(t.recording_in_progress.into());
            }
            if m != mode::CAMERA {
                cam.set_camera_mode(mode::CAMERA)?;
                std::thread::sleep(Duration::from_millis(500));
            }
            cam.capture()?;
            println!("{}", t.capture_sent);
            std::thread::sleep(Duration::from_secs(4));
        }
        "ls" => {
            let handles = cam.object_handles()?;
            println!("{}", fill(t.objects, &[&handles.len()]));
            for h in handles {
                match cam.object_info(h) {
                    Ok(o) if o.is_folder() => println!("{h:#010x}  {} {}", t.folder, o.filename),
                    Ok(o) => println!(
                        "{h:#010x}  {:>12}  {:<16} {}",
                        o.size, o.capture_date, o.filename
                    ),
                    Err(e) => println!("{h:#010x}  {}: {e}", t.error),
                }
            }
        }
        "download" => {
            let h =
                parse_int(rest.first().ok_or(t.missing_handle)?).ok_or(t.invalid_handle)? as u32;
            let info = cam.object_info(h)?;
            let out = rest.get(1).cloned().unwrap_or(info.filename.clone());
            let start = Instant::now();
            let data = cam.get_object(h)?;
            std::fs::write(&out, &data)?;
            let s = start.elapsed().as_secs_f64();
            let secs = format!("{s:.1}");
            let rate = format!("{:.1}", data.len() as f64 / s / 1e6);
            println!("{}", fill(t.downloaded, &[&out, &data.len(), &secs, &rate]));
        }
        "events" => {
            let secs: u64 = rest.first().and_then(|s| s.parse().ok()).unwrap_or(60);
            println!("{}", fill(t.listening, &[&secs]));
            std::thread::sleep(Duration::from_secs(secs));
        }
        "files" => {
            let mut ftp = Ftp::connect(&host)?;
            let files = ftp.walk("/")?;
            let total: u64 = files.iter().map(|f| f.size).sum();
            for f in &files {
                println!("{:>12}  {}", f.size, f.path);
            }
            println!(
                "{}",
                fill(t.ftp_files, &[&files.len(), &(total / 1_000_000)])
            );
            ftp.quit();
        }
        "fetch" => fetch(&host, rest, t)?,
        "live-probe" => live_probe(&host, rest, t)?,
        "raw" => {
            let code = code_arg(rest.first(), t)?;
            if matches!(code, 0x100B | 0x100F | 0x1010) && !force {
                return Err(t.destructive_guard.into());
            }
            let params: Vec<u32> = rest[1..]
                .iter()
                .map(|p| {
                    parse_int(p)
                        .map(|v| v as u32)
                        .ok_or_else(|| fill(t.invalid_param, &[p]))
                })
                .collect::<Result<_, _>>()?;
            let r = cam.transaction_raw(code, &params, None)?;
            let code_hex = format!("{:04x}", r.code);
            let params_hex = format!("{:x?}", r.params);
            println!(
                "{}",
                fill(
                    t.response,
                    &[
                        &code_hex,
                        &response_name(r.code),
                        &params_hex,
                        &r.data.len()
                    ]
                )
            );
            hexdump(&r.data[..r.data.len().min(512)]);
            std::thread::sleep(Duration::from_secs(2));
        }
        other => {
            return Err(format!("{}\n\n{}", fill(t.unknown_command, &[&other]), t.usage).into());
        }
    }
    Ok(())
}

fn code_arg(s: Option<&String>, t: &Texts) -> Result<u16, String> {
    let s = s.ok_or(t.missing_code)?;
    parse_int(s)
        .filter(|v| (0..=0xFFFF).contains(v))
        .map(|v| v as u16)
        .ok_or_else(|| fill(t.invalid_code, &[s]))
}

fn spawn_event_logger(mut ev: std::net::TcpStream, t: &'static Texts) {
    let start = Instant::now();
    std::thread::spawn(move || {
        while let Ok(e) = ptpip::read_event(&mut ev) {
            let params: Vec<String> = e.params.iter().map(|p| format!("{p:#x}")).collect();
            eprintln!(
                "[{} +{:6.2}s] 0x{:04x} {:<20} params [{}]",
                t.event,
                start.elapsed().as_secs_f64(),
                e.code,
                event_name(e.code),
                params.join(", ")
            );
        }
    });
}

fn hexdump(data: &[u8]) {
    for (i, chunk) in data.chunks(16).enumerate() {
        let hex: Vec<String> = chunk.iter().map(|b| format!("{b:02x}")).collect();
        let ascii: String = chunk
            .iter()
            .map(|&b| {
                if (0x20..0x7f).contains(&b) {
                    b as char
                } else {
                    '.'
                }
            })
            .collect();
        println!("  {:04x}  {:<48} {ascii}", i * 16, hex.join(" "));
    }
}

/// Positional arguments and `(--name, value)` options.
type Parsed = (Vec<String>, Vec<(String, String)>);

/// Splits `--name value` options from positional arguments.
fn options(rest: &[String], with_value: &[&str], flags: &[&str], t: &Texts) -> Res<Parsed> {
    let mut pos = Vec::new();
    let mut opts = Vec::new();
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        if with_value.contains(&a.as_str()) {
            let v = it.next().ok_or_else(|| fill(t.missing_value, &[]))?;
            opts.push((a.clone(), v.clone()));
        } else if flags.contains(&a.as_str()) {
            opts.push((a.clone(), String::new()));
        } else if a.starts_with("--") {
            return Err(fill(t.geo_unknown_option, &[a]).into());
        } else {
            pos.push(a.clone());
        }
    }
    Ok((pos, opts))
}

fn opt<'a>(opts: &'a [(String, String)], name: &str) -> Option<&'a str> {
    opts.iter()
        .rev()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

/// Downloads files over FTP into `--out` (default: current directory).
/// Selectors: `videos`, `photos`, or file names; none = everything.
fn fetch(host: &str, rest: &[String], t: &Texts) -> Res<()> {
    let (sel, opts) = options(rest, &["--out"], &[], t)?;
    let out = PathBuf::from(opt(&opts, "--out").unwrap_or("."));
    std::fs::create_dir_all(&out)?;
    let mut ftp = Ftp::connect(host)?;
    let files: Vec<_> = ftp
        .walk("/")?
        .into_iter()
        .filter(|f| {
            let kind = ga300_geo::media::kind_of(std::path::Path::new(&f.name));
            sel.is_empty()
                || sel.iter().any(|s| match s.as_str() {
                    "videos" | "video" => kind == Some(ga300_geo::media::Kind::Video),
                    "photos" | "photo" | "foto" => kind == Some(ga300_geo::media::Kind::Photo),
                    name => f.name.eq_ignore_ascii_case(name),
                })
        })
        .collect();
    if files.is_empty() {
        println!("{}", t.fetch_none);
        return Ok(());
    }
    for f in &files {
        let dest = out.join(&f.name);
        let mut last = Instant::now();
        let n = ftp.download(&f.path, &dest, |done, total| {
            if last.elapsed() >= Duration::from_millis(500) {
                last = Instant::now();
                eprint!(
                    "\r{}   ",
                    fill(
                        t.fetch_progress,
                        &[&f.name, &(done / 1_000_000), &(total / 1_000_000)]
                    )
                );
            }
        })?;
        eprint!("\r");
        println!("{}", fill(t.fetch_done, &[&f.name, &(n / 1_000_000)]));
    }
    println!("{}", fill(t.fetch_summary, &[&files.len(), &out.display()]));
    ftp.quit();
    Ok(())
}

/// Matches photos and videos to a GPX track (no camera connection needed).
fn geotag(rest: &[String], t: &Texts) -> Res<()> {
    use ga300_geo::geotag::{
        CameraClock, CameraZone, Outcome, collect_media, match_files, parse_offset, write_results,
    };
    let (pos, opts) = options(
        rest,
        &["--out", "--tz", "--shift", "--max-gap"],
        &["--dry-run"],
        t,
    )?;
    if pos.len() < 2 {
        return Err(t.geo_missing.into());
    }
    let number = |name: &str, default: i64| -> Res<i64> {
        match opt(&opts, name) {
            None => Ok(default),
            Some(v) => v.parse().map_err(|_| fill(t.geo_bad_number, &[&v]).into()),
        }
    };
    let zone = match opt(&opts, "--tz") {
        None => CameraZone::Local,
        Some(v) => CameraZone::Fixed(parse_offset(v).ok_or_else(|| fill(t.geo_bad_tz, &[&v]))?),
    };
    let clock = CameraClock {
        zone,
        correction: chrono::Duration::seconds(number("--shift", 0)?),
    };
    let max_gap = chrono::Duration::seconds(number("--max-gap", 60)?);
    let out = PathBuf::from(opt(&opts, "--out").unwrap_or("geotagged"));

    let track = ga300_geo::Track::from_gpx_file(std::path::Path::new(&pos[0]))?;
    let fmt = |d: Option<chrono::DateTime<chrono::Utc>>| {
        d.map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_default()
    };
    println!(
        "{}",
        fill(
            t.geo_track,
            &[
                &track.points().len(),
                &fmt(track.start()),
                &fmt(track.end())
            ]
        )
    );

    let inputs: Vec<PathBuf> = pos[1..].iter().map(PathBuf::from).collect();
    let files = collect_media(&inputs);
    let matches = match_files(&track, &files, &clock, max_gap);
    let mut matched = 0;
    for m in &matches {
        let name = m
            .file
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let when = fmt(m.start);
        match &m.outcome {
            Outcome::Photo(f) => {
                matched += 1;
                println!(
                    "{}",
                    fill(
                        t.geo_photo,
                        &[
                            &name,
                            &when,
                            &format!("{:.6}", f.lat),
                            &format!("{:.6}", f.lon)
                        ]
                    )
                );
            }
            Outcome::Video { points } => {
                matched += 1;
                println!("{}", fill(t.geo_video, &[&name, &when, &points.len()]));
            }
            Outcome::NoPosition => println!("{}", fill(t.geo_no_position, &[&name, &when])),
            Outcome::NoTime(e) => println!("{}", fill(t.geo_no_time, &[&name, e])),
        }
    }
    if matched == 0 && !matches.is_empty() {
        println!("{}", t.geo_hint);
    }
    if opt(&opts, "--dry-run").is_some() {
        println!("{}", t.geo_dry_run);
        return Ok(());
    }
    let written = write_results(&matches, &out)?;
    println!("{}", fill(t.geo_written, &[&written.len(), &out.display()]));
    Ok(())
}

/// Live view test. Cautious by design: without `--play` it only asks for the
/// stream description (OPTIONS + DESCRIBE), which starts nothing. With
/// `--play N` it streams for N seconds and saves the raw H.264 stream.
fn live_probe(host: &str, rest: &[String], t: &Texts) -> Res<()> {
    use icatch_ptpip::rtsp::{Item, RtspClient, parse_rtp};

    let (_, opts) = options(rest, &["--size", "--url", "--play", "--out"], &[], t)?;
    let (w, h) = opt(&opts, "--size")
        .and_then(|s| s.split_once('x'))
        .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
        .unwrap_or((640, 360));
    let url = opt(&opts, "--url")
        .map(String::from)
        .unwrap_or_else(|| Camera::live_view_url(host, w, h, 15, 2_000_000));
    let play: u64 = opt(&opts, "--play")
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(0);

    println!("URL: {url}");
    let mut rtsp = RtspClient::connect(&url, Duration::from_secs(5))?;
    let r = rtsp.options()?;
    println!(
        "OPTIONS -> {} {}  Public: {}",
        r.status,
        r.reason,
        r.header("Public").unwrap_or("-")
    );
    let (r, media) = rtsp.describe()?;
    println!(
        "DESCRIBE -> {} {}\n{}",
        r.status,
        r.reason,
        String::from_utf8_lossy(&r.body)
    );
    if play == 0 {
        println!("(description only; add --play SECONDS to start the stream)");
        return Ok(());
    }
    let video = media
        .iter()
        .find(|m| m.kind == "video")
        .ok_or("no video track in the description")?;
    let r = rtsp.setup_tcp(video, 0)?;
    println!(
        "SETUP -> {} {}  Transport: {}",
        r.status,
        r.reason,
        r.header("Transport").unwrap_or("-")
    );
    let out = PathBuf::from(opt(&opts, "--out").unwrap_or("."));
    std::fs::create_dir_all(&out)?;
    let r = rtsp.play()?;
    println!("PLAY -> {} {}", r.status, r.reason);

    rtsp.set_read_timeout(Duration::from_secs(5))?;
    let (mut packets, mut bytes, mut frames) = (0u64, 0u64, 0u32);
    let mut types: std::collections::BTreeMap<u8, u64> = Default::default();
    let mut dep = icatch_ptpip::h264::H264Depacketizer::new();
    let mut annexb: Vec<u8> = video
        .fmtp
        .iter()
        .flat_map(|f| icatch_ptpip::h264::parameter_sets(f))
        .collect();
    let mut nal_types: std::collections::BTreeMap<u8, u64> = Default::default();
    let mut last_seq: Option<u16> = None;
    let mut lost = 0u64;
    let start = Instant::now();
    let mut last_keepalive = Instant::now();
    let result: Res<()> = (|| {
        while start.elapsed() < Duration::from_secs(play) {
            if last_keepalive.elapsed() > Duration::from_secs(20) {
                rtsp.send_keepalive()?;
                last_keepalive = Instant::now();
            }
            let Item::Packet { channel: 0, data } = rtsp.next_item()? else {
                continue;
            };
            let Some(p) = parse_rtp(&data) else { continue };
            packets += 1;
            bytes += data.len() as u64;
            *types.entry(p.payload_type).or_default() += 1;
            if let Some(l) = last_seq
                && p.sequence != l.wrapping_add(1)
            {
                lost += 1;
                dep.reset();
            }
            last_seq = Some(p.sequence);
            for n in dep.push(p.payload, &mut annexb) {
                *nal_types.entry(n).or_default() += 1;
            }
            if p.marker {
                frames += 1;
            }
        }
        Ok(())
    })();
    rtsp.teardown();
    if !annexb.is_empty() {
        let f = out.join("live.h264");
        std::fs::write(&f, &annexb)?;
        println!(
            "H.264 stream: {} kB -> {} (play it with: ffplay {})\nNAL types {nal_types:?} (5 = keyframe, 1 = other frame), sequence gaps: {lost}",
            annexb.len() / 1000,
            f.display(),
            f.display()
        );
    }
    let secs = start.elapsed().as_secs_f64().max(0.001);
    println!(
        "{packets} RTP packets, {:.0} kB, payload types {types:?}, {frames} frames ({:.1} fps)",
        bytes as f64 / 1000.0,
        frames as f64 / secs
    );
    result
}

/// Looks for the camera on the networks this computer is connected to.
fn find_camera(rest: &[String]) -> Res<()> {
    use icatch_ptpip::discover;
    let local = discover::local_addresses();
    if local.is_empty() {
        return Err("not connected to any private network (is the Wi-Fi on?)".into());
    }
    let list: Vec<String> = local.iter().map(|a| a.to_string()).collect();
    eprintln!("this computer: {}", list.join(", "));
    let scan = rest.iter().any(|a| a == "--scan");
    let found = discover::find(scan, Duration::from_millis(600));
    if found.is_empty() {
        println!(
            "no camera found{}",
            if scan {
                ""
            } else {
                " (try `ga300 find --scan` to look at the whole network)"
            }
        );
    }
    for ip in found {
        println!("{ip}");
    }
    Ok(())
}
