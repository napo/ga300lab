// SPDX-License-Identifier: AGPL-3.0-or-later
//! Minimal passive-mode FTP client for the camera's file server (port 21).
//!
//! The camera takes `anonymous` / `anonymous` and `LIST -aL`, `SIZE`,
//! `MDTM`, `REST` and `RETR`. Downloads resume where a partial file stops.

use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

pub const PORT: u16 = 21;
pub const USER: &str = "anonymous";
pub const PASSWORD: &str = "anonymous";

#[derive(Debug)]
pub enum FtpError {
    Io(std::io::Error),
    /// Unexpected reply: code and text.
    Reply(u32, String),
    Parse(String),
}

impl std::fmt::Display for FtpError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            FtpError::Io(e) => write!(f, "FTP I/O: {e}"),
            FtpError::Reply(c, t) => write!(f, "FTP reply {c}: {t}"),
            FtpError::Parse(s) => write!(f, "FTP: {s}"),
        }
    }
}
impl std::error::Error for FtpError {}
impl From<std::io::Error> for FtpError {
    fn from(e: std::io::Error) -> Self {
        FtpError::Io(e)
    }
}
pub type Result<T> = std::result::Result<T, FtpError>;

/// One entry of a directory listing.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    /// Date as printed by the server, e.g. `Dec 12 17:36` (no time zone, and
    /// the year only for old files).
    pub date: String,
    /// Full path on the camera, e.g. `/DCIM/100MEDIA/FILE0001.MP4`.
    pub path: String,
}

pub struct Ftp {
    ctrl: BufReader<TcpStream>,
    host: String,
    timeout: Duration,
    /// Print the FTP dialogue to stderr (env `GA300_FTP_DEBUG=1`).
    debug: bool,
    /// Which way of listing the camera accepted, so a failing form is not
    /// retried for every directory.
    list_style: usize,
}

impl Ftp {
    /// Connects and logs in with the camera's credentials.
    pub fn connect(host: &str) -> Result<Ftp> {
        Self::connect_with(host, PORT, USER, PASSWORD)
    }

    pub fn connect_with(host: &str, port: u16, user: &str, password: &str) -> Result<Ftp> {
        let timeout = Duration::from_secs(15);
        let addr = resolve(host, port)?;
        let s = TcpStream::connect_timeout(&addr, timeout)?;
        s.set_read_timeout(Some(timeout))?;
        s.set_nodelay(true)?;
        let mut ftp = Ftp {
            ctrl: BufReader::new(s),
            host: host.to_string(),
            timeout,
            debug: std::env::var_os("GA300_FTP_DEBUG").is_some(),
            list_style: 0,
        };
        ftp.expect(&[220])?;
        let (code, _) = ftp.cmd(&format!("USER {user}"))?;
        if code == 331 {
            ftp.cmd_expect(&format!("PASS {password}"), &[230, 202])?;
        } else if code != 230 {
            return Err(FtpError::Reply(code, "USER refused".into()));
        }
        ftp.cmd_expect("TYPE I", &[200])?;
        Ok(ftp)
    }

    fn send(&mut self, line: &str) -> Result<()> {
        if self.debug {
            eprintln!(
                "FTP > {}",
                if line.starts_with("PASS ") {
                    "PASS ****"
                } else {
                    line
                }
            );
        }
        // One write: the camera's FTP server takes a lone CRLF in a second
        // TCP segment for an empty command and answers it with a 500.
        let mut buf = Vec::with_capacity(line.len() + 2);
        buf.extend_from_slice(line.as_bytes());
        buf.extend_from_slice(b"\r\n");
        self.ctrl.get_mut().write_all(&buf)?;
        Ok(())
    }

    /// Reads one (possibly multi-line) reply.
    fn reply(&mut self) -> Result<(u32, String)> {
        let mut line = String::new();
        if self.ctrl.read_line(&mut line)? == 0 {
            return Err(FtpError::Parse("connection closed".into()));
        }
        let code: u32 = line
            .get(..3)
            .and_then(|c| c.parse().ok())
            .ok_or_else(|| FtpError::Parse(format!("bad reply: {}", line.trim_end())))?;
        let mut text = line[3..].trim().trim_start_matches('-').trim().to_string();
        if line.as_bytes().get(3) == Some(&b'-') {
            let end = format!("{code} ");
            loop {
                let mut l = String::new();
                if self.ctrl.read_line(&mut l)? == 0 {
                    break;
                }
                if l.starts_with(&end) {
                    text = l[4..].trim().to_string();
                    break;
                }
            }
        }
        if self.debug {
            eprintln!("FTP < {code} {text}");
        }
        Ok((code, text))
    }

    fn expect(&mut self, ok: &[u32]) -> Result<(u32, String)> {
        let (c, t) = self.reply()?;
        if ok.contains(&c) {
            Ok((c, t))
        } else {
            Err(FtpError::Reply(c, t))
        }
    }

    fn cmd(&mut self, line: &str) -> Result<(u32, String)> {
        self.send(line)?;
        self.reply()
    }

    /// Sends a command and checks the reply; a refusal names the command.
    fn cmd_expect(&mut self, line: &str, ok: &[u32]) -> Result<(u32, String)> {
        self.send(line)?;
        self.expect(ok).map_err(|e| match e {
            FtpError::Reply(c, t) => FtpError::Reply(c, format!("{line}: {t}")),
            e => e,
        })
    }

    /// Opens a passive data connection.
    fn pasv(&mut self) -> Result<TcpStream> {
        let (_, text) = self.cmd_expect("PASV", &[227])?;
        let (_, port) = parse_pasv(&text)?;
        // Use the control host, not the address in the reply: some servers
        // report an internal address.
        let addr = resolve(&self.host, port)?;
        let s = TcpStream::connect_timeout(&addr, self.timeout)?;
        s.set_read_timeout(Some(self.timeout))?;
        Ok(s)
    }

    /// Lists a directory. The GA300's server ignores options and paths on
    /// `LIST` (it answers 501), so the first form is `CWD <dir>` then a plain
    /// `LIST`; `LIST -aL <dir>` and `LIST <dir>` are kept for other servers.
    /// The first form that works is remembered.
    pub fn list(&mut self, dir: &str) -> Result<Vec<Entry>> {
        const STYLES: usize = 3;
        // One passive connection serves every attempt: asking for a second
        // PASV while the first is pending gives 503.
        let mut data = self.pasv()?;
        let mut last_err = None;
        for step in 0..STYLES {
            let style = (self.list_style + step) % STYLES;
            let line = match style {
                0 => {
                    if !dir.is_empty() {
                        match self.cmd_expect(&format!("CWD {dir}"), &[250, 200]) {
                            Ok(_) => {}
                            Err(FtpError::Reply(c, t)) if (500..600).contains(&c) => {
                                last_err = Some(FtpError::Reply(c, t));
                                continue;
                            }
                            Err(e) => return Err(e),
                        }
                    }
                    "LIST".to_string()
                }
                1 if dir.is_empty() => "LIST -aL".to_string(),
                1 => format!("LIST -aL {dir}"),
                _ if dir.is_empty() => "LIST".to_string(),
                _ => format!("LIST {dir}"),
            };
            match self.cmd_expect(&line, &[125, 150]) {
                Ok(_) => {
                    self.list_style = style;
                    let mut raw = String::new();
                    data.read_to_string(&mut raw)?;
                    drop(data);
                    self.expect(&[226, 250])?;
                    let base = dir.trim_end_matches('/');
                    return Ok(raw
                        .lines()
                        .filter_map(parse_list_line)
                        .filter(|e| e.name != "." && e.name != "..")
                        .map(|mut e| {
                            e.path = format!("{base}/{}", e.name);
                            e
                        })
                        .collect());
                }
                // Only a refused command moves on to the next form.
                Err(FtpError::Reply(c, t)) if (500..600).contains(&c) => {
                    last_err = Some(FtpError::Reply(c, t));
                }
                Err(e) => return Err(e),
            }
        }
        Err(last_err.unwrap_or_else(|| FtpError::Parse("no way to list".into())))
    }

    /// Lists every file under `dir`, recursively (hidden folders are skipped).
    pub fn walk(&mut self, dir: &str) -> Result<Vec<Entry>> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_string()];
        while let Some(d) = stack.pop() {
            for e in self.list(&d)? {
                if e.is_dir {
                    // Hidden folders such as `.Trash-1000` hold deleted files.
                    if !e.name.starts_with('.') {
                        stack.push(e.path.clone());
                    }
                } else {
                    out.push(e);
                }
            }
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    /// Deletes a file from the card. Irreversible.
    pub fn delete(&mut self, path: &str) -> Result<()> {
        self.cmd_expect(&format!("DELE {path}"), &[250, 200])?;
        Ok(())
    }

    pub fn size(&mut self, path: &str) -> Result<u64> {
        let (_, t) = self.cmd_expect(&format!("SIZE {path}"), &[213])?;
        t.trim()
            .parse()
            .map_err(|_| FtpError::Parse(format!("bad SIZE: {t}")))
    }

    /// Modification time as `YYYYMMDDhhmmss` (camera clock).
    pub fn mdtm(&mut self, path: &str) -> Result<String> {
        let (_, t) = self.cmd_expect(&format!("MDTM {path}"), &[213])?;
        Ok(t.trim().to_string())
    }

    /// Downloads `path` to `dest`, resuming a partial file. `progress` gets
    /// (bytes done, total). Returns the final size.
    pub fn download(
        &mut self,
        path: &str,
        dest: &Path,
        mut progress: impl FnMut(u64, u64),
    ) -> Result<u64> {
        self.download_with(path, dest, |d, t| {
            progress(d, t);
            true
        })
    }

    /// Like [`download`](Self::download), but `progress` returns `false` to
    /// cancel. A cancelled transfer returns an `Io` error of kind
    /// `Interrupted`; the partial file stays, so a later download resumes it.
    /// The connection is not usable afterwards: drop it.
    pub fn download_with(
        &mut self,
        path: &str,
        dest: &Path,
        mut progress: impl FnMut(u64, u64) -> bool,
    ) -> Result<u64> {
        let total = self.size(path)?;
        let have = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
        if have == total {
            progress(total, total);
            return Ok(total);
        }
        let start = if have < total { have } else { 0 };
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(start == 0)
            .open(dest)?;
        if start > 0 {
            use std::io::Seek;
            file.seek(std::io::SeekFrom::Start(start))?;
        }
        let mut data = self.pasv()?;
        if start > 0 {
            self.cmd_expect(&format!("REST {start}"), &[350])?;
        }
        self.cmd_expect(&format!("RETR {path}"), &[125, 150])?;
        let mut buf = vec![0u8; 256 * 1024];
        let mut done = start;
        loop {
            let n = data.read(&mut buf)?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])?;
            done += n as u64;
            if !progress(done, total) {
                file.flush()?;
                return Err(FtpError::Io(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "cancelled",
                )));
            }
        }
        file.flush()?;
        drop(data);
        self.expect(&[226, 250])?;
        if done != total {
            return Err(FtpError::Parse(format!(
                "incomplete download: {done} of {total} bytes"
            )));
        }
        Ok(done)
    }

    pub fn quit(mut self) {
        let _ = self.cmd("QUIT");
    }
}

fn resolve(host: &str, port: u16) -> Result<SocketAddr> {
    (host, port)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| FtpError::Parse(format!("cannot resolve host: {host}")))
}

/// Parses `Entering Passive Mode (h1,h2,h3,h4,p1,p2)`.
pub fn parse_pasv(text: &str) -> Result<([u8; 4], u16)> {
    let inner = text
        .split('(')
        .nth(1)
        .and_then(|s| s.split(')').next())
        .unwrap_or(text);
    let nums: Vec<u16> = inner
        .split(',')
        .map(|s| s.trim().trim_matches(|c: char| !c.is_ascii_digit()).parse())
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| FtpError::Parse(format!("bad PASV reply: {text}")))?;
    if nums.len() != 6 || nums.iter().any(|&n| n > 255) {
        return Err(FtpError::Parse(format!("bad PASV reply: {text}")));
    }
    Ok((
        [nums[0] as u8, nums[1] as u8, nums[2] as u8, nums[3] as u8],
        nums[4] * 256 + nums[5],
    ))
}

/// Parses one line of a Unix-style or DOS-style listing.
pub fn parse_list_line(line: &str) -> Option<Entry> {
    let line = line.trim_end();
    if line.is_empty() || line.starts_with("total ") {
        return None;
    }
    let first = line.chars().next()?;
    if matches!(first, 'd' | '-' | 'l') {
        // drwxr-xr-x 1 owner group 4096 Jan  1 12:00 name with spaces
        let mut fields = line.split_whitespace();
        let perms = fields.next()?;
        let _links = fields.next()?;
        // Some servers omit owner/group: find the size as the first number
        // followed by a month name.
        let rest: Vec<&str> = fields.collect();
        let idx = (0..rest.len().saturating_sub(3))
            .find(|&i| rest[i].parse::<u64>().is_ok() && is_month(rest[i + 1]))?;
        let size = rest[idx].parse().ok()?;
        // Name: everything after the 3 date fields, keeping inner spaces.
        let name = nth_field_rest(line, 2 + idx + 4)?;
        return Some(Entry {
            name: name.to_string(),
            is_dir: perms.starts_with('d'),
            size,
            date: rest[idx + 1..idx + 4].join(" "),
            path: String::new(),
        });
    }
    // 01-02-26  12:00PM       <DIR>          DCIM
    // 01-02-26  12:00PM            123456 FILE.MP4
    let mut fields = line.split_whitespace();
    let date = fields.next()?;
    if !date.contains('-') && !date.contains('/') {
        return None;
    }
    let time = fields.next()?;
    let kind = fields.next()?;
    let name = nth_field_rest(line, 3)?;
    let is_dir = kind.eq_ignore_ascii_case("<DIR>");
    let size = if is_dir { 0 } else { kind.parse().ok()? };
    Some(Entry {
        name: name.to_string(),
        is_dir,
        size,
        date: format!("{date} {time}"),
        path: String::new(),
    })
}

fn is_month(s: &str) -> bool {
    matches!(
        s.to_ascii_lowercase().as_str(),
        "jan"
            | "feb"
            | "mar"
            | "apr"
            | "may"
            | "jun"
            | "jul"
            | "aug"
            | "sep"
            | "oct"
            | "nov"
            | "dec"
    )
}

/// The rest of `line` starting at whitespace-separated field `n` (0-based).
fn nth_field_rest(line: &str, n: usize) -> Option<&str> {
    let mut i = 0;
    let bytes = line.as_bytes();
    for _ in 0..n {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
    }
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    (i < bytes.len()).then(|| &line[i..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasv() {
        assert_eq!(
            parse_pasv("Entering Passive Mode (192,168,1,1,195,80).").unwrap(),
            ([192, 168, 1, 1], 50000)
        );
        assert!(parse_pasv("nonsense").is_err());
    }

    #[test]
    fn unix_listing() {
        let e = parse_list_line(
            "-rw-r--r--    1 0        0        123456789 Dec 10 18:05 FILE0001.MP4",
        )
        .unwrap();
        assert_eq!(
            (e.name.as_str(), e.size, e.is_dir),
            ("FILE0001.MP4", 123456789, false)
        );
        assert_eq!(e.date, "Dec 10 18:05");
        let d = parse_list_line("drwxr-xr-x 1 user group 0 Jan  1  2026 100MEDIA").unwrap();
        assert!(d.is_dir);
        let sp = parse_list_line("-rw-r--r-- 1 0 0 10 Dec 10 18:05 my file.jpg").unwrap();
        assert_eq!(sp.name, "my file.jpg");
        let no_group = parse_list_line("-rw-r--r-- 1 owner 42 Dec 10 18:05 A.JPG").unwrap();
        assert_eq!((no_group.name.as_str(), no_group.size), ("A.JPG", 42));
        assert!(parse_list_line("total 12").is_none());
    }

    #[test]
    fn dos_listing() {
        let d = parse_list_line("12-10-26  06:05PM       <DIR>          DCIM").unwrap();
        assert!(d.is_dir && d.name == "DCIM");
        let f = parse_list_line("12-10-26  06:05PM            123456 FILE0001.MP4").unwrap();
        assert_eq!((f.size, f.is_dir), (123456, false));
    }
}
