// SPDX-License-Identifier: AGPL-3.0-or-later
//! High-level camera client.

use crate::ptp::{
    self, DeviceInfo, ObjectInfo, PropDesc, PropValue, PtpError, Reader, Result, StorageInfo,
    Writer, op,
};
use crate::ptpip::{self, *};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Default camera address on its own Wi-Fi network.
pub const DEFAULT_HOST: &str = "192.168.1.1";

pub struct Response {
    pub code: u16,
    pub params: Vec<u32>,
    pub data: Vec<u8>,
}

pub struct Camera {
    cmd: TcpStream,
    next_tid: u32,
    pub connection_number: u32,
    session_open: bool,
}

impl Camera {
    /// Handshake on both channels. Returns the camera and the event stream,
    /// which the caller should read on its own thread (see `ptpip::read_event`).
    pub fn connect(host: &str, name: &str) -> Result<(Camera, TcpStream)> {
        Self::connect_port(host, ptpip::PORT, name)
    }

    pub fn connect_port(host: &str, port: u16, name: &str) -> Result<(Camera, TcpStream)> {
        let addr = (host, port)
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| PtpError::Protocol(format!("cannot resolve host: {host}")))?;
        let timeout = Duration::from_secs(10);

        let mut cmd = TcpStream::connect_timeout(&addr, timeout)?;
        cmd.set_read_timeout(Some(Duration::from_secs(30)))?;
        cmd.set_nodelay(true)?;
        let guid = guid_for(name);
        write_packet(
            &mut cmd,
            INIT_COMMAND_REQUEST,
            &init_command_request(&guid, name),
        )?;
        let (kind, p) = read_packet(&mut cmd)?;
        let connection_number = match kind {
            INIT_COMMAND_ACK => parse_init_command_ack(&p)?,
            INIT_FAIL => {
                return Err(PtpError::Protocol(format!(
                    "InitFail, reason {:?}",
                    Reader::new(&p).u32().ok()
                )));
            }
            k => {
                return Err(PtpError::Protocol(format!(
                    "expected InitCommandAck, got {k}"
                )));
            }
        };

        let mut ev = TcpStream::connect_timeout(&addr, timeout)?;
        let mut w = Writer::default();
        w.u32(connection_number);
        write_packet(&mut ev, INIT_EVENT_REQUEST, &w.buf)?;
        let (kind, _) = read_packet(&mut ev)?;
        if kind != INIT_EVENT_ACK {
            return Err(PtpError::Protocol(format!(
                "expected InitEventAck, got {kind}"
            )));
        }

        Ok((
            Camera {
                cmd,
                next_tid: 0,
                connection_number,
                session_open: false,
            },
            ev,
        ))
    }

    /// Runs one PTP transaction. `data_out` is sent to the camera if present;
    /// any data coming from the camera is returned in `Response::data`.
    /// A response code other than OK becomes `PtpError::Response`.
    pub fn transaction(
        &mut self,
        code: u16,
        params: &[u32],
        data_out: Option<&[u8]>,
    ) -> Result<Response> {
        let r = self.transaction_raw(code, params, data_out)?;
        if r.code != 0x2001 {
            return Err(PtpError::Response(r.code));
        }
        Ok(r)
    }

    /// Like `transaction` but returns non-OK responses instead of failing.
    pub fn transaction_raw(
        &mut self,
        code: u16,
        params: &[u32],
        data_out: Option<&[u8]>,
    ) -> Result<Response> {
        let tid = if code == op::OPEN_SESSION {
            self.next_tid = 1;
            0
        } else {
            let t = self.next_tid;
            self.next_tid = self.next_tid.wrapping_add(1);
            t
        };

        let mut w = Writer::default();
        w.u32(if data_out.is_some() {
            DATA_PHASE_OUT
        } else {
            DATA_PHASE_NONE_OR_IN
        });
        w.u16(code).u32(tid);
        for p in params {
            w.u32(*p);
        }
        write_packet(&mut self.cmd, OPERATION_REQUEST, &w.buf)?;

        if let Some(data) = data_out {
            let mut w = Writer::default();
            w.u32(tid).u64(data.len() as u64);
            write_packet(&mut self.cmd, START_DATA, &w.buf)?;
            let mut w = Writer::default();
            w.u32(tid);
            w.buf.extend_from_slice(data);
            write_packet(&mut self.cmd, END_DATA, &w.buf)?;
        }

        let mut data = Vec::new();
        loop {
            let (kind, p) = read_packet(&mut self.cmd)?;
            match kind {
                START_DATA => {
                    let mut r = Reader::new(&p);
                    let _tid = r.u32()?;
                    let total = r.u64()?;
                    data.reserve(total.min(64 << 20) as usize);
                }
                DATA | END_DATA => data.extend_from_slice(&p[4.min(p.len())..]),
                OPERATION_RESPONSE => {
                    let mut r = Reader::new(&p);
                    let code = r.u16()?;
                    let _tid = r.u32()?;
                    let mut params = Vec::new();
                    while r.remaining() >= 4 {
                        params.push(r.u32()?);
                    }
                    return Ok(Response { code, params, data });
                }
                PROBE_REQUEST => write_packet(&mut self.cmd, PROBE_RESPONSE, &[])?,
                k => {
                    return Err(PtpError::Protocol(format!(
                        "unexpected packet on command channel: {k}"
                    )));
                }
            }
        }
    }

    // ---- standard operations ----

    pub fn device_info(&mut self) -> Result<DeviceInfo> {
        DeviceInfo::parse(&self.transaction(op::GET_DEVICE_INFO, &[], None)?.data)
    }

    pub fn open_session(&mut self) -> Result<()> {
        match self.transaction(op::OPEN_SESSION, &[1], None) {
            Ok(_) | Err(PtpError::Response(0x201E)) => {
                self.session_open = true;
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    pub fn close_session(&mut self) -> Result<()> {
        if self.session_open {
            self.session_open = false;
            self.transaction(op::CLOSE_SESSION, &[], None)?;
        }
        Ok(())
    }

    pub fn prop_desc(&mut self, code: u16) -> Result<PropDesc> {
        PropDesc::parse(
            &self
                .transaction(op::GET_DEVICE_PROP_DESC, &[code as u32], None)?
                .data,
        )
    }

    pub fn get_prop(&mut self, code: u16, datatype: u16) -> Result<PropValue> {
        let r = self.transaction(op::GET_DEVICE_PROP_VALUE, &[code as u32], None)?;
        Reader::new(&r.data).value(datatype)
    }

    pub fn set_prop(&mut self, code: u16, datatype: u16, value: &PropValue) -> Result<()> {
        let mut w = Writer::default();
        w.value(datatype, value)?;
        self.transaction(op::SET_DEVICE_PROP_VALUE, &[code as u32], Some(&w.buf))?;
        Ok(())
    }

    /// Sets the camera clock (property 0x5011, format YYYYMMDDThhmmss).
    pub fn set_datetime(&mut self, dt: &chrono::NaiveDateTime) -> Result<()> {
        let s = dt.format("%Y%m%dT%H%M%S").to_string();
        self.set_prop(0x5011, ptp::DT_STR, &PropValue::Str(s))
    }

    /// Timeout for each read on the command channel (default 30 s).
    pub fn set_timeout(&mut self, t: Duration) -> Result<()> {
        self.cmd.set_read_timeout(Some(t))?;
        Ok(())
    }

    /// Battery level from property 0x5001: 0, 33, 66, 100; 255 has been seen
    /// on a GA300 and probably means external power / unknown.
    pub fn battery_level(&mut self) -> Result<u8> {
        match self.get_prop(0x5001, ptp::DT_UINT8)? {
            PropValue::Uint(v) => Ok(v as u8),
            other => Err(PtpError::Protocol(format!(
                "unexpected battery value: {other:?}"
            ))),
        }
    }

    pub fn storage_info(&mut self, storage_id: u32) -> Result<StorageInfo> {
        StorageInfo::parse(
            &self
                .transaction(op::GET_STORAGE_INFO, &[storage_id], None)?
                .data,
        )
    }

    /// Capacity and free space of the first storage (the memory card).
    pub fn card_info(&mut self) -> Result<StorageInfo> {
        let ids = self.storage_ids()?;
        let id = *ids
            .first()
            .ok_or_else(|| PtpError::Protocol("no storage".into()))?;
        self.storage_info(id)
    }

    pub fn storage_ids(&mut self) -> Result<Vec<u32>> {
        Reader::new(&self.transaction(op::GET_STORAGE_IDS, &[], None)?.data).array_u32()
    }

    /// All object handles on all storages (parent = 0 means "everything").
    pub fn object_handles(&mut self) -> Result<Vec<u32>> {
        Reader::new(
            &self
                .transaction(op::GET_OBJECT_HANDLES, &[0xFFFF_FFFF, 0, 0], None)?
                .data,
        )
        .array_u32()
    }

    pub fn object_info(&mut self, handle: u32) -> Result<ObjectInfo> {
        ObjectInfo::parse(&self.transaction(op::GET_OBJECT_INFO, &[handle], None)?.data)
    }

    /// Whole file in memory: fine for photos; for 4K videos use FTP instead.
    pub fn get_object(&mut self, handle: u32) -> Result<Vec<u8>> {
        Ok(self.transaction(op::GET_OBJECT, &[handle], None)?.data)
    }

    pub fn get_thumb(&mut self, handle: u32) -> Result<Vec<u8>> {
        Ok(self.transaction(op::GET_THUMB, &[handle], None)?.data)
    }

    /// Standard PTP still capture (the camera declares "Generic Image Capture").
    pub fn capture(&mut self) -> Result<()> {
        self.transaction(op::INITIATE_CAPTURE, &[0, 0], None)?;
        Ok(())
    }

    /// Current camera mode (property 0xD604), see `mode::*`.
    pub fn camera_mode(&mut self) -> Result<u16> {
        match self.get_prop(mode::PROP, ptp::DT_UINT16)? {
            PropValue::Uint(v) => Ok(v as u16),
            other => Err(PtpError::Protocol(format!(
                "unexpected mode value: {other:?}"
            ))),
        }
    }

    pub fn set_camera_mode(&mut self, m: u16) -> Result<()> {
        self.set_prop(mode::PROP, ptp::DT_UINT16, &PropValue::Uint(m as u64))
    }

    /// Starts video recording, as the iCatch SDK does: from photo mode it
    /// first goes to video-idle, then writes VIDEO_ON to 0xD604.
    pub fn start_recording(&mut self) -> Result<()> {
        if self.camera_mode()? == mode::CAMERA {
            self.set_camera_mode(mode::VIDEO_OFF)?;
        }
        self.set_camera_mode(mode::VIDEO_ON)
    }

    pub fn stop_recording(&mut self) -> Result<()> {
        self.set_camera_mode(mode::VIDEO_OFF)
    }
}

/// Camera modes (property 0xD604), from the iCatch SDK's ICatchCamMode.
/// Video recording starts/stops by writing VIDEO_ON / VIDEO_OFF.
pub mod mode {
    pub const PROP: u16 = 0xD604;
    pub const VIDEO_OFF: u16 = 1; // video mode, idle
    pub const SHARED: u16 = 2;
    pub const CAMERA: u16 = 3; // photo mode
    pub const IDLE: u16 = 4;
    pub const TIMELAPSE_STILL: u16 = 7;
    pub const TIMELAPSE_VIDEO: u16 = 8;
    pub const TIMELAPSE_STILL_OFF: u16 = 9;
    pub const TIMELAPSE_VIDEO_OFF: u16 = 10;
    pub const VIDEO_ON: u16 = 17; // recording

    pub fn name(m: u16) -> &'static str {
        match m {
            VIDEO_OFF => "video (idle)",
            SHARED => "shared",
            CAMERA => "photo",
            IDLE => "idle",
            TIMELAPSE_STILL => "timelapse photo (running)",
            TIMELAPSE_VIDEO => "timelapse video (running)",
            TIMELAPSE_STILL_OFF => "timelapse photo (idle)",
            TIMELAPSE_VIDEO_OFF => "timelapse video (idle)",
            VIDEO_ON => "video (RECORDING)",
            _ => "?",
        }
    }
}

impl Camera {
    /// Live view URL (RTSP on port 554), format used by the iCatch SDK.
    pub fn live_view_url(host: &str, w: u32, h: u32, fps: u32, bitrate: u32) -> String {
        format!("rtsp://{host}/H264?W={w}&H={h}&FPS={fps}&BR={bitrate}")
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        let _ = self.close_session();
    }
}

/// Stable GUID derived from the client name, so the camera sees the same
/// initiator every time.
fn guid_for(name: &str) -> [u8; 16] {
    let mut g = [0u8; 16];
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for (i, b) in name.bytes().chain("ga300-rs".bytes()).enumerate() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        g[i % 16] ^= (h >> 24) as u8;
    }
    g
}
