// SPDX-License-Identifier: AGPL-3.0-or-later
//! Minimal RTSP client (RTP interleaved over the control TCP connection) for
//! the camera's live view on port 554.
//!
//! Deliberately cautious: one request at a time, no automatic retries, and
//! `describe` is a read-only step that does not start the stream.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

#[derive(Debug)]
pub enum RtspError {
    Io(std::io::Error),
    Protocol(String),
    /// The camera answered with a non-2xx status.
    Status(u16, String),
}

impl std::fmt::Display for RtspError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            RtspError::Io(e) => write!(f, "RTSP I/O: {e}"),
            RtspError::Protocol(s) => write!(f, "RTSP: {s}"),
            RtspError::Status(c, r) => write!(f, "RTSP status {c} {r}"),
        }
    }
}
impl std::error::Error for RtspError {}
impl From<std::io::Error> for RtspError {
    fn from(e: std::io::Error) -> Self {
        RtspError::Io(e)
    }
}
pub type Result<T> = std::result::Result<T, RtspError>;

#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub reason: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// One media section of an SDP description.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Media {
    pub kind: String,
    pub payload_types: Vec<u8>,
    pub control: Option<String>,
    /// `a=rtpmap:` values, e.g. `26 JPEG/90000`.
    pub rtpmap: Vec<String>,
    pub fmtp: Vec<String>,
}

pub fn parse_sdp(text: &str) -> Vec<Media> {
    let mut out: Vec<Media> = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(m) = line.strip_prefix("m=") {
            let mut it = m.split_whitespace();
            let kind = it.next().unwrap_or("").to_string();
            let payload_types = it.skip(2).filter_map(|p| p.parse().ok()).collect();
            out.push(Media {
                kind,
                payload_types,
                ..Media::default()
            });
        } else if let Some(cur) = out.last_mut() {
            if let Some(v) = line.strip_prefix("a=control:") {
                cur.control = Some(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("a=rtpmap:") {
                cur.rtpmap.push(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("a=fmtp:") {
                cur.fmtp.push(v.trim().to_string());
            }
        }
    }
    out
}

/// What the next read from the connection produced.
#[derive(Debug)]
pub enum Item {
    Response(Response),
    Packet { channel: u8, data: Vec<u8> },
}

pub struct RtspClient {
    stream: TcpStream,
    buf: Vec<u8>,
    url: String,
    cseq: u32,
    session: Option<String>,
}

impl RtspClient {
    pub fn connect(url: &str, timeout: Duration) -> Result<Self> {
        let rest = url
            .strip_prefix("rtsp://")
            .ok_or_else(|| RtspError::Protocol("URL must start with rtsp://".into()))?;
        let hostport = rest.split('/').next().unwrap_or("");
        let hostport = if hostport.contains(':') {
            hostport.to_string()
        } else {
            format!("{hostport}:554")
        };
        let addr = hostport
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| RtspError::Protocol("cannot resolve host".into()))?;
        let stream = TcpStream::connect_timeout(&addr, timeout)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        stream.set_nodelay(true)?;
        Ok(Self {
            stream,
            buf: Vec::new(),
            url: url.to_string(),
            cseq: 0,
            session: None,
        })
    }

    pub fn set_read_timeout(&mut self, t: Duration) -> Result<()> {
        self.stream.set_read_timeout(Some(t))?;
        Ok(())
    }

    fn fill(&mut self) -> Result<()> {
        let mut tmp = [0u8; 16 * 1024];
        let n = self.stream.read(&mut tmp)?;
        if n == 0 {
            return Err(RtspError::Protocol(
                "connection closed by the camera".into(),
            ));
        }
        self.buf.extend_from_slice(&tmp[..n]);
        Ok(())
    }

    /// Reads the next response or interleaved RTP/RTCP packet.
    pub fn next_item(&mut self) -> Result<Item> {
        loop {
            if self.buf.first() == Some(&b'$') {
                if self.buf.len() >= 4 {
                    let len = u16::from_be_bytes([self.buf[2], self.buf[3]]) as usize;
                    if self.buf.len() >= 4 + len {
                        let channel = self.buf[1];
                        let data = self.buf[4..4 + len].to_vec();
                        self.buf.drain(..4 + len);
                        return Ok(Item::Packet { channel, data });
                    }
                }
            } else if let Some(pos) = find(&self.buf, b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&self.buf[..pos]).into_owned();
                let mut lines = head.split("\r\n");
                let status_line = lines.next().unwrap_or("");
                let mut parts = status_line.splitn(3, ' ');
                let proto = parts.next().unwrap_or("");
                if !proto.starts_with("RTSP/") {
                    return Err(RtspError::Protocol(format!(
                        "unexpected data: {status_line:?}"
                    )));
                }
                let status: u16 = parts
                    .next()
                    .and_then(|s| s.parse().ok())
                    .ok_or_else(|| RtspError::Protocol(format!("bad status: {status_line:?}")))?;
                let reason = parts.next().unwrap_or("").to_string();
                let headers: Vec<(String, String)> = lines
                    .filter_map(|l| l.split_once(':'))
                    .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                    .collect();
                let body_len = headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                    .and_then(|(_, v)| v.parse::<usize>().ok())
                    .unwrap_or(0);
                if self.buf.len() >= pos + 4 + body_len {
                    let body = self.buf[pos + 4..pos + 4 + body_len].to_vec();
                    self.buf.drain(..pos + 4 + body_len);
                    return Ok(Item::Response(Response {
                        status,
                        reason,
                        headers,
                        body,
                    }));
                }
            }
            self.fill()?;
        }
    }

    /// Sends one request and waits for its response, skipping any media
    /// packets that arrive in between.
    pub fn request(
        &mut self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
    ) -> Result<Response> {
        self.cseq += 1;
        let mut req = format!("{method} {url} RTSP/1.0\r\nCSeq: {}\r\n", self.cseq);
        req.push_str("User-Agent: GA300Lab\r\n");
        if let Some(s) = &self.session {
            req.push_str(&format!("Session: {s}\r\n"));
        }
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        req.push_str("\r\n");
        self.stream.write_all(req.as_bytes())?;
        loop {
            match self.next_item()? {
                Item::Response(r) => {
                    if let Some(s) = r.header("Session") {
                        self.session = Some(s.split(';').next().unwrap_or(s).trim().to_string());
                    }
                    return if (200..300).contains(&r.status) {
                        Ok(r)
                    } else {
                        Err(RtspError::Status(r.status, r.reason))
                    };
                }
                Item::Packet { .. } => {}
            }
        }
    }

    pub fn options(&mut self) -> Result<Response> {
        let url = self.url.clone();
        self.request("OPTIONS", &url, &[])
    }

    /// Read-only: asks for the stream description, does not start anything.
    pub fn describe(&mut self) -> Result<(Response, Vec<Media>)> {
        let url = self.url.clone();
        let r = self.request("DESCRIBE", &url, &[("Accept", "application/sdp")])?;
        let media = parse_sdp(&String::from_utf8_lossy(&r.body));
        Ok((r, media))
    }

    /// Asks for the track on interleaved channels `channel` (RTP) and
    /// `channel + 1` (RTCP) of this same connection.
    pub fn setup_tcp(&mut self, media: &Media, channel: u8) -> Result<Response> {
        let url = track_url(&self.url, media.control.as_deref());
        let transport = format!(
            "RTP/AVP/TCP;unicast;interleaved={}-{}",
            channel,
            channel + 1
        );
        self.request("SETUP", &url, &[("Transport", &transport)])
    }

    /// Starts the stream. Packets then arrive through [`next_item`].
    pub fn play(&mut self) -> Result<Response> {
        let url = self.url.clone();
        self.request("PLAY", &url, &[("Range", "npt=0.000-")])
    }

    /// Keeps the session alive during a long stream. The response is read
    /// later by `next_item` and ignored by the caller.
    pub fn send_keepalive(&mut self) -> Result<()> {
        self.cseq += 1;
        let mut req = format!("OPTIONS {} RTSP/1.0\r\nCSeq: {}\r\n", self.url, self.cseq);
        if let Some(s) = &self.session {
            req.push_str(&format!("Session: {s}\r\n"));
        }
        req.push_str("\r\n");
        self.stream.write_all(req.as_bytes())?;
        Ok(())
    }

    /// Politely ends the session. Errors are ignored: the camera may already
    /// have closed the connection.
    pub fn teardown(&mut self) {
        if self.session.is_some() {
            let url = self.url.clone();
            let _ = self.request("TEARDOWN", &url, &[]);
        }
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn track_url(base: &str, control: Option<&str>) -> String {
    match control {
        None | Some("") | Some("*") => base.to_string(),
        Some(c) if c.starts_with("rtsp://") => c.to_string(),
        Some(c) => {
            let b = base.trim_end_matches('/');
            format!("{b}/{}", c.trim_start_matches('/'))
        }
    }
}

// ---------- RTP ----------

#[derive(Debug, Clone, PartialEq)]
pub struct RtpPacket<'a> {
    pub payload_type: u8,
    pub marker: bool,
    pub sequence: u16,
    pub timestamp: u32,
    pub payload: &'a [u8],
}

pub fn parse_rtp(data: &[u8]) -> Option<RtpPacket<'_>> {
    if data.len() < 12 || data[0] >> 6 != 2 {
        return None;
    }
    let csrc = (data[0] & 0x0f) as usize;
    let mut off = 12 + csrc * 4;
    if data[0] & 0x10 != 0 {
        if data.len() < off + 4 {
            return None;
        }
        off += 4 + u16::from_be_bytes([data[off + 2], data[off + 3]]) as usize * 4;
    }
    let mut end = data.len();
    if data[0] & 0x20 != 0 {
        end = end.checked_sub(*data.last()? as usize)?;
    }
    if off > end {
        return None;
    }
    Some(RtpPacket {
        payload_type: data[1] & 0x7f,
        marker: data[1] & 0x80 != 0,
        sequence: u16::from_be_bytes([data[2], data[3]]),
        timestamp: u32::from_be_bytes([data[4], data[5], data[6], data[7]]),
        payload: &data[off..end],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdp_media() {
        let sdp = "v=0\r\nm=video 0 RTP/AVP 26\r\na=rtpmap:26 JPEG/90000\r\na=control:track1\r\n";
        let m = parse_sdp(sdp);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].kind, "video");
        assert_eq!(m[0].payload_types, vec![26]);
        assert_eq!(m[0].control.as_deref(), Some("track1"));
        assert_eq!(
            track_url("rtsp://h/x?W=1", m[0].control.as_deref()),
            "rtsp://h/x?W=1/track1"
        );
    }

    #[test]
    fn rtp_header() {
        let mut p = vec![0x80, 0x80 | 26, 0, 7, 0, 0, 0, 9, 1, 2, 3, 4];
        p.extend_from_slice(&[0xAA, 0xBB]);
        let r = parse_rtp(&p).unwrap();
        assert_eq!(
            (r.payload_type, r.marker, r.sequence, r.timestamp),
            (26, true, 7, 9)
        );
        assert_eq!(r.payload, &[0xAA, 0xBB]);
    }
}
