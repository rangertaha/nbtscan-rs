//! The scan loop: sends a node status query to each address, reads the
//! replies as they come, and waits for late ones after the last query.

use std::collections::HashSet;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant};

use crate::packet::{self, NodeStatus};
use crate::targets::Range;

/// Bytes on the wire for one query: the payload plus the UDP and IPv4
/// headers.
pub const WIRE_BYTES: u64 = packet::QUERY_LEN as u64 + 8 + 20;

#[derive(Debug, Clone)]
pub struct Config {
    /// How long to wait for replies after the last query of a pass.
    pub timeout: Duration,
    /// Extra passes over the hosts that haven't answered.
    pub retransmits: u32,
    /// Minimum time between two queries.
    pub interval: Option<Duration>,
    /// Destination port.
    pub port: u16,
}

#[derive(Debug, Clone, Default)]
pub struct Summary {
    pub scanned: u64,
    pub responded: usize,
    pub sent: u64,
    pub elapsed: Duration,
}

/// The time between queries that keeps the output under `bps` bits per
/// second.
pub fn interval_for(bps: u64) -> Duration {
    Duration::from_nanos((WIRE_BYTES * 8 * 1_000_000_000).div_ceil(bps.max(1)))
}

/// Waits until the socket is readable or `timeout` passes. Returns whether
/// it is readable.
fn wait_readable(sock: &UdpSocket, timeout: Duration) -> io::Result<bool> {
    let mut pfd = libc::pollfd {
        fd: sock.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let ts = libc::timespec {
        tv_sec: timeout.as_secs().min(i32::MAX as u64) as libc::time_t,
        tv_nsec: timeout.subsec_nanos() as libc::c_long,
    };
    loop {
        // SAFETY: one valid pollfd, a valid timespec and no signal mask.
        let rc = unsafe { libc::ppoll(&mut pfd, 1, &ts, std::ptr::null()) };
        if rc >= 0 {
            return Ok(rc > 0);
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

struct State<'a, R, E> {
    sock: &'a UdpSocket,
    port: u16,
    ranges: &'a [Range],
    seen: HashSet<Ipv4Addr>,
    answered: u64,
    buf: Vec<u8>,
    on_reply: R,
    on_error: E,
}

impl<R, E> State<'_, R, E>
where
    R: FnMut(Ipv4Addr, NodeStatus) -> io::Result<()>,
    E: FnMut(Ipv4Addr, &io::Error),
{
    /// Reads every datagram that is waiting, without blocking.
    fn drain(&mut self) -> io::Result<()> {
        loop {
            match self.sock.recv_from(&mut self.buf) {
                Ok((n, SocketAddr::V4(from))) => {
                    if from.port() != self.port {
                        continue;
                    }
                    let Ok(status) = packet::parse_reply(&self.buf[..n]) else {
                        continue;
                    };
                    let ip = *from.ip();
                    if !self.seen.insert(ip) {
                        continue;
                    }
                    if self
                        .ranges
                        .iter()
                        .any(|r| (r.start..=r.end).contains(&ip.into()))
                    {
                        self.answered += 1;
                    }
                    (self.on_reply)(ip, status)?;
                }
                Ok(_) => continue,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                // ICMP errors from earlier queries, reported on the socket.
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::ConnectionRefused | io::ErrorKind::ConnectionReset
                    ) =>
                {
                    continue;
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// Reads replies until `deadline`, or until every target has answered.
    fn receive_until(&mut self, deadline: Instant, total: u64) -> io::Result<()> {
        loop {
            self.drain()?;
            if self.answered >= total {
                return Ok(());
            }
            let now = Instant::now();
            if now >= deadline {
                return Ok(());
            }
            wait_readable(self.sock, deadline - now)?;
        }
    }

    fn send(&mut self, ip: Ipv4Addr, query: &[u8]) -> io::Result<bool> {
        let mut tries = 0;
        loop {
            match self.sock.send_to(query, (ip, self.port)) {
                Ok(_) => return Ok(true),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e)
                    if (e.kind() == io::ErrorKind::WouldBlock
                        || e.raw_os_error() == Some(libc::ENOBUFS))
                        && tries < 50 =>
                {
                    tries += 1;
                    self.receive_until(Instant::now() + Duration::from_millis(2), u64::MAX)?;
                }
                Err(e) => {
                    (self.on_error)(ip, &e);
                    return Ok(false);
                }
            }
        }
    }
}

/// Scans `ranges` with `sock`, which must be non-blocking. `on_reply` gets
/// the first reply from each address, in the order they arrive; replies from
/// addresses outside the ranges (answers to a broadcast) are passed on too.
/// `on_error` gets queries that couldn't be sent.
pub fn run<R, E>(
    sock: &UdpSocket,
    ranges: &[Range],
    cfg: &Config,
    on_reply: R,
    on_error: E,
) -> io::Result<Summary>
where
    R: FnMut(Ipv4Addr, NodeStatus) -> io::Result<()>,
    E: FnMut(Ipv4Addr, &io::Error),
{
    let start = Instant::now();
    let total = crate::targets::count(ranges);
    let mut st = State {
        sock,
        port: cfg.port,
        ranges,
        seen: HashSet::new(),
        answered: 0,
        buf: vec![0u8; 65536],
        on_reply,
        on_error,
    };
    let mut sent: u64 = 0;
    let mut next_send = Instant::now();
    // Transaction IDs start from a value that changes from run to run.
    let base = (std::process::id() as u16).wrapping_mul(0x9e37);
    for _pass in 0..=cfg.retransmits {
        for range in ranges {
            for ip in range.iter() {
                if st.seen.contains(&ip) {
                    continue;
                }
                if let Some(iv) = cfg.interval {
                    st.receive_until(next_send, u64::MAX)?;
                    next_send = Instant::now() + iv;
                }
                let query = packet::build_query(base.wrapping_add(sent as u16));
                if st.send(ip, &query)? {
                    sent += 1;
                }
                st.drain()?;
            }
        }
        st.receive_until(Instant::now() + cfg.timeout, total)?;
        if st.answered >= total {
            break;
        }
    }
    Ok(Summary {
        scanned: total,
        responded: st.seen.len(),
        sent,
        elapsed: start.elapsed(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::tests::{entry, reply};
    use crate::targets;

    #[test]
    fn bandwidth_to_interval() {
        // 78 bytes, 624 bits per query.
        assert_eq!(interval_for(624), Duration::from_secs(1));
        assert_eq!(interval_for(6240), Duration::from_millis(100));
        assert_eq!(interval_for(1_000_000), Duration::from_nanos(624_000));
        assert_eq!(interval_for(0), Duration::from_nanos(624_000_000_000));
    }

    /// A responder on 127.0.0.1 that answers each query once and ignores
    /// the second address.
    #[test]
    fn scans_a_local_responder() {
        let responder = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = responder.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            let mut buf = [0u8; 512];
            responder
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let (n, from) = responder.recv_from(&mut buf).unwrap();
            assert_eq!(n, packet::QUERY_LEN);
            let trn = u16::from_be_bytes([buf[0], buf[1]]);
            // Garbage first, then a query (not a reply), then the reply twice.
            responder.send_to(b"junk", from).unwrap();
            responder.send_to(&packet::build_query(1), from).unwrap();
            let r = reply(trn, &[entry(b"HOST", 0, 0x0400)], [2, 0, 0, 0, 0, 1], 46);
            responder.send_to(&r, from).unwrap();
            responder.send_to(&r, from).unwrap();
        });
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        sock.set_nonblocking(true).unwrap();
        let ranges = vec![targets::parse("127.0.0.1").unwrap()];
        let cfg = Config {
            timeout: Duration::from_secs(3),
            retransmits: 0,
            interval: Some(Duration::from_millis(1)),
            port,
        };
        let mut got = Vec::new();
        let s = run(
            &sock,
            &ranges,
            &cfg,
            |ip, st| {
                got.push((ip, st));
                Ok(())
            },
            |_, e| panic!("{e}"),
        )
        .unwrap();
        t.join().unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, Ipv4Addr::LOCALHOST);
        assert_eq!(got[0].1.names[0].text(), "HOST");
        assert_eq!(s.responded, 1);
        assert_eq!(s.sent, 1);
        assert_eq!(s.scanned, 1);
        // Every target answered, so it didn't wait out the timeout.
        assert!(s.elapsed < Duration::from_secs(2), "{:?}", s.elapsed);
    }

    #[test]
    fn waits_and_retransmits_when_nobody_answers() {
        let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = silent.local_addr().unwrap().port();
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        sock.set_nonblocking(true).unwrap();
        let ranges = vec![targets::parse("127.0.0.1").unwrap()];
        let cfg = Config {
            timeout: Duration::from_millis(50),
            retransmits: 2,
            interval: None,
            port,
        };
        let s = run(&sock, &ranges, &cfg, |_, _| Ok(()), |_, _| {}).unwrap();
        assert_eq!(s.sent, 3);
        assert_eq!(s.responded, 0);
        assert!(s.elapsed >= Duration::from_millis(150));
        silent.set_nonblocking(true).unwrap();
        let mut buf = [0u8; 64];
        let mut n = 0;
        while silent.recv_from(&mut buf).is_ok() {
            n += 1;
        }
        assert_eq!(n, 3);
    }
}
