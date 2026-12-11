//! End to end: a photo with an EXIF time and a video with an `mvhd` time,
//! matched to a GPX track; outputs written to a separate folder.

use chrono::Duration;
use ga300_geo::geotag::{
    CameraClock, CameraZone, Outcome, match_files, parse_offset, write_results,
};
use ga300_geo::media::{read_photo_gps, video_time};
use ga300_geo::track::Track;
use little_exif::exif_tag::ExifTag;
use little_exif::metadata::Metadata;
use std::path::PathBuf;

const GPX: &str = r#"<?xml version="1.0"?>
<gpx version="1.1" creator="test" xmlns="http://www.topografix.com/GPX/1/1"><trk><trkseg>
<trkpt lat="46.0000" lon="11.0000"><ele>100</ele><time>2026-12-10T17:00:00Z</time></trkpt>
<trkpt lat="46.0010" lon="11.0010"><ele>110</ele><time>2026-12-10T17:00:10Z</time></trkpt>
<trkpt lat="46.0020" lon="11.0020"><ele>120</ele><time>2026-12-10T17:00:20Z</time></trkpt>
<trkpt lat="46.0030" lon="11.0030"><ele>130</ele><time>2026-12-10T17:00:30Z</time></trkpt>
</trkseg></trk></gpx>"#;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ga300-geo-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Minimal MP4: ftyp + moov/mvhd (version 0) with a creation time and length.
fn mp4(created_1904: u32, timescale: u32, duration: u32) -> Vec<u8> {
    let mut mvhd = vec![0u8; 4]; // version 0, flags
    for v in [created_1904, created_1904, timescale, duration] {
        mvhd.extend_from_slice(&v.to_be_bytes());
    }
    mvhd.extend_from_slice(&[0u8; 80]); // rest of mvhd, unused here
    let boxed = |name: &[u8], body: &[u8]| {
        let mut b = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        b.extend_from_slice(name);
        b.extend_from_slice(body);
        b
    };
    let mut out = boxed(b"ftyp", b"isom\0\0\0\0isom");
    out.extend(boxed(b"free", &[0u8; 16]));
    out.extend(boxed(b"moov", &boxed(b"mvhd", &mvhd)));
    out
}

#[test]
fn photo_and_video() {
    let src = tmp("src");
    let out = tmp("out");

    // Photo taken at 18:00:05 camera time (UTC+1) = 17:00:05Z.
    let photo = src.join("PHOTO0001.JPG");
    std::fs::copy("tests/data/tiny.jpg", &photo).unwrap();
    let mut md = Metadata::new();
    md.set_tag(ExifTag::DateTimeOriginal("2026:12:10 18:00:05".into()));
    md.write_to_file(&photo).unwrap();

    // Video from 18:00:12 for 15 s = 17:00:12Z – 17:00:27Z.
    // Seconds from 1904-01-01 to 2026-12-10 18:00:12.
    let base = chrono::NaiveDate::from_ymd_opt(1904, 1, 1)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap();
    let start = chrono::NaiveDate::from_ymd_opt(2026, 12, 10)
        .unwrap()
        .and_hms_opt(18, 0, 12)
        .unwrap();
    let secs = (start - base).num_seconds() as u32;
    let video = src.join("VIDEO0001.MP4");
    std::fs::write(&video, mp4(secs, 1000, 15_000)).unwrap();
    let (t, d) = video_time(&video).unwrap();
    assert_eq!((t, d), (start, 15.0));

    // A photo outside the track.
    let late = src.join("PHOTO0002.JPG");
    std::fs::copy("tests/data/tiny.jpg", &late).unwrap();
    let mut md = Metadata::new();
    md.set_tag(ExifTag::DateTimeOriginal("2026:12:10 19:00:00".into()));
    md.write_to_file(&late).unwrap();

    let track = Track::from_gpx(GPX.as_bytes()).unwrap();
    let clock = CameraClock {
        zone: CameraZone::Fixed(parse_offset("+01:00").unwrap()),
        correction: Duration::zero(),
    };
    let files = ga300_geo::geotag::collect_media(std::slice::from_ref(&src));
    assert_eq!(files.len(), 3);
    let matches = match_files(&track, &files, &clock, Duration::seconds(60));

    let by_name = |n: &str| matches.iter().find(|m| m.file.ends_with(n)).unwrap();
    match &by_name("PHOTO0001.JPG").outcome {
        Outcome::Photo(f) => {
            assert!((f.lat - 46.0005).abs() < 1e-9 && (f.lon - 11.0005).abs() < 1e-9)
        }
        o => panic!("unexpected {o:?}"),
    }
    match &by_name("VIDEO0001.MP4").outcome {
        // interpolated start (17:00:12), inner point 17:00:20, interpolated end (17:00:27)
        Outcome::Video { points } => assert_eq!(points.len(), 3),
        o => panic!("unexpected {o:?}"),
    }
    assert_eq!(by_name("PHOTO0002.JPG").outcome, Outcome::NoPosition);

    let written = write_results(&matches, &out).unwrap();
    assert_eq!(written.len(), 2);
    let (lat, lon) = read_photo_gps(&out.join("PHOTO0001.JPG")).unwrap();
    assert!(
        (lat - 46.0005).abs() < 1e-6 && (lon - 11.0005).abs() < 1e-6,
        "{lat} {lon}"
    );
    // The original is untouched.
    assert!(read_photo_gps(&photo).is_none());
    let gpx = Track::from_gpx_file(&out.join("VIDEO0001.gpx")).unwrap();
    assert_eq!(gpx.points().len(), 3);

    // A frame 4 s into the video: 17:00:16Z.
    let f = ga300_geo::position_in_video(
        &track,
        by_name("VIDEO0001.MP4").start.unwrap(),
        4.0,
        Duration::seconds(60),
    )
    .unwrap();
    assert!((f.lat - 46.0016).abs() < 1e-9);

    std::fs::remove_dir_all(&src).unwrap();
    std::fs::remove_dir_all(&out).unwrap();
}
