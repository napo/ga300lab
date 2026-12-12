// SPDX-License-Identifier: AGPL-3.0-or-later
//! When a photo or video was taken, by the camera clock, and writing GPS
//! coordinates into a photo.

use crate::track::Fix;
use chrono::{NaiveDate, NaiveDateTime};
use little_exif::exif_tag::ExifTag;
use little_exif::metadata::Metadata;
use little_exif::rational::uR64;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Photo,
    Video,
}

/// Capture time as the camera clock shows it (no time zone).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MediaTime {
    pub kind: Kind,
    pub start: NaiveDateTime,
    /// Video length in seconds.
    pub duration: Option<f64>,
}

pub fn kind_of(path: &Path) -> Option<Kind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => Some(Kind::Photo),
        "mp4" | "mov" => Some(Kind::Video),
        _ => None,
    }
}

pub fn media_time(path: &Path) -> Result<MediaTime, String> {
    match kind_of(path) {
        Some(Kind::Photo) => Ok(MediaTime {
            kind: Kind::Photo,
            start: photo_time(path)?,
            duration: None,
        }),
        Some(Kind::Video) => {
            let (start, duration) = video_time(path)?;
            Ok(MediaTime {
                kind: Kind::Video,
                start,
                duration: Some(duration),
            })
        }
        None => Err("not a photo or video".into()),
    }
}

/// EXIF DateTimeOriginal (or DateTime) of a JPEG.
pub fn photo_time(path: &Path) -> Result<NaiveDateTime, String> {
    let md = Metadata::new_from_path(path).map_err(|e| format!("EXIF: {e}"))?;
    for probe in [
        ExifTag::DateTimeOriginal(String::new()),
        ExifTag::ModifyDate(String::new()),
    ] {
        for tag in md.get_tag(&probe) {
            let s = match tag {
                ExifTag::DateTimeOriginal(s) | ExifTag::ModifyDate(s) => s,
                _ => continue,
            };
            let s = s.trim_end_matches('\0').trim();
            if let Ok(t) = NaiveDateTime::parse_from_str(s, "%Y:%m:%d %H:%M:%S") {
                return Ok(t);
            }
        }
    }
    Err("no EXIF capture time".into())
}

/// Creation time and duration from the MP4/MOV `mvhd` box. Cameras write
/// their own clock here; it is treated as camera local time.
pub fn video_time(path: &Path) -> Result<(NaiveDateTime, f64), String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let moov = find_box(&mut f, 0, len, b"moov")?.ok_or("no moov box")?;
    let mvhd = find_box(&mut f, moov.0, moov.1, b"mvhd")?.ok_or("no mvhd box")?;
    f.seek(SeekFrom::Start(mvhd.0)).map_err(|e| e.to_string())?;
    let mut head = [0u8; 4];
    f.read_exact(&mut head).map_err(|e| e.to_string())?;
    let (created, timescale, duration) = if head[0] == 1 {
        let mut b = [0u8; 28];
        f.read_exact(&mut b).map_err(|e| e.to_string())?;
        let u64at = |i: usize| u64::from_be_bytes(b[i..i + 8].try_into().unwrap());
        (
            u64at(0),
            u32::from_be_bytes(b[16..20].try_into().unwrap()) as u64,
            u64at(20),
        )
    } else {
        let mut b = [0u8; 16];
        f.read_exact(&mut b).map_err(|e| e.to_string())?;
        let u32at = |i: usize| u32::from_be_bytes(b[i..i + 4].try_into().unwrap()) as u64;
        (u32at(0), u32at(8), u32at(12))
    };
    if created == 0 {
        return Err("video has no creation time".into());
    }
    let epoch = NaiveDate::from_ymd_opt(1904, 1, 1)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap();
    let start = epoch + chrono::Duration::seconds(created as i64);
    let secs = if timescale > 0 {
        duration as f64 / timescale as f64
    } else {
        0.0
    };
    Ok((start, secs))
}

/// Looks for a child box `name` inside [start, end). Returns the payload
/// range (after the header).
fn find_box(
    f: &mut File,
    start: u64,
    end: u64,
    name: &[u8; 4],
) -> Result<Option<(u64, u64)>, String> {
    let mut pos = start;
    while pos + 8 <= end {
        f.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
        let mut h = [0u8; 8];
        f.read_exact(&mut h).map_err(|e| e.to_string())?;
        let mut size = u32::from_be_bytes(h[0..4].try_into().unwrap()) as u64;
        let mut header = 8;
        if size == 1 {
            let mut l = [0u8; 8];
            f.read_exact(&mut l).map_err(|e| e.to_string())?;
            size = u64::from_be_bytes(l);
            header = 16;
        } else if size == 0 {
            size = end - pos;
        }
        if size < header {
            return Err("corrupt MP4 box".into());
        }
        if &h[4..8] == name {
            return Ok(Some((pos + header, pos + size)));
        }
        pos += size;
    }
    Ok(None)
}

fn dms(v: f64) -> Vec<uR64> {
    let v = v.abs();
    let deg = v.floor();
    let min_f = (v - deg) * 60.0;
    let min = min_f.floor();
    let sec = (min_f - min) * 60.0;
    vec![
        uR64 {
            nominator: deg as u32,
            denominator: 1,
        },
        uR64 {
            nominator: min as u32,
            denominator: 1,
        },
        uR64 {
            nominator: (sec * 10_000.0).round() as u32,
            denominator: 10_000,
        },
    ]
}

/// Writes GPS latitude, longitude and altitude into a JPEG, in place.
pub fn write_photo_gps(path: &Path, fix: &Fix) -> Result<(), String> {
    // A JPEG without EXIF gets a new EXIF block.
    let mut md = Metadata::new_from_path(path).unwrap_or_else(|_| Metadata::new());
    md.set_tag(ExifTag::GPSVersionID(vec![2, 3, 0, 0]));
    md.set_tag(ExifTag::GPSLatitudeRef(
        if fix.lat >= 0.0 { "N" } else { "S" }.into(),
    ));
    md.set_tag(ExifTag::GPSLatitude(dms(fix.lat)));
    md.set_tag(ExifTag::GPSLongitudeRef(
        if fix.lon >= 0.0 { "E" } else { "W" }.into(),
    ));
    md.set_tag(ExifTag::GPSLongitude(dms(fix.lon)));
    if let Some(e) = fix.ele {
        md.set_tag(ExifTag::GPSAltitudeRef(vec![if e < 0.0 { 1 } else { 0 }]));
        md.set_tag(ExifTag::GPSAltitude(vec![uR64 {
            nominator: (e.abs() * 10.0).round() as u32,
            denominator: 10,
        }]));
    }
    md.write_to_file(path)
        .map_err(|e| format!("EXIF write: {e}"))
}

/// Reads back GPS latitude/longitude from a JPEG (decimal degrees).
pub fn read_photo_gps(path: &Path) -> Option<(f64, f64)> {
    let md = Metadata::new_from_path(path).ok()?;
    let get = |probe: ExifTag| md.get_tag(&probe).next().cloned();
    let to_deg = |v: &[uR64]| {
        v.iter()
            .zip([1.0, 60.0, 3600.0])
            .map(|(r, d)| r.nominator as f64 / r.denominator.max(1) as f64 / d)
            .sum::<f64>()
    };
    let lat = match get(ExifTag::GPSLatitude(vec![]))? {
        ExifTag::GPSLatitude(v) => to_deg(&v),
        _ => return None,
    };
    let lon = match get(ExifTag::GPSLongitude(vec![]))? {
        ExifTag::GPSLongitude(v) => to_deg(&v),
        _ => return None,
    };
    let south = matches!(get(ExifTag::GPSLatitudeRef(String::new())), Some(ExifTag::GPSLatitudeRef(s)) if s.starts_with('S'));
    let west = matches!(get(ExifTag::GPSLongitudeRef(String::new())), Some(ExifTag::GPSLongitudeRef(s)) if s.starts_with('W'));
    Some((
        if south { -lat } else { lat },
        if west { -lon } else { lon },
    ))
}
