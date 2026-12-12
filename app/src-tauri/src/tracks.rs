// SPDX-License-Identifier: AGPL-3.0-or-later
//! GPS track recording from the phone.
//!
//! While recording, points are appended to a JSON-lines file in the app data
//! folder, so a crash or a killed app loses nothing. Stopping converts it to a
//! GPX file in `<Downloads>/GA300Lab/tracks`. Leftover recordings are
//! converted at the next start.

use chrono::{DateTime, Local, Utc};
use ga300_geo::track::{Fix, Track, write_gpx};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

/// A point as sent by the UI.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PointIn {
    /// Milliseconds since the Unix epoch.
    pub time_ms: i64,
    pub lat: f64,
    pub lon: f64,
    pub ele: Option<f64>,
    /// Horizontal accuracy in metres.
    pub accuracy: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackFile {
    pub name: String,
    pub path: String,
    pub points: usize,
    pub start: Option<String>,
    pub end: Option<String>,
    pub distance_m: f64,
}

pub struct Recorder {
    live: PathBuf,
    out: BufWriter<File>,
    pub points: usize,
}

/// Points less accurate than this are dropped.
pub const MAX_ACCURACY_M: f64 = 50.0;

impl Recorder {
    pub fn start(live_dir: &Path) -> std::io::Result<Recorder> {
        std::fs::create_dir_all(live_dir)?;
        let live = live_dir.join(format!("{}.jsonl", Local::now().format("%Y%m%d-%H%M%S")));
        let f = OpenOptions::new().create(true).append(true).open(&live)?;
        Ok(Recorder {
            live,
            out: BufWriter::new(f),
            points: 0,
        })
    }

    /// Appends points; returns how many were kept.
    pub fn add(&mut self, points: &[PointIn]) -> std::io::Result<usize> {
        let mut kept = 0;
        for p in points {
            if p.accuracy.is_some_and(|a| a > MAX_ACCURACY_M)
                || !p.lat.is_finite()
                || !p.lon.is_finite()
            {
                continue;
            }
            serde_json::to_writer(&mut self.out, p)?;
            self.out.write_all(b"\n")?;
            kept += 1;
        }
        self.out.flush()?;
        self.points += kept;
        Ok(kept)
    }

    /// Writes the GPX into `tracks_dir` and removes the live file.
    pub fn finish(mut self, tracks_dir: &Path) -> std::io::Result<Option<TrackFile>> {
        self.out.flush()?;
        drop(self.out);
        convert(&self.live, tracks_dir)
    }
}

fn read_live(path: &Path) -> std::io::Result<Vec<Fix>> {
    let f = File::open(path)?;
    let mut fixes = Vec::new();
    for line in BufReader::new(f).lines() {
        let line = line?;
        // A line cut short by a crash is skipped.
        let Ok(p) = serde_json::from_str::<PointIn>(&line) else {
            continue;
        };
        let Some(time) = DateTime::<Utc>::from_timestamp_millis(p.time_ms) else {
            continue;
        };
        fixes.push(Fix {
            time,
            lat: p.lat,
            lon: p.lon,
            ele: p.ele,
        });
    }
    Ok(fixes)
}

/// Converts a live JSON-lines file to GPX and deletes it. Empty recordings
/// produce no file.
pub fn convert(live: &Path, tracks_dir: &Path) -> std::io::Result<Option<TrackFile>> {
    let track = Track::from_points(read_live(live)?);
    let result = if track.is_empty() {
        None
    } else {
        std::fs::create_dir_all(tracks_dir)?;
        let stem = live.file_stem().and_then(|s| s.to_str()).unwrap_or("track");
        let name = format!("GA300Lab-{stem}.gpx");
        let path = tracks_dir.join(&name);
        let f = File::create(&path)?;
        write_gpx(
            BufWriter::new(f),
            &format!("GA300Lab {stem}"),
            track.points(),
        )?;
        Some(describe(&path, &track))
    };
    std::fs::remove_file(live)?;
    Ok(result)
}

/// Converts recordings left over by a crash. Returns the GPX files written.
pub fn recover(live_dir: &Path, tracks_dir: &Path) -> Vec<TrackFile> {
    let Ok(rd) = std::fs::read_dir(live_dir) else {
        return vec![];
    };
    rd.filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .filter_map(|p| convert(&p, tracks_dir).ok().flatten())
        .collect()
}

pub fn list(tracks_dir: &Path) -> Vec<TrackFile> {
    let Ok(rd) = std::fs::read_dir(tracks_dir) else {
        return vec![];
    };
    let mut v: Vec<TrackFile> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("gpx")))
        .filter_map(|p| Track::from_gpx_file(&p).ok().map(|t| describe(&p, &t)))
        .collect();
    v.sort_by(|a, b| b.name.cmp(&a.name));
    v
}

fn describe(path: &Path, t: &Track) -> TrackFile {
    TrackFile {
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default(),
        path: path.display().to_string(),
        points: t.points().len(),
        start: t.start().map(|d| d.to_rfc3339()),
        end: t.end().map(|d| d.to_rfc3339()),
        distance_m: distance(t.points()),
    }
}

/// Length of the path in metres (haversine).
pub fn distance(points: &[Fix]) -> f64 {
    points.windows(2).map(|w| haversine(&w[0], &w[1])).sum()
}

fn haversine(a: &Fix, b: &Fix) -> f64 {
    const R: f64 = 6_371_008.8;
    let (la1, la2) = (a.lat.to_radians(), b.lat.to_radians());
    let dla = la2 - la1;
    let dlo = (b.lon - a.lon).to_radians();
    let h = (dla / 2.0).sin().powi(2) + la1.cos() * la2.cos() * (dlo / 2.0).sin().powi(2);
    2.0 * R * h.sqrt().asin()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ga300lab-tracks-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn p(sec: i64, lat: f64, acc: f64) -> PointIn {
        PointIn {
            time_ms: 1_781_110_800_000 + sec * 1000,
            lat,
            lon: 11.12,
            ele: Some(200.0),
            accuracy: Some(acc),
        }
    }

    #[test]
    fn record_filter_and_convert() {
        let (live, out) = (tmp("live"), tmp("out"));
        let mut r = Recorder::start(&live).unwrap();
        assert_eq!(
            r.add(&[p(0, 46.0, 5.0), p(1, 46.0001, 500.0), p(2, 46.0002, 8.0)])
                .unwrap(),
            2
        );
        assert_eq!(r.points, 2);
        let t = r.finish(&out).unwrap().unwrap();
        assert_eq!(t.points, 2);
        assert!((t.distance_m - 22.24).abs() < 0.1, "{}", t.distance_m);
        assert!(std::fs::read_dir(&live).unwrap().next().is_none());
        let listed = list(&out);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].points, 2);
        std::fs::remove_dir_all(&out).unwrap();
        std::fs::remove_dir_all(&live).unwrap();
    }

    #[test]
    fn recovers_after_crash() {
        let (live, out) = (tmp("live2"), tmp("out2"));
        std::fs::create_dir_all(&live).unwrap();
        let line = serde_json::to_string(&p(0, 46.0, 3.0)).unwrap();
        // Second line cut short, as after a crash.
        std::fs::write(
            live.join("20261212-080000.jsonl"),
            format!("{line}\n{{\"timeMs\":17"),
        )
        .unwrap();
        let rec = recover(&live, &out);
        assert_eq!(rec.len(), 1);
        assert_eq!(rec[0].points, 1);
        assert_eq!(rec[0].name, "GA300Lab-20261212-080000.gpx");
        std::fs::remove_dir_all(&out).unwrap();
        std::fs::remove_dir_all(&live).unwrap();
    }
}
