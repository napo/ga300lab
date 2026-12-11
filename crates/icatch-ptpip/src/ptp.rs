// SPDX-License-Identifier: AGPL-3.0-or-later
//! PTP (ISO 15740) datasets: little-endian encoding, strings, DeviceInfo,
//! DevicePropDesc, ObjectInfo.

use std::fmt;

#[derive(Debug)]
pub enum PtpError {
    Io(std::io::Error),
    Short,
    Protocol(String),
    Response(u16),
}

impl fmt::Display for PtpError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            PtpError::Io(e) => write!(f, "I/O: {e}"),
            PtpError::Short => write!(f, "truncated packet"),
            PtpError::Protocol(s) => write!(f, "protocol: {s}"),
            PtpError::Response(c) => write!(f, "PTP response 0x{c:04x} ({})", response_name(*c)),
        }
    }
}
impl std::error::Error for PtpError {}
impl From<std::io::Error> for PtpError {
    fn from(e: std::io::Error) -> Self {
        PtpError::Io(e)
    }
}
pub type Result<T> = std::result::Result<T, PtpError>;

// ---------- reader / writer ----------

pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    pub fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }
    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.remaining() < n {
            return Err(PtpError::Short);
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.bytes(1)?[0])
    }
    pub fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))
    }
    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }
    pub fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.bytes(8)?.try_into().unwrap()))
    }
    /// PTP string: u8 number of UTF-16 code units (null included), then UTF-16LE.
    pub fn string(&mut self) -> Result<String> {
        let n = self.u8()? as usize;
        let mut units = Vec::with_capacity(n);
        for _ in 0..n {
            units.push(self.u16()?);
        }
        while units.last() == Some(&0) {
            units.pop();
        }
        Ok(String::from_utf16_lossy(&units))
    }
    pub fn array_u16(&mut self) -> Result<Vec<u16>> {
        let n = self.u32()? as usize;
        (0..n).map(|_| self.u16()).collect()
    }
    pub fn array_u32(&mut self) -> Result<Vec<u32>> {
        let n = self.u32()? as usize;
        (0..n).map(|_| self.u32()).collect()
    }
    pub fn value(&mut self, dt: u16) -> Result<PropValue> {
        Ok(match dt {
            DT_INT8 => PropValue::Int(self.u8()? as i8 as i64),
            DT_UINT8 => PropValue::Uint(self.u8()? as u64),
            DT_INT16 => PropValue::Int(self.u16()? as i16 as i64),
            DT_UINT16 => PropValue::Uint(self.u16()? as u64),
            DT_INT32 => PropValue::Int(self.u32()? as i32 as i64),
            DT_UINT32 => PropValue::Uint(self.u32()? as u64),
            DT_INT64 => PropValue::Int(self.u64()? as i64),
            DT_UINT64 => PropValue::Uint(self.u64()?),
            DT_STR => PropValue::Str(self.string()?),
            other => {
                return Err(PtpError::Protocol(format!(
                    "datatype 0x{other:04x} not supported"
                )));
            }
        })
    }
}

#[derive(Default)]
pub struct Writer {
    pub buf: Vec<u8>,
}

impl Writer {
    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.buf.push(v);
        self
    }
    pub fn u16(&mut self, v: u16) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.buf.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn string(&mut self, s: &str) -> &mut Self {
        if s.is_empty() {
            return self.u8(0);
        }
        let units: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
        self.u8(units.len() as u8);
        for u in units {
            self.u16(u);
        }
        self
    }
    pub fn value(&mut self, dt: u16, v: &PropValue) -> Result<&mut Self> {
        match (dt, v) {
            (DT_INT8 | DT_UINT8, PropValue::Int(i)) => self.u8(*i as u8),
            (DT_INT8 | DT_UINT8, PropValue::Uint(u)) => self.u8(*u as u8),
            (DT_INT16 | DT_UINT16, PropValue::Int(i)) => self.u16(*i as u16),
            (DT_INT16 | DT_UINT16, PropValue::Uint(u)) => self.u16(*u as u16),
            (DT_INT32 | DT_UINT32, PropValue::Int(i)) => self.u32(*i as u32),
            (DT_INT32 | DT_UINT32, PropValue::Uint(u)) => self.u32(*u as u32),
            (DT_INT64 | DT_UINT64, PropValue::Int(i)) => self.u64(*i as u64),
            (DT_INT64 | DT_UINT64, PropValue::Uint(u)) => self.u64(*u),
            (DT_STR, PropValue::Str(s)) => self.string(s),
            _ => {
                return Err(PtpError::Protocol(format!(
                    "value {v:?} incompatible with datatype 0x{dt:04x}"
                )));
            }
        };
        Ok(self)
    }
}

// ---------- data types & values ----------

pub const DT_INT8: u16 = 0x0001;
pub const DT_UINT8: u16 = 0x0002;
pub const DT_INT16: u16 = 0x0003;
pub const DT_UINT16: u16 = 0x0004;
pub const DT_INT32: u16 = 0x0005;
pub const DT_UINT32: u16 = 0x0006;
pub const DT_INT64: u16 = 0x0007;
pub const DT_UINT64: u16 = 0x0008;
pub const DT_STR: u16 = 0xFFFF;

pub fn datatype_name(dt: u16) -> &'static str {
    match dt {
        DT_INT8 => "i8",
        DT_UINT8 => "u8",
        DT_INT16 => "i16",
        DT_UINT16 => "u16",
        DT_INT32 => "i32",
        DT_UINT32 => "u32",
        DT_INT64 => "i64",
        DT_UINT64 => "u64",
        DT_STR => "str",
        _ => "?",
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PropValue {
    Int(i64),
    Uint(u64),
    Str(String),
}

impl PropValue {
    /// Parse user text according to the property's datatype.
    pub fn parse(dt: u16, s: &str) -> Result<Self> {
        let bad = || {
            PtpError::Protocol(format!(
                "'{s}' is not a valid value for {}",
                datatype_name(dt)
            ))
        };
        Ok(match dt {
            DT_STR => PropValue::Str(s.to_string()),
            DT_INT8 | DT_INT16 | DT_INT32 | DT_INT64 => {
                PropValue::Int(parse_int(s).ok_or_else(bad)?)
            }
            _ => PropValue::Uint(parse_int(s).ok_or_else(bad)? as u64),
        })
    }
}

impl fmt::Display for PropValue {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            PropValue::Int(i) => write!(f, "{i}"),
            PropValue::Uint(u) => write!(f, "{u}"),
            PropValue::Str(s) => write!(f, "'{s}'"),
        }
    }
}

pub fn parse_int(s: &str) -> Option<i64> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i64::from_str_radix(h, 16).ok()
    } else {
        s.parse().ok()
    }
}

// ---------- datasets ----------

#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub standard_version: u16,
    pub vendor_ext_id: u32,
    pub vendor_ext_version: u16,
    pub vendor_ext_desc: String,
    pub functional_mode: u16,
    pub operations: Vec<u16>,
    pub events: Vec<u16>,
    pub properties: Vec<u16>,
    pub capture_formats: Vec<u16>,
    pub image_formats: Vec<u16>,
    pub manufacturer: String,
    pub model: String,
    pub device_version: String,
    pub serial: String,
}

impl DeviceInfo {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        Ok(Self {
            standard_version: r.u16()?,
            vendor_ext_id: r.u32()?,
            vendor_ext_version: r.u16()?,
            vendor_ext_desc: r.string()?,
            functional_mode: r.u16()?,
            operations: r.array_u16()?,
            events: r.array_u16()?,
            properties: r.array_u16()?,
            capture_formats: r.array_u16()?,
            image_formats: r.array_u16()?,
            manufacturer: r.string()?,
            model: r.string()?,
            device_version: r.string()?,
            serial: r.string()?,
        })
    }
}

#[derive(Debug, Clone)]
pub enum PropForm {
    None,
    Range {
        min: PropValue,
        max: PropValue,
        step: PropValue,
    },
    Enum(Vec<PropValue>),
}

#[derive(Debug, Clone)]
pub struct PropDesc {
    pub code: u16,
    pub datatype: u16,
    pub writable: bool,
    pub default: PropValue,
    pub current: PropValue,
    pub form: PropForm,
}

impl PropDesc {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        let code = r.u16()?;
        let datatype = r.u16()?;
        let writable = r.u8()? == 1;
        let default = r.value(datatype)?;
        let current = r.value(datatype)?;
        let form = match r.u8()? {
            1 => PropForm::Range {
                min: r.value(datatype)?,
                max: r.value(datatype)?,
                step: r.value(datatype)?,
            },
            2 => {
                let n = r.u16()?;
                PropForm::Enum((0..n).map(|_| r.value(datatype)).collect::<Result<_>>()?)
            }
            _ => PropForm::None,
        };
        Ok(Self {
            code,
            datatype,
            writable,
            default,
            current,
            form,
        })
    }
}

impl fmt::Display for PropDesc {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "0x{:04x} {:<28} {} {:<3} = {}",
            self.code,
            prop_name(self.code),
            if self.writable { "rw" } else { "ro" },
            datatype_name(self.datatype),
            self.current
        )?;
        match &self.form {
            PropForm::None => Ok(()),
            PropForm::Range { min, max, step } => write!(f, "  range [{min}..{max} step {step}]"),
            PropForm::Enum(v) => {
                let items: Vec<String> = v.iter().map(|x| x.to_string()).collect();
                write!(f, "  enum [{}]", items.join(", "))
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct StorageInfo {
    pub max_capacity: u64,
    pub free_bytes: u64,
    pub free_images: u32,
    pub description: String,
    pub label: String,
}

impl StorageInfo {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        let _storage_type = r.u16()?;
        let _fs_type = r.u16()?;
        let _access = r.u16()?;
        let max_capacity = r.u64()?;
        let free_bytes = r.u64()?;
        let free_images = r.u32()?;
        let description = r.string().unwrap_or_default();
        let label = r.string().unwrap_or_default();
        Ok(Self {
            max_capacity,
            free_bytes,
            free_images,
            description,
            label,
        })
    }
}

#[derive(Debug, Clone)]
pub struct ObjectInfo {
    pub storage_id: u32,
    pub format: u16,
    pub size: u32,
    pub parent: u32,
    pub association_type: u16,
    pub filename: String,
    pub capture_date: String,
}

impl ObjectInfo {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        let storage_id = r.u32()?;
        let format = r.u16()?;
        let _protection = r.u16()?;
        let size = r.u32()?;
        let _thumb_format = r.u16()?;
        let _thumb_size = r.u32()?;
        let _thumb_w = r.u32()?;
        let _thumb_h = r.u32()?;
        let _img_w = r.u32()?;
        let _img_h = r.u32()?;
        let _depth = r.u32()?;
        let parent = r.u32()?;
        let association_type = r.u16()?;
        let _assoc_desc = r.u32()?;
        let _seq = r.u32()?;
        let filename = r.string()?;
        let capture_date = r.string()?;
        Ok(Self {
            storage_id,
            format,
            size,
            parent,
            association_type,
            filename,
            capture_date,
        })
    }
    pub fn is_folder(&self) -> bool {
        self.format == 0x3001
    }
}

// ---------- names ----------

pub mod op {
    pub const GET_DEVICE_INFO: u16 = 0x1001;
    pub const OPEN_SESSION: u16 = 0x1002;
    pub const CLOSE_SESSION: u16 = 0x1003;
    pub const GET_STORAGE_IDS: u16 = 0x1004;
    pub const GET_STORAGE_INFO: u16 = 0x1005;
    pub const GET_OBJECT_HANDLES: u16 = 0x1007;
    pub const GET_OBJECT_INFO: u16 = 0x1008;
    pub const GET_OBJECT: u16 = 0x1009;
    pub const GET_THUMB: u16 = 0x100A;
    pub const DELETE_OBJECT: u16 = 0x100B;
    pub const INITIATE_CAPTURE: u16 = 0x100E;
    pub const GET_DEVICE_PROP_DESC: u16 = 0x1014;
    pub const GET_DEVICE_PROP_VALUE: u16 = 0x1015;
    pub const SET_DEVICE_PROP_VALUE: u16 = 0x1016;
    pub const TERMINATE_OPEN_CAPTURE: u16 = 0x1018;
    pub const INITIATE_OPEN_CAPTURE: u16 = 0x101C;
}

pub fn op_name(c: u16) -> &'static str {
    match c {
        0x1001 => "GetDeviceInfo",
        0x1002 => "OpenSession",
        0x1003 => "CloseSession",
        0x1004 => "GetStorageIDs",
        0x1005 => "GetStorageInfo",
        0x1006 => "GetNumObjects",
        0x1007 => "GetObjectHandles",
        0x1008 => "GetObjectInfo",
        0x1009 => "GetObject",
        0x100A => "GetThumb",
        0x100B => "DeleteObject",
        0x100C => "SendObjectInfo",
        0x100D => "SendObject",
        0x100E => "InitiateCapture",
        0x100F => "FormatStore",
        0x1010 => "ResetDevice",
        0x1011 => "SelfTest",
        0x1012 => "SetObjectProtection",
        0x1013 => "PowerDown",
        0x1014 => "GetDevicePropDesc",
        0x1015 => "GetDevicePropValue",
        0x1016 => "SetDevicePropValue",
        0x1017 => "ResetDevicePropValue",
        0x1018 => "TerminateOpenCapture",
        0x1019 => "MoveObject",
        0x101A => "CopyObject",
        0x101B => "GetPartialObject",
        0x101C => "InitiateOpenCapture",
        c if c & 0xF000 == 0x9000 => "(vendor)",
        _ => "?",
    }
}

pub fn event_name(c: u16) -> &'static str {
    match c {
        0x4001 => "CancelTransaction",
        0x4002 => "ObjectAdded",
        0x4003 => "ObjectRemoved",
        0x4004 => "StoreAdded",
        0x4005 => "StoreRemoved",
        0x4006 => "DevicePropChanged",
        0x4007 => "ObjectInfoChanged",
        0x4008 => "DeviceInfoChanged",
        0x4009 => "RequestObjectTransfer",
        0x400A => "StoreFull",
        0x400B => "DeviceReset",
        0x400C => "StorageInfoChanged",
        0x400D => "CaptureComplete",
        0x400E => "UnreportedStatus",
        c if c & 0xF000 == 0xC000 => "(vendor)",
        _ => "?",
    }
}

pub fn response_name(c: u16) -> &'static str {
    match c {
        0x2001 => "OK",
        0x2002 => "GeneralError",
        0x2003 => "SessionNotOpen",
        0x2005 => "OperationNotSupported",
        0x2006 => "ParameterNotSupported",
        0x2009 => "InvalidObjectHandle",
        0x200A => "DevicePropNotSupported",
        0x2019 => "DeviceBusy",
        0x201C => "InvalidDevicePropFormat",
        0x201D => "InvalidDevicePropValue",
        0x201E => "SessionAlreadyOpen",
        _ => "?",
    }
}

/// Standard names plus iCatch vendor codes (from the iCatch SDK's PropertyId).
pub fn prop_name(c: u16) -> &'static str {
    match c {
        0x5001 => "BatteryLevel",
        0x5003 => "ImageSize",
        0x5004 => "CompressionSetting",
        0x5005 => "WhiteBalance",
        0x5007 => "FNumber",
        0x500B => "ExposureMeteringMode",
        0x500D => "ExposureTime",
        0x500E => "ExposureProgramMode",
        0x500F => "ExposureIndex(ISO)",
        0x5010 => "ExposureBiasCompensation",
        0x5011 => "DateTime",
        0x5012 => "CaptureDelay(self-timer)",
        0x5013 => "StillCaptureMode",
        0x5015 => "Sharpness",
        0x5018 => "BurstNumber",
        0x501A => "TimelapseNumber",
        0x501B => "TimelapseInterval",
        0x501E => "Artist(=model)",
        0x501F => "Copyright(=firmware)",
        0xD604 => "CameraMode(1=video,17=REC,3=photo)",
        0xD605 => "VideoSize",
        0xD606 => "LightFrequency",
        0xD607 => "DateStamp",
        0xD614 => "UpsideDown",
        0xD615 => "SlowMotion",
        0xD720 => "ScreenSaver",
        0xD721 => "AutoPowerOff",
        0xD722 => "PowerOnAutoRecord",
        0xD723 => "ExposureCompensation(vendor)",
        0xD724 => "ImageStabilization",
        0xD725 => "VideoFileLength",
        0xD726 => "FastMotionMovie",
        0xD727 => "WindNoiseReduction",
        0xD72A => "CaptureInVideoRecord",
        0xD733 => "CameraSwitch",
        0xD7FC => "VideoSizeFlow",
        0xD7FD => "VideoRecordingTime",
        0xD7FF => "SupportPreview",
        0xD801 | 0xD83E => "FirmwareFile(DO NOT WRITE)",
        _ => "",
    }
}
