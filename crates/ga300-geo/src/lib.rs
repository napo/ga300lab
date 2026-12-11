// SPDX-License-Identifier: AGPL-3.0-or-later
//! Georeferencing for camera media, by time.
//!
//! - [`track`]: a GPS track from GPX, with the position at any instant;
//! - [`media`]: capture time of photos (EXIF) and videos (MP4 `mvhd`), and
//!   writing GPS into photos;
//! - [`geotag`]: camera clock → UTC, matching files to the track, and the
//!   position of any video frame ([`geotag::position_in_video`]), the basis
//!   for georeferencing detected objects.

pub mod geotag;
pub mod media;
pub mod track;

pub use geotag::{CameraClock, CameraZone, position_in_video};
pub use track::{Fix, Track};
