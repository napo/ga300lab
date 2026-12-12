// SPDX-License-Identifier: AGPL-3.0-or-later
//! Live view: reads the camera's RTSP/H.264 stream and hands complete access
//! units to a callback (the UI decodes them with WebCodecs).
//!
//! Message format sent to the UI: 1 byte kind (0 = SPS/PPS in Annex-B,
//! 1 = keyframe, 2 = other frame), 4 bytes RTP timestamp (big endian), then
//! the access unit in Annex-B.

use icatch_ptpip::Camera;
use icatch_ptpip::h264::{H264Depacketizer, parameter_sets};
use icatch_ptpip::rtsp::{Item, RtspClient, RtspError, parse_rtp};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const KIND_CONFIG: u8 = 0;
pub const KIND_KEY: u8 = 1;
pub const KIND_DELTA: u8 = 2;

pub fn message(kind: u8, timestamp: u32, data: &[u8]) -> Vec<u8> {
    let mut m = Vec::with_capacity(5 + data.len());
    m.push(kind);
    m.extend_from_slice(&timestamp.to_be_bytes());
    m.extend_from_slice(data);
    m
}

/// An open, playing stream. `run` consumes it on a worker thread.
pub struct Stream {
    rtsp: RtspClient,
    config: Vec<u8>,
}

/// Opens the stream (OPTIONS, DESCRIBE, SETUP, PLAY). Blocking.
pub fn open(host: &str, width: u32, height: u32) -> Result<Stream, String> {
    let url = Camera::live_view_url(host, width, height, 15, 2_000_000);
    let mut rtsp = RtspClient::connect(&url, Duration::from_secs(5)).map_err(|e| e.to_string())?;
    let (_, media) = rtsp.describe().map_err(|e| e.to_string())?;
    let video = media
        .iter()
        .find(|m| m.kind == "video" && m.rtpmap.iter().any(|r| r.contains("H264")))
        .ok_or("the camera did not offer an H.264 stream")?;
    let config: Vec<u8> = video.fmtp.iter().flat_map(|f| parameter_sets(f)).collect();
    if config.is_empty() {
        return Err("the stream description has no SPS/PPS".into());
    }
    rtsp.setup_tcp(video, 0).map_err(|e| e.to_string())?;
    rtsp.play().map_err(|e| e.to_string())?;
    rtsp.set_read_timeout(Duration::from_secs(1))
        .map_err(|e| e.to_string())?;
    Ok(Stream { rtsp, config })
}

/// Pumps frames to `send` until `stop` is set, the camera goes quiet for 5 s,
/// or `send` returns false (the UI went away). Returns the reason, if it was
/// an error.
pub fn run(
    mut s: Stream,
    stop: Arc<AtomicBool>,
    mut send: impl FnMut(Vec<u8>) -> bool,
) -> Option<String> {
    if !send(message(KIND_CONFIG, 0, &s.config)) {
        s.rtsp.teardown();
        return None;
    }
    let mut dep = H264Depacketizer::new();
    let mut au: Vec<u8> = Vec::new();
    let mut is_key = false;
    let mut last_seq: Option<u16> = None;
    // After a lost packet, wait for the next keyframe before showing anything.
    let mut need_key = false;
    let mut last_data = Instant::now();
    let mut last_keepalive = Instant::now();
    let mut error = None;

    while !stop.load(Ordering::Relaxed) {
        if last_keepalive.elapsed() > Duration::from_secs(20) {
            let _ = s.rtsp.send_keepalive();
            last_keepalive = Instant::now();
        }
        let item = match s.rtsp.next_item() {
            Ok(i) => i,
            Err(RtspError::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                if last_data.elapsed() > Duration::from_secs(5) {
                    error = Some("no video from the camera for 5 seconds".to_string());
                    break;
                }
                continue;
            }
            Err(e) => {
                error = Some(e.to_string());
                break;
            }
        };
        let Item::Packet { channel: 0, data } = item else {
            continue;
        };
        last_data = Instant::now();
        let Some(p) = parse_rtp(&data) else { continue };
        if last_seq.is_some_and(|l| p.sequence != l.wrapping_add(1)) {
            dep.reset();
            au.clear();
            is_key = false;
            need_key = true;
        }
        last_seq = Some(p.sequence);
        if dep.push(p.payload, &mut au).contains(&5) {
            is_key = true;
        }
        if p.marker {
            if !au.is_empty() && (!need_key || is_key) {
                need_key = false;
                let kind = if is_key { KIND_KEY } else { KIND_DELTA };
                if !send(message(kind, p.timestamp, &au)) {
                    break;
                }
            }
            au.clear();
            is_key = false;
        }
    }
    s.rtsp.teardown();
    error
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_layout() {
        assert_eq!(message(KIND_KEY, 0x01020304, &[9]), [1, 1, 2, 3, 4, 9]);
    }
}
