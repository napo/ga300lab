// SPDX-License-Identifier: AGPL-3.0-or-later
//! PTP/IP transport (CIPA DC-X005): framing on top of two TCP connections,
//! one for commands/data and one for events. Default port 15740.

use crate::ptp::{PtpError, Reader, Result, Writer};
use std::io::{Read, Write};
use std::net::TcpStream;

pub const PORT: u16 = 15740;
pub const PROTOCOL_VERSION: u32 = 0x0001_0000;

pub const INIT_COMMAND_REQUEST: u32 = 1;
pub const INIT_COMMAND_ACK: u32 = 2;
pub const INIT_EVENT_REQUEST: u32 = 3;
pub const INIT_EVENT_ACK: u32 = 4;
pub const INIT_FAIL: u32 = 5;
pub const OPERATION_REQUEST: u32 = 6;
pub const OPERATION_RESPONSE: u32 = 7;
pub const EVENT: u32 = 8;
pub const START_DATA: u32 = 9;
pub const DATA: u32 = 10;
pub const CANCEL: u32 = 11;
pub const END_DATA: u32 = 12;
pub const PROBE_REQUEST: u32 = 13;
pub const PROBE_RESPONSE: u32 = 14;

/// Data phase field of an OperationRequest.
pub const DATA_PHASE_NONE_OR_IN: u32 = 1;
pub const DATA_PHASE_OUT: u32 = 2;

const MAX_PACKET: usize = 64 * 1024 * 1024;

pub fn write_packet(s: &mut impl Write, kind: u32, payload: &[u8]) -> Result<()> {
    let len = (8 + payload.len()) as u32;
    let mut buf = Vec::with_capacity(len as usize);
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(&kind.to_le_bytes());
    buf.extend_from_slice(payload);
    s.write_all(&buf)?;
    Ok(())
}

pub fn read_packet(s: &mut impl Read) -> Result<(u32, Vec<u8>)> {
    let mut hdr = [0u8; 8];
    s.read_exact(&mut hdr)?;
    let len = u32::from_le_bytes(hdr[0..4].try_into().unwrap()) as usize;
    let kind = u32::from_le_bytes(hdr[4..8].try_into().unwrap());
    if !(8..=MAX_PACKET).contains(&len) {
        return Err(PtpError::Protocol(format!("invalid packet length: {len}")));
    }
    let mut payload = vec![0u8; len - 8];
    s.read_exact(&mut payload)?;
    Ok((kind, payload))
}

pub fn init_command_request(guid: &[u8; 16], name: &str) -> Vec<u8> {
    let mut w = Writer::default();
    w.buf.extend_from_slice(guid);
    // friendly name: UTF-16LE null-terminated, no length prefix
    for u in name.encode_utf16().chain(std::iter::once(0)) {
        w.u16(u);
    }
    w.u32(PROTOCOL_VERSION);
    w.buf
}

/// Returns the connection number from an InitCommandAck payload.
pub fn parse_init_command_ack(p: &[u8]) -> Result<u32> {
    Reader::new(p).u32()
}

/// A PTP event received on the event channel.
#[derive(Debug, Clone)]
pub struct Event {
    pub code: u16,
    pub transaction_id: u32,
    pub params: Vec<u32>,
}

impl Event {
    pub fn parse(p: &[u8]) -> Result<Self> {
        let mut r = Reader::new(p);
        let code = r.u16()?;
        let transaction_id = r.u32()?;
        let mut params = Vec::new();
        while r.remaining() >= 4 {
            params.push(r.u32()?);
        }
        Ok(Self {
            code,
            transaction_id,
            params,
        })
    }
}

/// Reads one event, answering keep-alive probes transparently.
pub fn read_event(s: &mut TcpStream) -> Result<Event> {
    loop {
        let (kind, p) = read_packet(s)?;
        match kind {
            EVENT => return Event::parse(&p),
            PROBE_REQUEST => write_packet(s, PROBE_RESPONSE, &[])?,
            other => {
                return Err(PtpError::Protocol(format!(
                    "unexpected packet on event channel: {other}"
                )));
            }
        }
    }
}
