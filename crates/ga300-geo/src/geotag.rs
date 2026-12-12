// SPDX-License-Identifier: AGPL-3.0-or-later
//! Matching media to a track: from the camera clock to UTC, then to positions.

use crate::media::{self, Kind, MediaTime};
use crate::track::{Fix, Track, write_gpx};
use chrono::{DateTime, Duration, FixedOffset, Local, NaiveDateTime, TimeZone, Utc};
use std::path::{Path, PathBuf};

/// Time zone of the camera clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CameraZone {
    /// The time zone of this computer (with its daylight saving rules).
    Local,
    Fixed(FixedOffset),
}

/// How to turn the camera clock into UTC.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraClock {
    pub zone: CameraZone,
    /// Added to camera times, to correct a clock that runs ahead or behind.
    pub correction: Duration,
}

impl Default for CameraClock {
    fn default() -> Self {
        CameraClock {
            zone: CameraZone::Local,
            correction: Duration::zero(),
        }
    }
}

impl CameraClock {
    pub fn to_utc(&self, t: NaiveDateTime) -> Option<DateTime<Utc>> {
        let utc = match self.zone {
            CameraZone::Local => Local
                .from_local_datetime(&t)
                .earliest()?
                .with_timezone(&Utc),
            CameraZone::Fixed(o) => o.from_local_datetime(&t).single()?.with_timezone(&Utc),
        };
        Some(utc + self.correction)
    }
}

/// Parses "+01:00", "-0530", "+2" or "Z".
pub fn parse_offset(s: &str) -> Option<FixedOffset> {
    let s = s.trim();
    if s.eq_ignore_ascii_case("z") || s.eq_ignore_ascii_case("utc") {
        return FixedOffset::east_opt(0);
    }
    let (sign, rest) = match s.as_bytes().first()? {
        b'+' => (1, &s[1..]),
        b'-' => (-1, &s[1..]),
        _ => (1, s),
    };
    let digits: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
    let (h, m) = match digits.len() {
        1 | 2 => (digits.parse::<i32>().ok()?, 0),
        3 | 4 => (
            digits[..digits.len() - 2].parse().ok()?,
            digits[digits.len() - 2..].parse().ok()?,
        ),
        _ => return None,
    };
    if h > 14 || m > 59 {
        return None;
    }
    FixedOffset::east_opt(sign * (h * 3600 + m * 60))
}

/// Position of a video frame: `video_start` (UTC) plus `t` seconds into the
/// video. This is what object detection uses to georeference a detection.
pub fn position_in_video(
    track: &Track,
    video_start: DateTime<Utc>,
    t: f64,
    max_gap: Duration,
) -> Option<Fix> {
    let at = video_start + Duration::milliseconds((t * 1000.0).round() as i64);
    track.position_at(at, max_gap)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// A photo inside the track.
    Photo(Fix),
    /// A video: the track points during the recording.
    Video { points: Vec<Fix> },
    /// The file time is outside the track or in a gap.
    NoPosition,
    /// The capture time could not be read.
    NoTime(String),
}

#[derive(Debug, Clone)]
pub struct Match {
    pub file: PathBuf,
    pub kind: Option<Kind>,
    pub camera_time: Option<MediaTime>,
    pub start: Option<DateTime<Utc>>,
    pub end: Option<DateTime<Utc>>,
    pub outcome: Outcome,
}

/// Matches each file to the track (nothing is written).
pub fn match_files(
    track: &Track,
    files: &[PathBuf],
    clock: &CameraClock,
    max_gap: Duration,
) -> Vec<Match> {
    files
        .iter()
        .map(|file| {
            let kind = media::kind_of(file);
            let mt = match media::media_time(file) {
                Ok(mt) => mt,
                Err(e) => {
                    return Match {
                        file: file.clone(),
                        kind,
                        camera_time: None,
                        start: None,
                        end: None,
                        outcome: Outcome::NoTime(e),
                    };
                }
            };
            let Some(start) = clock.to_utc(mt.start) else {
                return Match {
                    file: file.clone(),
                    kind,
                    camera_time: Some(mt),
                    start: None,
                    end: None,
                    outcome: Outcome::NoTime("time does not exist in this time zone".into()),
                };
            };
            let end = mt
                .duration
                .map(|d| start + Duration::milliseconds((d * 1000.0) as i64));
            let outcome = match mt.kind {
                Kind::Photo => track.position_at(start, max_gap).map(Outcome::Photo),
                Kind::Video => {
                    let points = track.between(start, end.unwrap_or(start), max_gap);
                    (!points.is_empty()).then_some(Outcome::Video { points })
                }
            }
            .unwrap_or(Outcome::NoPosition);
            Match {
                file: file.clone(),
                kind,
                camera_time: Some(mt),
                start: Some(start),
                end,
                outcome,
            }
        })
        .collect()
}

/// Writes the results into `out_dir`: for each photo a copy with GPS in its
/// EXIF, for each video a `<name>.gpx` with the path during the recording.
/// Original files are never modified. Returns the files written.
pub fn write_results(matches: &[Match], out_dir: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let mut written = Vec::new();
    for m in matches {
        let name = m.file.file_name().ok_or("bad file name")?;
        match &m.outcome {
            Outcome::Photo(fix) => {
                let dest = out_dir.join(name);
                if dest != m.file {
                    std::fs::copy(&m.file, &dest)
                        .map_err(|e| format!("{}: {e}", dest.display()))?;
                }
                media::write_photo_gps(&dest, fix)
                    .map_err(|e| format!("{}: {e}", dest.display()))?;
                written.push(dest);
            }
            Outcome::Video { points } => {
                let stem = m
                    .file
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("video");
                let dest = out_dir.join(format!("{stem}.gpx"));
                let f =
                    std::fs::File::create(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
                write_gpx(std::io::BufWriter::new(f), stem, points).map_err(|e| e.to_string())?;
                written.push(dest);
            }
            Outcome::NoPosition | Outcome::NoTime(_) => {}
        }
    }
    Ok(written)
}

/// Photos and videos in `paths` (directories are scanned, not recursively).
pub fn collect_media(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in paths {
        if p.is_dir() {
            if let Ok(rd) = std::fs::read_dir(p) {
                let mut v: Vec<PathBuf> = rd
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|f| f.is_file() && media::kind_of(f).is_some())
                    .collect();
                v.sort();
                out.extend(v);
            }
        } else if media::kind_of(p).is_some() {
            out.push(p.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets() {
        assert_eq!(parse_offset("+01:00").unwrap().local_minus_utc(), 3600);
        assert_eq!(parse_offset("-0530").unwrap().local_minus_utc(), -19800);
        assert_eq!(parse_offset("2").unwrap().local_minus_utc(), 7200);
        assert_eq!(parse_offset("Z").unwrap().local_minus_utc(), 0);
        assert!(parse_offset("+25").is_none());
        assert!(parse_offset("abc").is_none());
    }

    #[test]
    fn clock_conversion() {
        let c = CameraClock {
            zone: CameraZone::Fixed(parse_offset("+01:00").unwrap()),
            correction: Duration::seconds(-3),
        };
        let t = NaiveDateTime::parse_from_str("2026-12-10 18:05:25", "%Y-%m-%d %H:%M:%S").unwrap();
        assert_eq!(
            c.to_utc(t).unwrap().to_rfc3339(),
            "2026-12-10T17:05:22+00:00"
        );
    }
}
