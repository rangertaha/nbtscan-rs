//! The output formats: nbtscan's table, verbose name tables, script output
//! with a separator, /etc/hosts and lmhosts lines, packet dumps and JSON.
//! Names are written as the bytes received, like nbtscan, so the output is
//! built as bytes rather than strings.

use std::net::Ipv4Addr;

use serde_json::{Value, json};

use crate::packet::{NameEntry, NodeStatus};
use crate::services;

const UNKNOWN: &[u8] = b"<unknown>";
const SERVER: &[u8] = b"<server>";
const RULE_40: &str = "----------------------------------------";

/// Appends `s` padded with spaces to `width` bytes.
fn pad(out: &mut Vec<u8>, s: &[u8], width: usize) {
    out.extend_from_slice(s);
    out.extend(std::iter::repeat_n(b' ', width.saturating_sub(s.len())));
}

/// The banner printed before a scan unless -q, -s, -e or -l is given.
pub fn banner(what: &str) -> Vec<u8> {
    format!("Doing NBT name scan for addresses from {what}\n\n").into_bytes()
}

/// The column header of the table.
pub fn table_header() -> Vec<u8> {
    let mut out = Vec::new();
    pad(&mut out, b"IP address", 17);
    pad(&mut out, b"NetBIOS Name", 17);
    pad(&mut out, b"Server", 10);
    pad(&mut out, b"User", 17);
    pad(&mut out, b"MAC address", 17);
    out.push(b'\n');
    out.extend(std::iter::repeat_n(b'-', 78));
    out.push(b'\n');
    out
}

fn name_or_unknown(n: Option<&NameEntry>) -> &[u8] {
    n.map_or(UNKNOWN, NameEntry::raw)
}

fn mac_text(s: &NodeStatus) -> String {
    s.mac.map(|m| m.to_string()).unwrap_or_default()
}

/// One line of the table.
pub fn table_row(ip: Ipv4Addr, s: &NodeStatus) -> Vec<u8> {
    let mut out = Vec::new();
    pad(&mut out, ip.to_string().as_bytes(), 17);
    pad(&mut out, name_or_unknown(s.computer()), 17);
    pad(&mut out, if s.is_server() { SERVER } else { b"" }, 10);
    pad(&mut out, name_or_unknown(s.user()), 17);
    out.extend_from_slice(mac_text(s).as_bytes());
    out.push(b'\n');
    out
}

/// One line of the table with fields separated by `sep` (-s).
pub fn script_row(ip: Ipv4Addr, s: &NodeStatus, sep: &[u8]) -> Vec<u8> {
    let server: &[u8] = if s.is_server() { SERVER } else { b"" };
    let mac = mac_text(s);
    let ip = ip.to_string();
    let fields: [&[u8]; 5] = [
        ip.as_bytes(),
        name_or_unknown(s.computer()),
        server,
        name_or_unknown(s.user()),
        mac.as_bytes(),
    ];
    let mut out = fields.join(sep);
    out.push(b'\n');
    out
}

/// A line of /etc/hosts (-e) or lmhosts (-l).
pub fn hosts_line(ip: Ipv4Addr, s: &NodeStatus, lmhosts: bool) -> Vec<u8> {
    let mut out = format!("{ip}\t").into_bytes();
    out.extend_from_slice(name_or_unknown(s.computer()));
    if lmhosts {
        out.extend_from_slice(b"\t#PRE");
    }
    out.push(b'\n');
    out
}

fn kind(e: &NameEntry) -> &'static str {
    if e.is_group() { "GROUP" } else { "UNIQUE" }
}

/// The whole name table of a host (-v), with service names for -h.
pub fn verbose_block(ip: Ipv4Addr, s: &NodeStatus, human: bool) -> Vec<u8> {
    let mut out = format!("\nNetBIOS Name Table for Host {ip}:\n\n").into_bytes();
    pad(&mut out, b"Name", 17);
    pad(&mut out, b"Service", 17);
    pad(&mut out, b"Type", 17);
    out.push(b'\n');
    out.extend_from_slice(RULE_40.as_bytes());
    out.push(b'\n');
    for e in &s.names {
        pad(&mut out, e.raw(), 17);
        if human {
            out.extend_from_slice(services::describe(e).as_bytes());
        } else {
            pad(&mut out, format!("<{:02x}>", e.suffix).as_bytes(), 17);
            out.extend_from_slice(format!("{:>6}", kind(e)).as_bytes());
        }
        out.push(b'\n');
    }
    if let Some(mac) = s.mac {
        out.extend_from_slice(format!("\nAdapter address: {mac}\n").as_bytes());
    }
    out.extend_from_slice(RULE_40.as_bytes());
    out.push(b'\n');
    out
}

/// The name table with fields separated by `sep` (-v -s).
pub fn verbose_script(ip: Ipv4Addr, s: &NodeStatus, sep: &[u8], human: bool) -> Vec<u8> {
    let ip = ip.to_string();
    let mut out = Vec::new();
    for e in &s.names {
        let last = if human {
            services::describe(e)
        } else {
            format!("{:02x}{}", e.suffix, if e.is_group() { 'G' } else { 'U' })
        };
        out.extend_from_slice(&[ip.as_bytes(), e.raw(), last.as_bytes()].join(sep));
        out.push(b'\n');
    }
    if let Some(mac) = s.mac {
        let mac = mac.to_string();
        out.extend_from_slice(&[ip.as_bytes(), b"MAC", mac.as_bytes()].join(sep));
        out.push(b'\n');
    }
    out
}

/// Names of the statistics fields after the unit ID, with their sizes.
const STATS: &[(&str, usize)] = &[
    ("Version major", 1),
    ("Version minor", 1),
    ("Duration", 2),
    ("FRMRs Received", 2),
    ("FRMRs Transmitted", 2),
    ("IFrame Receive errors", 2),
    ("Transmit aborts", 2),
    ("Transmitted", 4),
    ("Received", 4),
    ("IFrame transmit errors", 2),
    ("No receive buffers", 2),
    ("tl timeouts", 2),
    ("ti timeouts", 2),
    ("Free NCBS", 2),
    ("NCBS", 2),
    ("Max NCBS", 2),
    ("No transmit buffers", 2),
    ("Max datagram", 2),
    ("Pending sessions", 2),
    ("Max sessions", 2),
    ("Packet sessions", 2),
];

fn field(out: &mut Vec<u8>, name: &str, value: u64, width: usize) {
    out.extend_from_slice(format!("{name}: 0x{value:0width$x} ({value})\n").as_bytes());
}

/// Every field of the reply (-d). Fields missing from a short reply are
/// left out.
pub fn dump(ip: Ipv4Addr, s: &NodeStatus) -> Vec<u8> {
    let mut out = format!("\nPacket dump for Host {ip}:\n\n").into_bytes();
    field(&mut out, "Transaction ID", s.trn_id.into(), 4);
    field(&mut out, "Flags", s.flags.into(), 4);
    field(&mut out, "Question count", s.qdcount.into(), 4);
    field(&mut out, "Answer count", s.ancount.into(), 4);
    field(&mut out, "Name service count", s.nscount.into(), 4);
    field(&mut out, "Additional record count", s.arcount.into(), 4);
    if s.rr_name.is_empty() && s.truncated {
        return out;
    }
    out.extend_from_slice(b"Question name:  ");
    out.extend_from_slice(&s.rr_name);
    out.push(b'\n');
    field(&mut out, "Question type", s.rr_type.into(), 4);
    field(&mut out, "Question class", s.rr_class.into(), 4);
    field(&mut out, "Time to live", s.ttl.into(), 8);
    field(&mut out, "Rdata length", s.rdlength.into(), 4);
    field(&mut out, "Number of names", s.num_names.into(), 2);
    out.extend_from_slice(b"Names received:\n");
    for e in &s.names {
        pad(&mut out, e.raw(), 18);
        out.extend_from_slice(
            format!("Service: 0x{:02x} Flags: 0x{:04x}\n", e.suffix, e.flags).as_bytes(),
        );
    }
    let Some(mac) = s.mac else {
        return out;
    };
    out.extend_from_slice(format!("Adapter address: {mac}\n").as_bytes());
    let mut rest = s.stats.as_slice();
    for (name, size) in STATS {
        let Some((v, tail)) = rest.split_at_checked(*size) else {
            break;
        };
        let value = v.iter().fold(0u64, |acc, b| acc << 8 | u64::from(*b));
        field(&mut out, name, value, size * 2);
        rest = tail;
    }
    out
}

fn name_json(e: &NameEntry) -> Value {
    json!({
        "name": e.text(),
        "suffix": format!("{:02x}", e.suffix),
        "group": e.is_group(),
        "service": services::describe(e),
        "flags": e.flags,
    })
}

/// One host of the JSON document.
pub fn host_json(ip: Ipv4Addr, s: &NodeStatus) -> Value {
    json!({
        "ip": ip.to_string(),
        "name": s.computer().map(NameEntry::text),
        "workgroup": s.workgroup().map(NameEntry::text),
        "user": s.user().map(NameEntry::text),
        "server": s.is_server(),
        "mac": s.mac.map(|m| m.to_string()),
        "names": s.names.iter().map(name_json).collect::<Vec<_>>(),
        "truncated": s.truncated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::parse_reply;
    use crate::packet::tests::{entry, reply};

    const IP: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 10);

    fn workstation() -> NodeStatus {
        parse_reply(&reply(
            0x00a2,
            &[
                entry(b"DESKTOP-01", 0x00, 0x0400),
                entry(b"WORKGROUP", 0x00, 0x8400),
                entry(b"DESKTOP-01", 0x20, 0x0400),
                entry(b"WORKGROUP", 0x1e, 0x8400),
                entry(b"JDOE", 0x03, 0x0400),
            ],
            [0x00, 0x00, 0x5e, 0x00, 0x53, 0x01],
            46,
        ))
        .unwrap()
    }

    fn truncated() -> NodeStatus {
        let p = reply(1, &[entry(b"X", 0, 0)], [0; 6], 0);
        parse_reply(&p[..57]).unwrap()
    }

    fn s(v: Vec<u8>) -> String {
        String::from_utf8(v).unwrap()
    }

    #[test]
    fn table() {
        assert_eq!(
            s(banner("192.0.2.0/24")),
            "Doing NBT name scan for addresses from 192.0.2.0/24\n\n"
        );
        assert_eq!(
            s(table_header()),
            format!(
                "IP address       NetBIOS Name     Server    User             MAC address      \n{}\n",
                "-".repeat(78)
            )
        );
        assert_eq!(
            s(table_row(IP, &workstation())),
            "192.0.2.10       DESKTOP-01       <server>  JDOE             00:00:5e:00:53:01\n"
        );
        assert_eq!(
            s(table_row(IP, &truncated())),
            "192.0.2.10       <unknown>                  <unknown>        \n"
        );
    }

    #[test]
    fn script_and_hosts() {
        assert_eq!(
            s(script_row(IP, &workstation(), b":")),
            "192.0.2.10:DESKTOP-01     :<server>:JDOE           :00:00:5e:00:53:01\n"
        );
        assert_eq!(
            s(script_row(IP, &truncated(), b"ab")),
            "192.0.2.10ab<unknown>abab<unknown>ab\n"
        );
        assert_eq!(
            s(hosts_line(IP, &workstation(), false)),
            "192.0.2.10\tDESKTOP-01     \n"
        );
        assert_eq!(
            s(hosts_line(IP, &truncated(), true)),
            "192.0.2.10\t<unknown>\t#PRE\n"
        );
    }

    #[test]
    fn verbose() {
        let want = "\nNetBIOS Name Table for Host 192.0.2.10:\n\n\
Name             Service          Type             \n\
----------------------------------------\n\
DESKTOP-01       <00>             UNIQUE\n\
WORKGROUP        <00>              GROUP\n\
DESKTOP-01       <20>             UNIQUE\n\
WORKGROUP        <1e>              GROUP\n\
JDOE             <03>             UNIQUE\n\
\nAdapter address: 00:00:5e:00:53:01\n\
----------------------------------------\n";
        assert_eq!(s(verbose_block(IP, &workstation(), false)), want);
        let human = s(verbose_block(IP, &workstation(), true));
        assert!(human.contains("DESKTOP-01       Workstation Service\n"));
        assert!(human.contains("WORKGROUP        Browser Service Elections\n"));
        let t = s(verbose_block(IP, &truncated(), false));
        assert!(t.ends_with(
            "----------------------------------------\n----------------------------------------\n"
        ));
        assert!(!t.contains("Adapter"));
    }

    #[test]
    fn verbose_script_lines() {
        assert_eq!(
            s(verbose_script(IP, &workstation(), b":", false)),
            "192.0.2.10:DESKTOP-01     :00U\n\
192.0.2.10:WORKGROUP      :00G\n\
192.0.2.10:DESKTOP-01     :20U\n\
192.0.2.10:WORKGROUP      :1eG\n\
192.0.2.10:JDOE           :03U\n\
192.0.2.10:MAC:00:00:5e:00:53:01\n"
        );
        let h = s(verbose_script(IP, &workstation(), b"|", true));
        assert!(h.starts_with("192.0.2.10|DESKTOP-01     |Workstation Service\n"));
        assert_eq!(verbose_script(IP, &truncated(), b":", false), b"");
    }

    #[test]
    fn packet_dump() {
        let d = s(dump(IP, &workstation()));
        assert!(d.starts_with("\nPacket dump for Host 192.0.2.10:\n\nTransaction ID: 0x00a2 (162)\nFlags: 0x8400 (33792)\n"));
        assert!(d.contains("Question name:  CKAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\n"));
        assert!(d.contains("Time to live: 0x00000000 (0)\n"));
        assert!(d.contains("Number of names: 0x05 (5)\nNames received:\n"));
        assert!(d.contains("WORKGROUP         Service: 0x00 Flags: 0x8400\n"));
        assert!(d.contains("Adapter address: 00:00:5e:00:53:01\nVersion major: 0x00 (0)\n"));
        assert!(d.ends_with("Packet sessions: 0x0000 (0)\n"));
        let t = s(dump(IP, &truncated()));
        assert!(t.contains("Number of names: 0x01 (1)\nNames received:\n"));
        assert!(!t.contains("Adapter"));
        let short = parse_reply(&[0, 1, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0]).unwrap();
        assert!(s(dump(IP, &short)).ends_with("Additional record count: 0x0000 (0)\n"));
    }

    #[test]
    fn json_host() {
        let j = host_json(IP, &workstation());
        assert_eq!(j["ip"], "192.0.2.10");
        assert_eq!(j["name"], "DESKTOP-01");
        assert_eq!(j["workgroup"], "WORKGROUP");
        assert_eq!(j["user"], "JDOE");
        assert_eq!(j["server"], true);
        assert_eq!(j["mac"], "00:00:5e:00:53:01");
        assert_eq!(j["names"][1]["suffix"], "00");
        assert_eq!(j["names"][1]["group"], true);
        assert_eq!(j["names"][3]["service"], "Browser Service Elections");
        assert_eq!(j["truncated"], false);
        let t = host_json(IP, &truncated());
        assert_eq!(t["name"], Value::Null);
        assert_eq!(t["mac"], Value::Null);
        assert_eq!(t["truncated"], true);
    }
}
