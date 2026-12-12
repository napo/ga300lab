// SPDX-License-Identifier: AGPL-3.0-or-later
//! RTP/H.264 (RFC 6184, packetization-mode 1) depacketizer: turns RTP
//! payloads into an Annex-B byte stream (`00 00 00 01` + NAL units), which
//! players such as ffplay and VLC open directly.

const START: [u8; 4] = [0, 0, 0, 1];

/// Decodes the `sprop-parameter-sets` value of an SDP `a=fmtp:` line into
/// Annex-B SPS + PPS.
pub fn parameter_sets(fmtp: &str) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(v) = fmtp
        .split(';')
        .find_map(|p| p.trim().strip_prefix("sprop-parameter-sets="))
    {
        for b64 in v.split(',') {
            if let Some(nal) = base64(b64.trim()) {
                out.extend_from_slice(&START);
                out.extend_from_slice(&nal);
            }
        }
    }
    out
}

fn base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes().take_while(|&c| c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[derive(Default)]
pub struct H264Depacketizer {
    fu: Vec<u8>,
    in_fu: bool,
}

impl H264Depacketizer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds one RTP payload; appends complete NAL units (with start codes)
    /// to `out`. Returns the NAL types seen, for statistics.
    pub fn push(&mut self, payload: &[u8], out: &mut Vec<u8>) -> Vec<u8> {
        let mut seen = Vec::new();
        let Some(&first) = payload.first() else {
            return seen;
        };
        match first & 0x1f {
            1..=23 => {
                out.extend_from_slice(&START);
                out.extend_from_slice(payload);
                seen.push(first & 0x1f);
            }
            24 => {
                // STAP-A: 16-bit size + NAL, repeated.
                let mut p = 1;
                while p + 2 <= payload.len() {
                    let n = u16::from_be_bytes([payload[p], payload[p + 1]]) as usize;
                    p += 2;
                    if n == 0 || p + n > payload.len() {
                        break;
                    }
                    out.extend_from_slice(&START);
                    out.extend_from_slice(&payload[p..p + n]);
                    seen.push(payload[p] & 0x1f);
                    p += n;
                }
            }
            28 if payload.len() >= 2 => {
                let (start, end) = (payload[1] & 0x80 != 0, payload[1] & 0x40 != 0);
                if start {
                    self.fu.clear();
                    self.fu.push(first & 0xe0 | payload[1] & 0x1f);
                    self.in_fu = true;
                }
                if self.in_fu {
                    self.fu.extend_from_slice(&payload[2..]);
                    if end {
                        out.extend_from_slice(&START);
                        out.append(&mut self.fu);
                        seen.push(payload[1] & 0x1f);
                        self.in_fu = false;
                    }
                }
            }
            _ => {}
        }
        seen
    }

    /// A lost packet inside a fragmented NAL: drop it.
    pub fn reset(&mut self) {
        self.fu.clear();
        self.in_fu = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprop_from_the_ga300() {
        let b = parameter_sets(
            "packetization-mode=1;profile-level-id=640028;sprop-parameter-sets=Z2QAKKy0BQF/ywgAAH0AAB1MBCA=,aO44sA==",
        );
        assert_eq!(&b[..5], &[0, 0, 0, 1, 0x67]); // SPS
        assert!(b.windows(5).any(|w| w == [0, 0, 0, 1, 0x68])); // PPS
    }

    #[test]
    fn single_stap_and_fragmented() {
        let mut d = H264Depacketizer::new();
        let mut o = Vec::new();
        assert_eq!(d.push(&[0x65, 9, 9], &mut o), vec![5]);
        assert_eq!(o, [0, 0, 0, 1, 0x65, 9, 9]);
        o.clear();
        d.push(&[24, 0, 2, 0x67, 1, 0, 1, 0x68], &mut o);
        assert_eq!(o, [0, 0, 0, 1, 0x67, 1, 0, 0, 0, 1, 0x68]);
        o.clear();
        d.push(&[0x7c, 0x85, 1, 2], &mut o); // FU-A start, type 5, nri 3
        assert!(o.is_empty());
        d.push(&[0x7c, 0x45, 3], &mut o); // end
        assert_eq!(o, [0, 0, 0, 1, 0x65, 1, 2, 3]);
    }
}
