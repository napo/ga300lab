# Wolfang GA300 protocol notes

The GA300 is built on an iCatch Technology chipset (firmware `V3.1.2.1-A`). The
vendor app (iSmart DV2) is a thin UI over the iCatch SDK. These notes come from
querying the camera with standard PTP tools and from analysing the vendor app,
for interoperability.

## Network

The camera is an access point; its address is `192.168.1.1`.

| Port | Service | Use |
|---|---|---|
| 15740/tcp | PTP/IP (CIPA DC-X005) | control, settings, events, file list |
| 21/tcp | FTP | file transfer; login is `anonymous` / `anonymous` (`wificam` is refused with 500; checked on the camera). The SDK uses `LIST -aL`, `SIZE`, `MDTM`, `REST`, `RETR` (passive mode) |
| 554/tcp | RTSP | live view |

PTP/IP uses two TCP connections: commands/data and events. Standard handshake:
InitCommandRequest → InitCommandAck, then InitEventRequest → InitEventAck.

## Recording

There is no dedicated "start recording" operation. Recording is controlled by
the **camera mode** property `0xD604` (u16):

| Value | Mode |
|---|---|
| 1 | video, idle |
| 2 | shared |
| 3 | photo |
| 4 | idle |
| 7 / 8 | timelapse photo / video, running |
| 9 / 10 | timelapse photo / video, idle |
| **17** | **video, recording** |

- Start: if the mode is 3 (photo), set 1 first; then set 17.
- Stop: set 1.
- Recording status: read `0xD604` (17 = recording).

Photo capture is the standard `InitiateCapture` (0x100E) in photo mode.

## Media timestamps

GA300Lab matches media to a GPS track by time:

- photos: EXIF `DateTimeOriginal`;
- videos: `creation_time` and `duration` of the MP4 `mvhd` box.

Both are taken as the camera's local clock. To be confirmed on real GA300
files: that `mvhd` holds the recording start in local time (some cameras write
UTC or the end time). `ga300 geotag --dry-run` prints the computed times.

## Live view

Tested on a real GA300. RTSP URL, as built by the iCatch SDK:

```
rtsp://192.168.1.1/H264?W=<width>&H=<height>&FPS=<fps>&BR=<bitrate>
```

- `OPTIONS`, `DESCRIBE`, `SETUP` and `PLAY` work with no extra setup step, with
  an open PTP/IP session. The camera did not crash.
- The `MJPG?W=…` path of the SDK is **not** available: the camera answers with
  the H.264 description anyway.
- The stream is H.264 High, level 4.0 (`profile-level-id=640028`), RTP payload
  type 96, packetization-mode 1. SPS and PPS come in the SDP
  (`sprop-parameter-sets`) and **not** in the stream, which only carries
  non-IDR (type 1) and IDR (type 5) slices, a keyframe about every half second.
- `W` and `H` are honoured (640x360 gives 640x360). About 28 fps at
  `FPS=15&BR=2000000`, about 850 kbit/s. 1280x720 is untested.
- RTP is requested over the control connection (`RTP/AVP/TCP;interleaved=0-1`),
  which avoids UDP ports on the phone.
- In the app the backend (`app/src-tauri/src/live.rs`) sends access units to
  the UI, which decodes them with WebCodecs (`app/src/live.ts`).
  `ga300 live-probe --play N` saves the raw stream as `live.h264`.
- Not yet known: behaviour of the stream while the camera is recording.

## What the vendor app does (iSmart DV2 1.2.4)

Read from the app's Java layer (names and constants only; the native engine
is not readable with the tools used). It is the generic app of iCatch Wi-Fi
cameras, so it may differ from the one Wolfang ships for the GA300.

- **Preview.** Before streaming it calls `changePreviewMode(mode)` with
  1 = still, 2 = video, 3 = timelapse still, 4 = timelapse video. It asks the
  camera for its stream settings (`getCurrentStreamingInfo`,
  `getSupportedStreamingInfos`, `setStreamingInfo`) instead of hard-coding
  them, and builds the RTSP URL from the answer. Its fallback is H.264,
  1280x720, 30 fps, 5 Mbit/s. GA300Lab streams without these two steps and it
  works (see Live view), but they may matter in other camera modes.
- **Files.** The SDK has no FTP strings. It lists with
  `setFileListAttribute(...)` then `listFiles(type, ...)`, and downloads with
  `openFileTransChannel` / `downloadFile` / `closeFileTransChannel`. This
  suggests listing and download do not go through the FTP server, or not only.
  Not confirmed: the way to confirm is a capture of the app's traffic.

## Properties

Codes and value tables come from the iCatch SDK inside the vendor app
(`PropertyId` and its value maps), matched against `gphoto2 --summary` on a
GA300. All of them are writable unless marked ro.

| Code | Type | Meaning | Values |
|---|---|---|---|
| 0x5001 | u8 ro | battery level | 0, 33, 66, 100 (255 seen: probably external power) |
| 0x5003 | str | photo size | `5664x4248` … `1600x1200` |
| 0x5005 | u16 | white balance | 1 auto, 2 daylight, 3 cloudy, 4 fluorescent, 5 incandescent |
| 0x500F | u16 | ISO | 0 auto, 100 … 3200 |
| 0x5011 | str | date/time | `YYYYMMDDThhmmss` |
| 0x5012 | u32 | self-timer | 0 off, 2000, 5000, 10000 ms |
| 0x5018 | u16 | burst | 1 off, 2 = 3 shots, 3 = 5, 5 = 7, 4 = 10, 6 = 15, 7 = 30, 0 high speed |
| 0x501A | u16 | timelapse duration | minutes; 65535 unlimited |
| 0x501B | u32 | timelapse interval | seconds; 0 off |
| 0x501E | str ro | model | `GA300` |
| 0x501F | str ro | firmware | `V3.1.2.1-A` |
| 0xD604 | u16 | camera mode | see Recording |
| 0xD605 | str | video size and fps | `3840x2160 60` … `1280x720 60` |
| 0xD606 | u8 | light frequency | 0 50 Hz, 1 60 Hz, 2 auto |
| 0xD607 | u8 | date stamp | 1 off, 2 date, 3 date and time |
| 0xD615 | u8 | slow motion | 0 off, 1 on |
| 0xD720 | u32 | screen saver | seconds; 0 off |
| 0xD723 | u32 | exposure compensation | bit 31 = negative, bit 30 = tenths, low 24 bits = value (`0x80000002` = −2 EV) |
| 0xD724 | u32 | image stabilisation | 0 off, 1 on |
| 0xD725 | u32 | video file length (loop recording) | seconds; 0 unlimited |
| 0xD726 | u32 | fast-motion movie | 0 off, else speed factor (2×, 4×, …) |
| 0xD727 | u32 | wind noise reduction | 0 off, 1 on |
| 0xD7FD | u32 | video recording time | meaning to be confirmed |
| 0xD801 / 0xD83E | str | firmware update file `G:\SPHOST.BRN` | **do not write** |

The standard 0x5010 (exposure bias, thousandths of a stop) is also exposed, but
the vendor app uses 0xD723. Other SDK codes not reported by the GA300 (auto
power-off 0xD721, power-on auto record 0xD722, upside-down 0xD614) are not
supported by this camera.

## Bluetooth and the remote

The camera has no Bluetooth control. The Bluetooth code in the vendor app only
sends Wi-Fi credentials to other iCatch cameras. The bundled remote talks to the
camera directly on its own radio, so a phone cannot replace it without Wi-Fi.
