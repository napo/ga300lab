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
| 21/tcp | FTP | file transfer (commonly `anonymous` / `anonymous@icatchtek.com` on iCatch cameras; to be confirmed) |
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

## Live view

RTSP URL as built by the SDK:

```
rtsp://192.168.1.1/H264?W=<width>&H=<height>&FPS=<fps>&BR=<bitrate>
```

(`MJPG?W=…` also exists.) Working values and any required setup step are still
to be confirmed. On some iCatch cameras, opening the stream without the app's
setup crashed the camera.

## Properties

From `gphoto2 --summary` on a GA300. Names marked `?` are guesses to verify.

| Code | Type | Meaning | Values |
|---|---|---|---|
| 0x5001 | u8 ro | battery level | 0, 33, 66, 100 |
| 0x5003 | str | photo size | 5664x4248 … 1600x1200 |
| 0x5005 | u16 | white balance | 1–5 (1 is probably auto) |
| 0x500F | u16 | ISO | 0 (auto), 100 … 3200 |
| 0x5010 | i16 | exposure compensation | −2000 … 2000 (thousandths of a stop) |
| 0x5011 | str | date/time | `YYYYMMDDThhmmss` |
| 0x5012 | u32 | self-timer | 0, 2000, 5000, 10000 ms |
| 0x5013 | u16 | still capture mode | 1 single, 2 burst |
| 0x5018 | u16 | burst count | 1, 2, 5, 6, 7 |
| 0x501A / 0x501B | u16 / u32 | timelapse count / interval | |
| 0x501E | str ro | model | `GA300` |
| 0x501F | str ro | firmware | `V3.1.2.1-A` |
| 0xD604 | u16 | camera mode | see Recording |
| 0xD605 | str | video size and fps | `3840x2160 60` … `1280x720 60` |
| 0xD606 | u8 | light frequency? | 0, 1, 2 |
| 0xD607 | u8 | date stamp? | 1, 2, 3 |
| 0xD720 | u32 | auto power-off? | 0, 60, 180, 300 s |
| 0xD725 | u32 | screen saver? | 0, 60, 180, 300 s |
| 0xD801 / 0xD83E | str | firmware update file `G:\SPHOST.BRN` | **do not write** |

Unknown codes are best mapped by changing a setting on the camera and running
`ga300 props` again.

## Bluetooth and the remote

The camera has no Bluetooth control. The Bluetooth code in the vendor app only
sends Wi-Fi credentials to other iCatch cameras. The bundled remote talks to the
camera directly on its own radio, so a phone cannot replace it without Wi-Fi.
