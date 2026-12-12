// SPDX-License-Identifier: AGPL-3.0-or-later
//! PTP/IP client for action cameras built on iCatch Technology chipsets,
//! such as the Wolfang GA300.
//!
//! These cameras speak standard PTP/IP on TCP 15740, plus FTP (21) for files
//! and RTSP (554) for live view. Video recording is started and stopped by
//! writing the camera mode property 0xD604 (see [`client::mode`]).

pub mod client;
pub mod discover;
pub mod ftp;
pub mod h264;
pub mod ptp;
pub mod ptpip;
pub mod rtsp;

pub use client::{Camera, DEFAULT_HOST};
