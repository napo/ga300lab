// SPDX-License-Identifier: AGPL-3.0-or-later
//! `ga300`: command-line control of the Wolfang GA300 action camera over Wi-Fi.

mod i18n;

use i18n::{Lang, Texts, fill};
use icatch_ptpip::client::mode;
use icatch_ptpip::ptp::{self, PropValue, event_name, op_name, parse_int, response_name};
use icatch_ptpip::{Camera, DEFAULT_HOST, ptpip};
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
    if matches!(cmd.as_str(), "help" | "-h" | "--help") {
        println!("{}", t.usage);
        return Ok(());
    }
    let rest = &args[1..];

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
