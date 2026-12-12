// SPDX-License-Identifier: AGPL-3.0-or-later
//! Finding the camera on the network, instead of assuming its address.
//!
//! The camera makes its own Wi-Fi network and is its gateway, usually at
//! `x.y.z.1`. Looking is gentle on purpose: [`guess`] sends nothing; [`find`]
//! only opens (and closes) a TCP connection to the PTP/IP port of a couple of
//! likely addresses; the whole-network scan runs only when asked for.
//!
//! The camera is recognised by the banner of its FTP server (port 21,
//! "iCatch FTP Server"), not by the PTP/IP port: it takes one PTP session at a
//! time, and a bare connect-and-close there left it refusing the real session
//! for a couple of minutes.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

/// The private IPv4 addresses of this device (loopback and the like left out).
pub fn local_addresses() -> Vec<Ipv4Addr> {
    if_addrs::get_if_addrs()
        .map(|v| {
            v.into_iter()
                .filter_map(|i| match i.ip() {
                    IpAddr::V4(a) if !i.is_loopback() && a.is_private() => Some(a),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn with_last(a: Ipv4Addr, last: u8) -> Ipv4Addr {
    let o = a.octets();
    Ipv4Addr::new(o[0], o[1], o[2], last)
}

/// Where the camera most likely is on each of our networks: `.1` first
/// (the camera is the gateway of its own Wi-Fi), then `.254`.
pub fn candidates_for(local: &[Ipv4Addr]) -> Vec<Ipv4Addr> {
    let mut out: Vec<Ipv4Addr> = Vec::new();
    for last in [1u8, 254] {
        for &a in local {
            let c = with_last(a, last);
            if !local.contains(&c) && !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out
}

/// Every other address of the /24 networks we are on.
pub fn scan_hosts_for(local: &[Ipv4Addr]) -> Vec<Ipv4Addr> {
    let mut out: Vec<Ipv4Addr> = Vec::new();
    for &a in local {
        for last in 1..=254u8 {
            let c = with_last(a, last);
            if !local.contains(&c) && !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out
}

/// The address to show in the connection form. Sends nothing.
pub fn guess() -> String {
    candidates_for(&local_addresses())
        .first()
        .map(|a| a.to_string())
        .unwrap_or_else(|| crate::DEFAULT_HOST.to_string())
}

/// FTP port of the camera.
pub const FTP_PORT: u16 = 21;

/// True if `ip:port` greets like the camera's FTP server. Says `QUIT` and
/// closes politely.
pub fn is_camera(ip: Ipv4Addr, port: u16, timeout: Duration) -> bool {
    let Ok(mut s) = TcpStream::connect_timeout(&SocketAddr::new(IpAddr::V4(ip), port), timeout)
    else {
        return false;
    };
    let _ = s.set_read_timeout(Some(timeout));
    let mut buf = [0u8; 128];
    let n = s.read(&mut buf).unwrap_or(0);
    let _ = s.write_all(b"QUIT\r\n");
    String::from_utf8_lossy(&buf[..n]).contains("iCatch")
}

fn open_among(hosts: &[Ipv4Addr], port: u16, timeout: Duration, threads: usize) -> Vec<Ipv4Addr> {
    let mut found = Vec::new();
    for chunk in hosts.chunks(threads.max(1)) {
        std::thread::scope(|s| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|&h| s.spawn(move || is_camera(h, port, timeout).then_some(h)))
                .collect();
            for h in handles {
                if let Ok(Some(ip)) = h.join() {
                    found.push(ip);
                }
            }
        });
    }
    found
}

/// Looks for the camera: the likely addresses first and, only if `scan` is
/// set and none answered, the whole /24 of each of our networks.
pub fn find(scan: bool, timeout: Duration) -> Vec<Ipv4Addr> {
    find_on(&local_addresses(), FTP_PORT, scan, timeout)
}

pub fn find_on(local: &[Ipv4Addr], port: u16, scan: bool, timeout: Duration) -> Vec<Ipv4Addr> {
    let found = open_among(&candidates_for(local), port, timeout, 8);
    if !found.is_empty() || !scan {
        return found;
    }
    open_among(&scan_hosts_for(local), port, timeout, 64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> Ipv4Addr {
        s.parse().unwrap()
    }

    #[test]
    fn candidates_are_gateway_first_and_never_ourselves() {
        let c = candidates_for(&[ip("192.168.1.10"), ip("192.168.43.2")]);
        assert_eq!(
            c,
            [
                ip("192.168.1.1"),
                ip("192.168.43.1"),
                ip("192.168.1.254"),
                ip("192.168.43.254")
            ]
        );
        // We are the .1 of our own network (a hotspot): it is not a candidate.
        assert_eq!(
            candidates_for(&[ip("192.168.43.1")]),
            [ip("192.168.43.254")]
        );
        assert!(candidates_for(&[]).is_empty());
    }

    #[test]
    fn scan_covers_the_subnet_without_us() {
        let s = scan_hosts_for(&[ip("10.0.0.7")]);
        assert_eq!(s.len(), 253);
        assert!(!s.contains(&ip("10.0.0.7")) && s.contains(&ip("10.0.0.1")));
    }

    #[test]
    fn recognises_the_camera_banner_and_nothing_else() {
        use std::net::TcpListener;
        let serve = |banner: &'static str| {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = l.local_addr().unwrap().port();
            std::thread::spawn(move || {
                if let Ok((mut c, _)) = l.accept() {
                    let _ = c.write_all(banner.as_bytes());
                    let mut b = [0u8; 16];
                    let _ = c.read(&mut b);
                }
            });
            port
        };
        let lo = ip("127.0.0.1");
        let t = Duration::from_millis(800);
        assert!(is_camera(
            lo,
            serve("220 Welcomd to iCatch FTP Server\r\n"),
            t
        ));
        assert!(!is_camera(lo, serve("220 ProFTPD ready\r\n"), t));
        // Nothing listening.
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let closed = l.local_addr().unwrap().port();
        drop(l);
        assert!(!is_camera(lo, closed, t));
        assert_eq!(open_among(&[lo], closed, t, 4), Vec::<Ipv4Addr>::new());
    }
}
