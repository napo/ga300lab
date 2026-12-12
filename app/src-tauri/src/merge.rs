// SPDX-License-Identifier: AGPL-3.0-or-later
//! Joins video files into one with `ffmpeg` (desktop only: it runs the
//! program installed on the computer). The same module converts to other
//! formats: a preset picks the codec and the container.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

pub struct Preset {
    pub id: &'static str,
    /// Output file extension.
    pub ext: &'static str,
    args: &'static [&'static str],
}

pub const PRESETS: &[Preset] = &[
    // Same video and audio, nothing re-encoded: fast, no quality loss.
    Preset {
        id: "copy",
        ext: "mp4",
        args: &["-c", "copy", "-movflags", "+faststart"],
    },
    Preset {
        id: "h264",
        ext: "mp4",
        args: &[
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            "23",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-movflags",
            "+faststart",
        ],
    },
    Preset {
        id: "h264-720p",
        ext: "mp4",
        args: &[
            "-vf",
            "scale=-2:720",
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            "24",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-movflags",
            "+faststart",
        ],
    },
    Preset {
        id: "h265",
        ext: "mp4",
        args: &[
            "-c:v",
            "libx265",
            "-preset",
            "medium",
            "-crf",
            "28",
            "-tag:v",
            "hvc1",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-movflags",
            "+faststart",
        ],
    },
    Preset {
        id: "webm",
        ext: "webm",
        args: &[
            "-c:v",
            "libvpx-vp9",
            "-crf",
            "32",
            "-b:v",
            "0",
            "-row-mt",
            "1",
            "-c:a",
            "libopus",
            "-b:a",
            "96k",
        ],
    },
];

pub fn preset(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

/// Places to look for a program: the PATH first, then the usual folders
/// that a GUI app on macOS does not have in its PATH.
fn candidates(name: &str) -> Vec<PathBuf> {
    let mut v = vec![PathBuf::from(name)];
    for dir in [
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/usr/bin",
        "/snap/bin",
    ] {
        v.push(Path::new(dir).join(name));
    }
    v
}

fn run_version(p: &Path) -> Option<String> {
    let out = Command::new(p)
        .arg("-version")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then(|| {
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .to_string()
    })
}

/// The ffmpeg to use and its version line, if installed.
pub fn find_ffmpeg() -> Option<(PathBuf, String)> {
    candidates("ffmpeg")
        .into_iter()
        .find_map(|p| run_version(&p).map(|v| (p, v)))
}

fn ffprobe_for(ffmpeg: &Path) -> PathBuf {
    let sibling = ffmpeg.with_file_name(if cfg!(windows) {
        "ffprobe.exe"
    } else {
        "ffprobe"
    });
    if ffmpeg.parent().is_some_and(|p| !p.as_os_str().is_empty()) && sibling.exists() {
        sibling
    } else {
        PathBuf::from("ffprobe")
    }
}

fn duration_us(ffprobe: &Path, file: &Path) -> Option<u64> {
    let out = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(file)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let secs: f64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    Some((secs * 1e6) as u64)
}

/// One line of the concat list. Single quotes inside names are escaped.
pub fn list_line(path: &Path) -> String {
    format!("file '{}'\n", path.to_string_lossy().replace('\'', "'\\''"))
}

/// Joins `inputs` in order into `out`. `progress` gets the fraction done
/// (None if the length is unknown). Returns an error with the end of
/// ffmpeg's messages if it fails; a cancelled job returns "cancelled".
/// The partial output is deleted on failure and on cancel.
pub fn run(
    ffmpeg: &Path,
    inputs: &[PathBuf],
    preset: &Preset,
    out: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(Option<f64>),
) -> Result<(), String> {
    if inputs.is_empty() {
        return Err("no input files".into());
    }
    let ffprobe = ffprobe_for(ffmpeg);
    let total: Option<u64> = inputs
        .iter()
        .map(|f| duration_us(&ffprobe, f))
        .sum::<Option<u64>>()
        .filter(|&t| t > 0);

    let list = std::env::temp_dir().join(format!("ga300lab-concat-{}.txt", std::process::id()));
    std::fs::write(
        &list,
        inputs.iter().map(|p| list_line(p)).collect::<String>(),
    )
    .map_err(|e| e.to_string())?;

    let result = (|| {
        let mut child = Command::new(ffmpeg)
            .args([
                "-hide_banner",
                "-nostdin",
                "-y",
                "-f",
                "concat",
                "-safe",
                "0",
                "-i",
            ])
            .arg(&list)
            .args(preset.args)
            .args(["-progress", "pipe:1", "-nostats"])
            .arg(out)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run ffmpeg: {e}"))?;
        let stderr = child.stderr.take().ok_or("no stderr")?;
        let tail = std::thread::spawn(move || {
            let mut last: Vec<String> = Vec::new();
            for l in BufReader::new(stderr).lines().map_while(Result::ok) {
                last.push(l);
                if last.len() > 12 {
                    last.remove(0);
                }
            }
            last.join("\n")
        });
        let stdout = child.stdout.take().ok_or("no stdout")?;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                break;
            }
            if let Some(v) = line.strip_prefix("out_time_us=")
                && let Ok(us) = v.trim().parse::<i64>()
            {
                progress(total.map(|t| (us.max(0) as f64 / t as f64).clamp(0.0, 1.0)));
            }
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        let tail = tail.join().unwrap_or_default();
        if cancel.load(Ordering::Relaxed) {
            Err("cancelled".to_string())
        } else if status.success() {
            Ok(())
        } else {
            Err(format!("ffmpeg failed ({status}):\n{tail}"))
        }
    })();
    let _ = std::fs::remove_file(&list);
    if result.is_err() {
        let _ = std::fs::remove_file(out);
    }
    result
}

/// A file name that is safe to create inside a folder: no directories, no
/// odd characters, the right extension, and not an existing file.
pub fn output_path(dir: &Path, wanted: &str, ext: &str) -> PathBuf {
    let stem = Path::new(wanted)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let clean: String = stem
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || "-_ .()".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let clean = clean.trim().trim_matches('.');
    let clean = if clean.is_empty() { "merged" } else { clean };
    let mut p = dir.join(format!("{clean}.{ext}"));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{clean} ({n}).{ext}"));
        n += 1;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concat_list_escapes_quotes() {
        assert_eq!(
            list_line(Path::new("/a/it's.mov")),
            "file '/a/it'\\''s.mov'\n"
        );
    }

    #[test]
    fn every_preset_resolves() {
        for id in ["copy", "h264", "h264-720p", "h265", "webm"] {
            assert!(preset(id).is_some(), "{id}");
        }
        assert!(preset("nope").is_none());
    }

    #[test]
    fn output_names_are_safe_and_unique() {
        let dir = std::env::temp_dir().join(format!("ga300-out-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = output_path(&dir, "../../etc/pass:wd.mp4", "mp4");
        assert_eq!(p.parent().unwrap(), dir);
        assert_eq!(p.file_name().unwrap(), "pass_wd.mp4");
        std::fs::write(&p, b"x").unwrap();
        assert_eq!(
            output_path(&dir, "pass_wd", "mp4").file_name().unwrap(),
            "pass_wd (2).mp4"
        );
        assert_eq!(
            output_path(&dir, "", "mp4").file_name().unwrap(),
            "merged.mp4"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Needs ffmpeg on this computer; skipped without it.
    #[test]
    fn joins_two_clips() {
        let Some((ffmpeg, _)) = find_ffmpeg() else {
            eprintln!("ffmpeg not installed: skipped");
            return;
        };
        let dir = std::env::temp_dir().join(format!("ga300-merge-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut clips = Vec::new();
        for n in 0..2 {
            let f = dir.join(format!("c{n}.mp4"));
            let ok = Command::new(&ffmpeg)
                .args([
                    "-v",
                    "error",
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc=size=160x120:rate=10",
                ])
                .args(["-t", "1", "-pix_fmt", "yuv420p"])
                .arg(&f)
                .status()
                .unwrap()
                .success();
            assert!(ok);
            clips.push(f);
        }
        let cancel = AtomicBool::new(false);
        let mut last = None;
        for id in ["copy", "h264"] {
            let out = dir.join(format!("out-{id}.mp4"));
            run(&ffmpeg, &clips, preset(id).unwrap(), &out, &cancel, |p| {
                last = p
            })
            .unwrap();
            let d = duration_us(&ffprobe_for(&ffmpeg), &out).unwrap() as f64 / 1e6;
            assert!((d - 2.0).abs() < 0.3, "{id}: {d} s");
        }
        assert!(last.is_some());

        // Cancelling removes the partial file.
        let out = dir.join("cancelled.mp4");
        cancel.store(true, Ordering::Relaxed);
        let e = run(
            &ffmpeg,
            &clips,
            preset("h264").unwrap(),
            &out,
            &cancel,
            |_| {},
        );
        assert!(e.is_err() && !out.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
