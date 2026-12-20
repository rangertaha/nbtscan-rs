//! End to end scans of a fake NetBIOS name service on loopback addresses.
//! The responder runs in the test on 127.0.0.1 to 127.0.0.5, on a free port
//! that the binary is pointed at with --port, so nothing leaves the machine
//! and no root is needed.

use std::net::UdpSocket;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_nbtscan-rs");

/// The queries each fake host got, by last octet.
type Log = Arc<Mutex<Vec<(u8, Vec<u8>)>>>;

const GROUP: u16 = 0x8000;
const ACTIVE: u16 = 0x0400;

fn entry(name: &[u8], suffix: u8, flags: u16) -> Vec<u8> {
    let mut e = name.to_vec();
    e.resize(15, b' ');
    e.push(suffix);
    e.extend_from_slice(&flags.to_be_bytes());
    e
}

fn reply(query: &[u8], entries: &[Vec<u8>], mac: [u8; 6]) -> Vec<u8> {
    let mut rdata = vec![entries.len() as u8];
    for e in entries {
        rdata.extend_from_slice(e);
    }
    rdata.extend_from_slice(&mac);
    rdata.extend_from_slice(&[0u8; 46]);
    let mut p = query[..2].to_vec();
    p.extend_from_slice(&[0x84, 0x00, 0, 0, 0, 1, 0, 0, 0, 0]);
    p.extend_from_slice(&query[12..46]);
    p.extend_from_slice(&[0x00, 0x21, 0x00, 0x01, 0, 0, 0, 0]);
    p.extend_from_slice(&(rdata.len() as u16).to_be_bytes());
    p.extend_from_slice(&rdata);
    p
}

/// What the fake host at 127.0.0.<n> sends for its `count`th query, if
/// anything.
fn answer(n: u8, query: &[u8], count: usize) -> Option<Vec<u8>> {
    match n {
        1 => Some(reply(
            query,
            &[
                entry(b"DESKTOP-01", 0x00, ACTIVE),
                entry(b"WORKGROUP", 0x00, GROUP | ACTIVE),
                entry(b"DESKTOP-01", 0x20, ACTIVE),
                entry(b"WORKGROUP", 0x1e, GROUP | ACTIVE),
                entry(b"JDOE", 0x03, ACTIVE),
            ],
            [0x00, 0x00, 0x5e, 0x00, 0x53, 0x01],
        )),
        2 => Some(reply(
            query,
            &[
                entry(b"FILES", 0x00, ACTIVE),
                entry(b"FILES", 0x03, ACTIVE),
                entry(b"FILES", 0x20, ACTIVE),
                entry(b"\x01\x02__MSBROWSE__\x02", 0x01, GROUP | ACTIVE),
                entry(b"LAB", 0x00, GROUP | ACTIVE),
                entry(b"LAB", 0x1d, ACTIVE),
            ],
            [0; 6],
        )),
        // 127.0.0.3 never answers.
        4 => {
            let mut p = reply(query, &[entry(b"CUT", 0, ACTIVE)], [0; 6]);
            p.truncate(57);
            Some(p)
        }
        // 127.0.0.5 only answers the second query, for -m.
        5 if count >= 2 => Some(reply(
            query,
            &[entry(b"SLOW", 0x00, ACTIVE)],
            [0x00, 0x00, 0x5e, 0x00, 0x53, 0x05],
        )),
        _ => None,
    }
}

/// The fake responder: one thread serving every address in turn, so the
/// replies go out in the order the queries came.
struct Responder {
    port: u16,
    queries: Log,
    stop: Arc<AtomicBool>,
}

impl Responder {
    fn start() -> Responder {
        let (port, socks) = (0..50)
            .find_map(|_| {
                let first = UdpSocket::bind("127.0.0.1:0").ok()?;
                let port = first.local_addr().ok()?.port();
                let mut socks = vec![(1u8, first)];
                for n in 2..=5u8 {
                    socks.push((
                        n,
                        UdpSocket::bind(("127.0.0.".to_string() + &n.to_string(), port)).ok()?,
                    ));
                }
                Some((port, socks))
            })
            .expect("can't bind the fake responder on 127.0.0.1-5");
        let queries = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (q, s) = (queries.clone(), stop.clone());
        thread::spawn(move || {
            for (_, sock) in &socks {
                sock.set_nonblocking(true).unwrap();
            }
            let mut buf = [0u8; 1024];
            while !s.load(Ordering::Relaxed) {
                let mut idle = true;
                for (n, sock) in &socks {
                    while let Ok((len, from)) = sock.recv_from(&mut buf) {
                        idle = false;
                        let query = buf[..len].to_vec();
                        let count = {
                            let mut q = q.lock().unwrap();
                            q.push((*n, query.clone()));
                            q.iter().filter(|(m, _)| m == n).count()
                        };
                        if len >= 50
                            && let Some(r) = answer(*n, &query, count)
                        {
                            let _ = sock.send_to(&r, from);
                        }
                    }
                }
                if idle {
                    thread::sleep(Duration::from_micros(200));
                }
            }
        });
        Responder {
            port,
            queries,
            stop,
        }
    }

    fn scan(&self, args: &[&str]) -> Output {
        Command::new(BIN)
            .args(args)
            .args(["--port", &self.port.to_string()])
            .output()
            .unwrap()
    }

    fn queries_to(&self, n: u8) -> usize {
        self.queries
            .lock()
            .unwrap()
            .iter()
            .filter(|(m, _)| *m == n)
            .count()
    }
}

impl Drop for Responder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn out(o: &Output) -> String {
    assert_eq!(
        o.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8(o.stdout.clone()).unwrap()
}

#[test]
fn table() {
    let r = Responder::start();
    let o = r.scan(&["-t", "300", "127.0.0.1-4"]);
    assert_eq!(
        out(&o),
        "Doing NBT name scan for addresses from 127.0.0.1-4\n\n\
IP address       NetBIOS Name     Server    User             MAC address      \n\
------------------------------------------------------------------------------\n\
127.0.0.1        DESKTOP-01       <server>  JDOE             00:00:5e:00:53:01\n\
127.0.0.2        FILES            <server>  FILES            00:00:00:00:00:00\n\
127.0.0.4        <unknown>                  <unknown>        \n"
    );
    assert_eq!(o.stderr, b"");
    // Every address got exactly one query.
    for n in 1..=4 {
        assert_eq!(r.queries_to(n), 1, "127.0.0.{n}");
    }
    let q = &r.queries.lock().unwrap()[0].1;
    assert_eq!(q.len(), 50);
    assert_eq!(&q[12..46], b"\x20CKAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\x00");
}

#[test]
fn quiet_table_has_no_header() {
    let r = Responder::start();
    let got = out(&r.scan(&["-q", "-t", "300", "127.0.0.1/30"]));
    assert_eq!(
        got,
        "127.0.0.1        DESKTOP-01       <server>  JDOE             00:00:5e:00:53:01\n\
127.0.0.2        FILES            <server>  FILES            00:00:00:00:00:00\n"
    );
}

#[test]
fn verbose() {
    let r = Responder::start();
    let got = out(&r.scan(&["-v", "-t", "300", "127.0.0.2", "127.0.0.4"]));
    assert_eq!(
        got,
        "Doing NBT name scan for addresses from 127.0.0.2 127.0.0.4\n\n\
\nNetBIOS Name Table for Host 127.0.0.2:\n\n\
Name             Service          Type             \n\
----------------------------------------\n\
FILES            <00>             UNIQUE\n\
FILES            <03>             UNIQUE\n\
FILES            <20>             UNIQUE\n\
\x01\x02__MSBROWSE__\x02  <01>              GROUP\n\
LAB              <00>              GROUP\n\
LAB              <1d>             UNIQUE\n\
\nAdapter address: 00:00:00:00:00:00\n\
----------------------------------------\n\
\nNetBIOS Name Table for Host 127.0.0.4:\n\n\
Name             Service          Type             \n\
----------------------------------------\n\
----------------------------------------\n"
    );
    let human = out(&r.scan(&["-v", "-h", "-q", "-t", "300", "127.0.0.2"]));
    assert!(human.starts_with("\nNetBIOS Name Table for Host 127.0.0.2:\n"));
    assert!(human.contains("\x01\x02__MSBROWSE__\x02  Master Browser\n"));
    assert!(human.contains("LAB              Domain Name\n"));
    assert!(human.contains("FILES            File Server Service\n"));
}

#[test]
fn script_output() {
    let r = Responder::start();
    assert_eq!(
        out(&r.scan(&["-s", ":", "-t", "300", "127.0.0.1-4"])),
        "127.0.0.1:DESKTOP-01     :<server>:JDOE           :00:00:5e:00:53:01\n\
127.0.0.2:FILES          :<server>:FILES          :00:00:00:00:00:00\n\
127.0.0.4:<unknown>::<unknown>:\n"
    );
    assert_eq!(
        out(&r.scan(&["-v", "-s", ":", "-t", "300", "127.0.0.1", "127.0.0.4"])),
        "127.0.0.1:DESKTOP-01     :00U\n\
127.0.0.1:WORKGROUP      :00G\n\
127.0.0.1:DESKTOP-01     :20U\n\
127.0.0.1:WORKGROUP      :1eG\n\
127.0.0.1:JDOE           :03U\n\
127.0.0.1:MAC:00:00:5e:00:53:01\n"
    );
    assert_eq!(
        out(&r.scan(&["-v", "-h", "-s", "|", "-t", "300", "127.0.0.1"])),
        "127.0.0.1|DESKTOP-01     |Workstation Service\n\
127.0.0.1|WORKGROUP      |Domain Name\n\
127.0.0.1|DESKTOP-01     |File Server Service\n\
127.0.0.1|WORKGROUP      |Browser Service Elections\n\
127.0.0.1|JDOE           |Messenger Service\n\
127.0.0.1|MAC|00:00:5e:00:53:01\n"
    );
}

#[test]
fn hosts_formats() {
    let r = Responder::start();
    assert_eq!(
        out(&r.scan(&["-e", "-t", "300", "127.0.0.1-2"])),
        "127.0.0.1\tDESKTOP-01     \n127.0.0.2\tFILES          \n"
    );
    assert_eq!(
        out(&r.scan(&["-l", "-s", ":", "-t", "300", "127.0.0.1-2"])),
        "127.0.0.1\tDESKTOP-01     \t#PRE\n127.0.0.2\tFILES          \t#PRE\n"
    );
}

#[test]
fn dump() {
    let r = Responder::start();
    let got = out(&r.scan(&["-d", "-q", "-t", "300", "127.0.0.1"]));
    assert!(got.starts_with("\nPacket dump for Host 127.0.0.1:\n\nTransaction ID: 0x"));
    assert!(got.contains("Flags: 0x8400 (33792)\n"));
    assert!(got.contains("Number of names: 0x05 (5)\n"));
    assert!(got.contains("JDOE              Service: 0x03 Flags: 0x0400\n"));
    assert!(got.ends_with("Packet sessions: 0x0000 (0)\n"));
}

#[test]
fn json() {
    let r = Responder::start();
    let got = out(&r.scan(&["--json", "-t", "300", "127.0.0.1-4"]));
    let doc: serde_json::Value = serde_json::from_str(&got).unwrap();
    assert_eq!(doc["format"], 1);
    assert_eq!(doc["version"], "0.1.0");
    let hosts = doc["hosts"].as_array().unwrap();
    assert_eq!(hosts.len(), 3);
    assert_eq!(hosts[0]["ip"], "127.0.0.1");
    assert_eq!(hosts[0]["name"], "DESKTOP-01");
    assert_eq!(hosts[0]["workgroup"], "WORKGROUP");
    assert_eq!(hosts[0]["user"], "JDOE");
    assert_eq!(hosts[0]["server"], true);
    assert_eq!(hosts[0]["mac"], "00:00:5e:00:53:01");
    assert_eq!(hosts[0]["names"].as_array().unwrap().len(), 5);
    assert_eq!(hosts[1]["names"][3]["name"], "\u{1}\u{2}__MSBROWSE__\u{2}");
    assert_eq!(hosts[1]["names"][3]["service"], "Master Browser");
    assert_eq!(hosts[2]["truncated"], true);
    assert_eq!(hosts[2]["name"], serde_json::Value::Null);
    assert_eq!(doc["summary"]["scanned"], 4);
    assert_eq!(doc["summary"]["responded"], 3);
    assert_eq!(doc["summary"]["queries_sent"], 4);
}

#[test]
fn retransmits_reach_slow_hosts() {
    let r = Responder::start();
    assert_eq!(out(&r.scan(&["-s", ":", "-t", "100", "127.0.0.5"])), "");
    assert_eq!(r.queries_to(5), 1);
    let got = out(&r.scan(&["-s", ":", "-t", "100", "-m", "2", "127.0.0.1", "127.0.0.5"]));
    assert_eq!(
        got,
        "127.0.0.1:DESKTOP-01     :<server>:JDOE           :00:00:5e:00:53:01\n\
127.0.0.5:SLOW           ::<unknown>:00:00:5e:00:53:05\n"
    );
    // 127.0.0.1 answered the first query and wasn't asked again; 127.0.0.5
    // answered its second query (counting the first scan), so -m 2 stopped
    // after one retransmit.
    assert_eq!(r.queries_to(1), 1);
    assert_eq!(r.queries_to(5), 2);
}

#[test]
fn timing() {
    let r = Responder::start();
    // A host that answers ends the scan without waiting out the timeout.
    let t = Instant::now();
    out(&r.scan(&["-q", "-t", "5000", "127.0.0.1"]));
    assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
    // A silent host costs the whole timeout.
    let t = Instant::now();
    out(&r.scan(&["-q", "-t", "300", "127.0.0.3"]));
    assert!(t.elapsed() >= Duration::from_millis(300));
    // -b: 4 queries of 624 bits at 6240 bits per second are 100 ms apart.
    let t = Instant::now();
    out(&r.scan(&[
        "-q",
        "-t",
        "10",
        "-b",
        "6240",
        "127.0.0.3",
        "127.0.0.3",
        "127.0.0.3",
        "127.0.0.3",
    ]));
    assert!(
        t.elapsed() >= Duration::from_millis(300),
        "{:?}",
        t.elapsed()
    );
}

#[test]
fn targets_from_a_file() {
    let r = Responder::start();
    let dir = std::env::temp_dir().join(format!("nbtscan-rs-e2e-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("targets");
    std::fs::write(&file, "# fake hosts\n127.0.0.1\n\n127.0.0.2-3\nnope\n").unwrap();
    let o = r.scan(&["-e", "-t", "200", "-f", file.to_str().unwrap()]);
    assert_eq!(
        out(&o),
        "127.0.0.1\tDESKTOP-01     \n127.0.0.2\tFILES          \n"
    );
    assert_eq!(
        String::from_utf8_lossy(&o.stderr),
        format!(
            "nbtscan-rs: {} line 5: nope is not an IP address or address range, skipped\n",
            file.display()
        )
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
