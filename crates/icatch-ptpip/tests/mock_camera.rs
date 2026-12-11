//! A fake PTP/IP responder that mimics the GA300 enough to exercise the
//! handshake, data-in and data-out phases and the event channel.

use icatch_ptpip::Camera;
use icatch_ptpip::ptp::{self, PropValue, Reader, Writer};
use icatch_ptpip::ptpip::*;
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

fn video_size_desc(current: &str) -> Vec<u8> {
    let mut w = Writer::default();
    w.u16(0xD605)
        .u16(ptp::DT_STR)
        .u8(1)
        .string("1920x1080 60")
        .string(current)
        .u8(2);
    let opts = [
        "3840x2160 60",
        "3840x2160 30",
        "1920x1080 60",
        "1920x1080 30",
    ];
    w.u16(opts.len() as u16);
    for o in opts {
        w.string(o);
    }
    w.buf
}

fn device_info() -> Vec<u8> {
    let mut w = Writer::default();
    w.u16(100).u32(0).u16(0).string("").u16(0);
    for arr in [
        &[0x1001u16, 0x1002, 0x100E, 0x1014, 0x1015, 0x1016][..],
        &[0x4002, 0x400D],
        &[0x5011, 0xD605],
        &[0x3801],
        &[0x3801, 0x300D],
    ] {
        w.u32(arr.len() as u32);
        for c in arr {
            w.u16(*c);
        }
    }
    w.string("").string("").string("").string("");
    w.buf
}

fn send_data(s: &mut TcpStream, tid: u32, data: &[u8]) {
    let mut w = Writer::default();
    w.u32(tid).u64(data.len() as u64);
    write_packet(s, START_DATA, &w.buf).unwrap();
    let mut w = Writer::default();
    w.u32(tid);
    w.buf.extend_from_slice(data);
    write_packet(s, END_DATA, &w.buf).unwrap();
}

fn respond(s: &mut TcpStream, code: u16, tid: u32) {
    let mut w = Writer::default();
    w.u16(code).u32(tid);
    write_packet(s, OPERATION_RESPONSE, &w.buf).unwrap();
}

/// Returns the port, the video size and the log of camera-mode writes
/// (the camera starts in photo mode, 3).
type Shared<T> = Arc<Mutex<T>>;

fn spawn_camera() -> (u16, Shared<String>, Shared<Vec<u16>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let video = Arc::new(Mutex::new("1920x1080 60".to_string()));
    let v = video.clone();
    let modes = Arc::new(Mutex::new(vec![3u16]));
    let m = modes.clone();
    thread::spawn(move || {
        let (mut cmd, _) = listener.accept().unwrap();
        let (k, p) = read_packet(&mut cmd).unwrap();
        assert_eq!(k, INIT_COMMAND_REQUEST);
        assert_eq!(&p[p.len() - 4..], &PROTOCOL_VERSION.to_le_bytes());
        let mut w = Writer::default();
        w.u32(7);
        w.buf.extend_from_slice(&[0xAA; 16]);
        w.u16(0).u32(PROTOCOL_VERSION);
        write_packet(&mut cmd, INIT_COMMAND_ACK, &w.buf).unwrap();

        let (mut ev, _) = listener.accept().unwrap();
        let (k, p) = read_packet(&mut ev).unwrap();
        assert_eq!(k, INIT_EVENT_REQUEST);
        assert_eq!(Reader::new(&p).u32().unwrap(), 7);
        write_packet(&mut ev, INIT_EVENT_ACK, &[]).unwrap();

        let mut expected_tid = 0u32;
        loop {
            let Ok((k, p)) = read_packet(&mut cmd) else {
                return;
            };
            assert_eq!(k, OPERATION_REQUEST);
            let mut r = Reader::new(&p);
            let phase = r.u32().unwrap();
            let op = r.u16().unwrap();
            let tid = r.u32().unwrap();
            let param = r.u32().unwrap_or(0);
            if op == 0x1002 {
                assert_eq!(tid, 0);
                expected_tid = 1;
            } else if op != 0x1001 {
                assert_eq!(tid, expected_tid);
                expected_tid += 1;
            }
            match op {
                0x1001 => {
                    send_data(&mut cmd, tid, &device_info());
                    respond(&mut cmd, 0x2001, tid);
                }
                0x1002 | 0x1003 => respond(&mut cmd, 0x2001, tid),
                0x1014 => {
                    send_data(&mut cmd, tid, &video_size_desc(&v.lock().unwrap()));
                    respond(&mut cmd, 0x2001, tid);
                }
                0x1015 => {
                    let mut w = Writer::default();
                    if param == 0xD604 {
                        w.u16(*m.lock().unwrap().last().unwrap());
                    } else {
                        w.string(&v.lock().unwrap());
                    }
                    send_data(&mut cmd, tid, &w.buf);
                    respond(&mut cmd, 0x2001, tid);
                }
                0x1016 => {
                    assert_eq!(phase, DATA_PHASE_OUT);
                    let (k, _) = read_packet(&mut cmd).unwrap();
                    assert_eq!(k, START_DATA);
                    let (k, d) = read_packet(&mut cmd).unwrap();
                    assert_eq!(k, END_DATA);
                    if param == 0xD604 {
                        m.lock().unwrap().push(Reader::new(&d[4..]).u16().unwrap());
                    } else {
                        *v.lock().unwrap() = Reader::new(&d[4..]).string().unwrap();
                    }
                    respond(&mut cmd, 0x2001, tid);
                }
                0x100E => {
                    respond(&mut cmd, 0x2001, tid);
                    let mut w = Writer::default();
                    w.u16(0x4002).u32(tid).u32(0x42);
                    write_packet(&mut ev, EVENT, &w.buf).unwrap();
                }
                _ => respond(&mut cmd, 0x2005, tid),
            }
        }
    });
    (port, video, modes)
}

#[test]
fn handshake_props_capture_events() {
    let (port, video, modes) = spawn_camera();
    let (mut cam, mut ev) = Camera::connect_port("127.0.0.1", port, "test").unwrap();
    assert_eq!(cam.connection_number, 7);

    let info = cam.device_info().unwrap();
    assert!(info.operations.contains(&0x100E));
    cam.open_session().unwrap();

    let d = cam.prop_desc(0xD605).unwrap();
    assert_eq!(d.current, PropValue::Str("1920x1080 60".into()));
    assert!(matches!(&d.form, ptp::PropForm::Enum(v) if v.len() == 4));

    cam.set_prop(0xD605, ptp::DT_STR, &PropValue::Str("3840x2160 30".into()))
        .unwrap();
    assert_eq!(*video.lock().unwrap(), "3840x2160 30");
    assert_eq!(
        cam.get_prop(0xD605, ptp::DT_STR).unwrap(),
        PropValue::Str("3840x2160 30".into())
    );

    cam.capture().unwrap();
    let e = read_event(&mut ev).unwrap();
    assert_eq!(e.code, 0x4002);
    assert_eq!(e.params, vec![0x42]);

    // From photo mode the SDK goes to video-idle first, then starts recording.
    cam.start_recording().unwrap();
    assert_eq!(
        cam.camera_mode().unwrap(),
        icatch_ptpip::client::mode::VIDEO_ON
    );
    cam.stop_recording().unwrap();
    assert_eq!(*modes.lock().unwrap(), vec![3, 1, 17, 1]);

    let err = cam.transaction(0x9999, &[], None).err().unwrap();
    assert!(matches!(err, ptp::PtpError::Response(0x2005)));
}

#[test]
fn ptp_string_roundtrip() {
    let mut w = Writer::default();
    w.string("20261210T180525.0").string("");
    let mut r = Reader::new(&w.buf);
    assert_eq!(r.string().unwrap(), "20261210T180525.0");
    assert_eq!(r.string().unwrap(), "");
}
