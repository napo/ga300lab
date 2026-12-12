//! A fake FTP server with the camera's credentials, a two-level tree and
//! support for REST, to test listing and resumable downloads.

use icatch_ptpip::ftp::Ftp;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

fn content() -> Vec<u8> {
    (0..300_000u32).map(|i| (i % 251) as u8).collect()
}

/// `strict`: like a server that rejects `LIST -aL` ("500 Syntax error").
fn serve(mut ctrl: TcpStream, strict: bool) {
    let mut rd = BufReader::new(ctrl.try_clone().unwrap());
    let say = |c: &mut TcpStream, s: &str| c.write_all(format!("{s}\r\n").as_bytes()).unwrap();
    say(&mut ctrl, "220 iCatch FTP");
    let mut data_listener: Option<TcpListener> = None;
    let mut rest = 0usize;
    let mut cwd = String::from("/");
    let mut deleted: Vec<String> = Vec::new();
    let mut logged = false;
    loop {
        let mut line = String::new();
        if rd.read_line(&mut line).unwrap() == 0 {
            return;
        }
        let line = line.trim_end();
        let (cmd, arg) = line.split_once(' ').unwrap_or((line, ""));
        match cmd {
            "USER" => say(
                &mut ctrl,
                if arg == "anonymous" {
                    "331 password"
                } else {
                    "530 no"
                },
            ),
            "PASS" => {
                logged = arg == "anonymous";
                say(
                    &mut ctrl,
                    if logged {
                        "230-Welcome\r\n230 Logged in"
                    } else {
                        "530 no"
                    },
                )
            }
            _ if !logged => say(&mut ctrl, "530 login first"),
            "TYPE" => say(&mut ctrl, "200 ok"),
            "PASV" => {
                let l = TcpListener::bind("127.0.0.1:0").unwrap();
                let p = l.local_addr().unwrap().port();
                data_listener = Some(l);
                // Deliberately wrong host: the client must use the control host.
                say(
                    &mut ctrl,
                    &format!(
                        "227 Entering Passive Mode (10,0,0,9,{},{})",
                        p / 256,
                        p % 256
                    ),
                );
            }
            "LIST" => {
                // The real camera answers 501 to LIST with options or a path.
                if strict && !arg.is_empty() {
                    say(&mut ctrl, "501 Syntax error in parameters or arguments.");
                    continue;
                }
                let (mut d, _) = data_listener.take().unwrap().accept().unwrap();
                say(&mut ctrl, "150 here");
                let path = if arg.is_empty() {
                    cwd.as_str()
                } else {
                    arg.trim_start_matches("-aL ")
                };
                let body = match path {
                    "/" => {
                        "drwxr-xr-x 1 0 0 0 Dec 10 18:05 .\r\ndrwxr-xr-x 1 0 0 0 Dec 10 18:05 DCIM\r\n"
                    }
                    "/DCIM" => "drwxr-xr-x 1 0 0 0 Dec 10 18:05 100MEDIA\r\n",
                    "/DCIM/100MEDIA" => {
                        "-rw-r--r-- 1 0 0 300000 Dec 10 18:05 FILE0001.MP4\r\n-rw-r--r-- 1 0 0 12 Dec 10 18:06 FILE0002.JPG\r\n"
                    }
                    _ => "",
                };
                d.write_all(body.as_bytes()).unwrap();
                drop(d);
                say(&mut ctrl, "226 done");
            }
            "CWD" => {
                cwd = arg.to_string();
                say(&mut ctrl, "250 Requested file action okay, completed.");
            }
            "DELE" => {
                if arg.ends_with("FILE0002.JPG") {
                    deleted.push(arg.to_string());
                    say(&mut ctrl, "250 Requested file action okay, completed.");
                } else {
                    say(&mut ctrl, "550 No such file.");
                }
            }
            "SIZE" => say(&mut ctrl, "213 300000"),
            "REST" => {
                rest = arg.parse().unwrap();
                say(&mut ctrl, &format!("350 restarting at {rest}"));
            }
            "RETR" => {
                let (mut d, _) = data_listener.take().unwrap().accept().unwrap();
                say(&mut ctrl, "150 sending");
                d.write_all(&content()[rest..]).unwrap();
                drop(d);
                rest = 0;
                say(&mut ctrl, "226 done");
            }
            "QUIT" => {
                say(&mut ctrl, "221 bye");
                return;
            }
            _ => say(&mut ctrl, "502 not implemented"),
        }
    }
}

fn spawn_server() -> u16 {
    spawn(false)
}

fn spawn(strict: bool) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    thread::spawn(move || {
        for s in l.incoming() {
            let s = s.unwrap();
            thread::spawn(move || serve(s, strict));
        }
    });
    port
}

#[test]
fn walk_and_resume_download() {
    let port = spawn_server();
    let mut ftp = Ftp::connect_with("127.0.0.1", port, "anonymous", "anonymous").unwrap();

    let files = ftp.walk("/").unwrap();
    let names: Vec<&str> = files.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(
        names,
        ["/DCIM/100MEDIA/FILE0001.MP4", "/DCIM/100MEDIA/FILE0002.JPG"]
    );

    let dir = std::env::temp_dir().join(format!("ga300-ftp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let dest = dir.join("FILE0001.MP4");
    // A partial file from an interrupted download.
    std::fs::write(&dest, &content()[..123_456]).unwrap();

    let mut last = (0, 0);
    let n = ftp
        .download("/DCIM/100MEDIA/FILE0001.MP4", &dest, |d, t| last = (d, t))
        .unwrap();
    assert_eq!(n, 300_000);
    assert_eq!(last, (300_000, 300_000));
    let mut got = Vec::new();
    std::fs::File::open(&dest)
        .unwrap()
        .read_to_end(&mut got)
        .unwrap();
    assert_eq!(got, content());

    // Already complete: nothing to do.
    assert_eq!(
        ftp.download("/DCIM/100MEDIA/FILE0001.MP4", &dest, |_, _| {})
            .unwrap(),
        300_000
    );
    ftp.quit();
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn wrong_password_is_refused() {
    let port = spawn_server();
    assert!(Ftp::connect_with("127.0.0.1", port, "anonymous", "nope").is_err());
}

#[test]
fn cancelled_download_keeps_the_partial_file_and_resumes() {
    let port = spawn_server();
    let dir = std::env::temp_dir().join(format!("ga300-ftp-cancel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let dest = dir.join("FILE0001.MP4");
    let path = "/DCIM/100MEDIA/FILE0001.MP4";

    let mut ftp = Ftp::connect_with("127.0.0.1", port, "anonymous", "anonymous").unwrap();
    let err = ftp.download_with(path, &dest, |_, _| false).unwrap_err();
    assert!(
        matches!(&err, icatch_ptpip::ftp::FtpError::Io(e) if e.kind() == std::io::ErrorKind::Interrupted),
        "{err}"
    );
    let partial = std::fs::metadata(&dest).unwrap().len();
    assert!(partial > 0 && partial < 300_000, "partial = {partial}");
    drop(ftp);

    // A new connection resumes from the partial file.
    let mut ftp = Ftp::connect_with("127.0.0.1", port, "anonymous", "anonymous").unwrap();
    assert_eq!(ftp.download(path, &dest, |_, _| {}).unwrap(), 300_000);
    assert_eq!(std::fs::read(&dest).unwrap(), content());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn listing_falls_back_when_the_camera_refuses_list_options() {
    let port = spawn(true);
    let mut ftp = Ftp::connect_with("127.0.0.1", port, "anonymous", "anonymous").unwrap();
    let names: Vec<String> = ftp.walk("/").unwrap().into_iter().map(|e| e.path).collect();
    assert_eq!(
        names,
        ["/DCIM/100MEDIA/FILE0001.MP4", "/DCIM/100MEDIA/FILE0002.JPG"]
    );
}

#[test]
fn a_refusal_names_the_command() {
    let port = spawn(false);
    let msg = Ftp::connect_with("127.0.0.1", port, "anonymous", "bad")
        .err()
        .unwrap()
        .to_string();
    assert!(msg.contains("PASS"), "{msg}");
}

#[test]
fn delete_removes_a_file_and_refusal_is_an_error() {
    let port = spawn_server();
    let mut ftp = Ftp::connect_with("127.0.0.1", port, "anonymous", "anonymous").unwrap();
    ftp.delete("/DCIM/100MEDIA/FILE0002.JPG").unwrap();
    let e = ftp
        .delete("/DCIM/100MEDIA/NOPE.JPG")
        .unwrap_err()
        .to_string();
    assert!(e.contains("DELE") && e.contains("550"), "{e}");
}
