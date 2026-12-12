// SPDX-License-Identifier: AGPL-3.0-or-later
//! A GPS track: read from GPX, position at any instant, write back as GPX.

use chrono::{DateTime, Duration, Utc};
use std::io::{BufRead, Write};
use std::path::Path;

/// A position at a moment in time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fix {
    pub time: DateTime<Utc>,
    pub lat: f64,
    pub lon: f64,
    pub ele: Option<f64>,
}

/// Time-ordered track points (all segments and tracks of a GPX file merged).
#[derive(Debug, Clone, Default)]
pub struct Track {
    points: Vec<Fix>,
}

impl Track {
    pub fn from_points(mut points: Vec<Fix>) -> Track {
        points.sort_by_key(|p| p.time);
        points.dedup_by_key(|p| p.time);
        Track { points }
    }

    /// Reads track points (and timed waypoints) from GPX. Points without a
    /// time are skipped, as they cannot be matched.
    pub fn from_gpx<R: BufRead>(reader: R) -> Result<Track, String> {
        let g = gpx::read(reader).map_err(|e| format!("GPX: {e}"))?;
        let mut points = Vec::new();
        let mut add = |w: &gpx::Waypoint| {
            let Some(t) = &w.time else { return };
            let Ok(s) = t.format() else { return };
            let Ok(time) = DateTime::parse_from_rfc3339(&s) else {
                return;
            };
            let p = w.point();
            points.push(Fix {
                time: time.with_timezone(&Utc),
                lat: p.y(),
                lon: p.x(),
                ele: w.elevation,
            });
        };
        for t in &g.tracks {
            for s in &t.segments {
                s.points.iter().for_each(&mut add);
            }
        }
        for r in &g.routes {
            r.points.iter().for_each(&mut add);
        }
        g.waypoints.iter().for_each(&mut add);
        if points.is_empty() {
            return Err("GPX: no points with a time".into());
        }
        Ok(Track::from_points(points))
    }

    pub fn from_gpx_file(path: &Path) -> Result<Track, String> {
        let f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Track::from_gpx(std::io::BufReader::new(f))
    }

    pub fn points(&self) -> &[Fix] {
        &self.points
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn start(&self) -> Option<DateTime<Utc>> {
        self.points.first().map(|p| p.time)
    }

    pub fn end(&self) -> Option<DateTime<Utc>> {
        self.points.last().map(|p| p.time)
    }

    /// Position at `t`, interpolated linearly between the two surrounding
    /// points. `None` if `t` is outside the track, or if the surrounding
    /// points are more than `max_gap` apart (GPS signal lost).
    pub fn position_at(&self, t: DateTime<Utc>, max_gap: Duration) -> Option<Fix> {
        let i = self.points.partition_point(|p| p.time < t);
        if let Some(p) = self.points.get(i)
            && p.time == t
        {
            return Some(*p);
        }
        if i == 0 || i >= self.points.len() {
            return None;
        }
        let (a, b) = (&self.points[i - 1], &self.points[i]);
        if b.time - a.time > max_gap {
            return None;
        }
        let span = (b.time - a.time).num_milliseconds() as f64;
        let k = (t - a.time).num_milliseconds() as f64 / span;
        let lerp = |x: f64, y: f64| x + (y - x) * k;
        Some(Fix {
            time: t,
            lat: lerp(a.lat, b.lat),
            lon: lerp(a.lon, b.lon),
            ele: match (a.ele, b.ele) {
                (Some(x), Some(y)) => Some(lerp(x, y)),
                _ => None,
            },
        })
    }

    /// Points from `from` to `to`, with interpolated points at both ends when
    /// available: the path followed during a video.
    pub fn between(&self, from: DateTime<Utc>, to: DateTime<Utc>, max_gap: Duration) -> Vec<Fix> {
        let mut out = Vec::new();
        if let Some(p) = self.position_at(from, max_gap) {
            out.push(p);
        }
        out.extend(
            self.points
                .iter()
                .filter(|p| p.time > from && p.time < to)
                .copied(),
        );
        if to > from
            && let Some(p) = self.position_at(to, max_gap)
        {
            out.push(p);
        }
        out
    }
}

/// Writes points as a GPX 1.1 track.
pub fn write_gpx<W: Write>(mut w: W, name: &str, points: &[Fix]) -> std::io::Result<()> {
    writeln!(w, r#"<?xml version="1.0" encoding="UTF-8"?>"#)?;
    writeln!(
        w,
        r#"<gpx version="1.1" creator="GA300Lab" xmlns="http://www.topografix.com/GPX/1/1">"#
    )?;
    writeln!(
        w,
        "  <trk>\n    <name>{}</name>\n    <trkseg>",
        xml_escape(name)
    )?;
    for p in points {
        write!(w, r#"      <trkpt lat="{:.7}" lon="{:.7}">"#, p.lat, p.lon)?;
        if let Some(e) = p.ele {
            write!(w, "<ele>{e:.1}</ele>")?;
        }
        writeln!(
            w,
            "<time>{}</time></trkpt>",
            p.time.format("%Y-%m-%dT%H:%M:%S%.3fZ")
        )?;
    }
    writeln!(w, "    </trkseg>\n  </trk>\n</gpx>")
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    const GPX: &str = r#"<?xml version="1.0"?>
<gpx version="1.1" creator="test" xmlns="http://www.topografix.com/GPX/1/1">
 <trk><trkseg>
  <trkpt lat="46.0700" lon="11.1200"><ele>200</ele><time>2026-12-10T17:00:00Z</time></trkpt>
  <trkpt lat="46.0710" lon="11.1220"><ele>210</ele><time>2026-12-10T17:00:10Z</time></trkpt>
  <trkpt lat="46.0720" lon="11.1240"><time>2026-12-10T17:05:00Z</time></trkpt>
  <trkpt lat="46.0730" lon="11.1250"><time>2026-12-10T17:05:05+00:00</time></trkpt>
 </trkseg></trk>
</gpx>"#;

    #[test]
    fn reads_gpx_and_interpolates() {
        let tr = Track::from_gpx(GPX.as_bytes()).unwrap();
        assert_eq!(tr.points().len(), 4);
        let gap = Duration::seconds(30);
        let p = tr.position_at(t("2026-12-10T17:00:05Z"), gap).unwrap();
        assert!((p.lat - 46.0705).abs() < 1e-9 && (p.lon - 11.1210).abs() < 1e-9);
        assert_eq!(p.ele, Some(205.0));
        // Exact point.
        assert_eq!(
            tr.position_at(t("2026-12-10T17:00:10Z"), gap).unwrap().lat,
            46.0710
        );
        // Inside a 290 s gap: no position.
        assert!(tr.position_at(t("2026-12-10T17:02:00Z"), gap).is_none());
        // Before and after the track.
        assert!(tr.position_at(t("2026-12-10T16:59:59Z"), gap).is_none());
        assert!(tr.position_at(t("2026-12-10T17:05:06Z"), gap).is_none());
    }

    #[test]
    fn between_and_write() {
        let tr = Track::from_gpx(GPX.as_bytes()).unwrap();
        let seg = tr.between(
            t("2026-12-10T17:00:02Z"),
            t("2026-12-10T17:00:08Z"),
            Duration::seconds(30),
        );
        assert_eq!(seg.len(), 2); // interpolated start and end, no inner points
        let seg = tr.between(
            t("2026-12-10T17:00:02Z"),
            t("2026-12-10T17:05:02Z"),
            Duration::seconds(30),
        );
        assert_eq!(seg.len(), 4); // start, 2 inner, end
        let mut out = Vec::new();
        write_gpx(&mut out, "FILE<1>", &seg).unwrap();
        let again = Track::from_gpx(out.as_slice()).unwrap();
        assert_eq!(again.points().len(), 4);
        assert!(String::from_utf8(out).unwrap().contains("FILE&lt;1&gt;"));
    }

    #[test]
    fn rejects_gpx_without_times() {
        let g = r#"<gpx version="1.1" creator="x"><trk><trkseg><trkpt lat="1" lon="2"/></trkseg></trk></gpx>"#;
        assert!(Track::from_gpx(g.as_bytes()).is_err());
    }
}
