//! NetBIOS name service packets (RFC 1002): the node status (NBSTAT) query
//! and the parser for its reply. Pure functions over byte slices, so the
//! parser can be fed anything a network can send without panicking.

use std::fmt;

/// The UDP port of the NetBIOS name service.
pub const PORT: u16 = 137;

/// Length of a node status query.
pub const QUERY_LEN: usize = 50;

/// RR type of a node status query and reply.
pub const TYPE_NBSTAT: u16 = 0x0021;

/// RR class IN.
pub const CLASS_IN: u16 = 0x0001;

/// Group name bit in a name entry's flags.
pub const FLAG_GROUP: u16 = 0x8000;

/// Length of one entry of the name table: 15 name bytes, the suffix, and
/// two bytes of flags.
const ENTRY_LEN: usize = 18;

/// Length of the header.
const HEADER_LEN: usize = 12;

/// A MAC address, printed as nbtscan does: lower case hex, colons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mac(pub [u8; 6]);

impl fmt::Display for Mac {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let m = self.0;
        write!(
            f,
            "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            m[0], m[1], m[2], m[3], m[4], m[5]
        )
    }
}

/// Encodes a 16 byte NetBIOS name in the first level encoding of RFC 1001
/// section 14.1: each half byte becomes a letter from 'A' to 'P'.
pub fn encode_name(name: &[u8; 16]) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (i, b) in name.iter().enumerate() {
        out[2 * i] = b'A' + (b >> 4);
        out[2 * i + 1] = b'A' + (b & 0x0f);
    }
    out
}

/// The node status query for the wildcard name "*", which every NetBIOS
/// node answers with its whole name table.
pub fn build_query(trn_id: u16) -> [u8; QUERY_LEN] {
    let mut q = [0u8; QUERY_LEN];
    q[0..2].copy_from_slice(&trn_id.to_be_bytes());
    // Flags 0: a query, opcode 0 (query), not recursive, not broadcast.
    q[4..6].copy_from_slice(&1u16.to_be_bytes()); // one question
    q[12] = 32;
    let mut star = [0u8; 16];
    star[0] = b'*';
    q[13..45].copy_from_slice(&encode_name(&star));
    // q[45] = 0: end of the name.
    q[46..48].copy_from_slice(&TYPE_NBSTAT.to_be_bytes());
    q[48..50].copy_from_slice(&CLASS_IN.to_be_bytes());
    q
}

/// One entry of a node's name table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameEntry {
    /// The 15 name bytes as received, space padded.
    pub name: [u8; 15],
    /// The 16th byte: the service type.
    pub suffix: u8,
    pub flags: u16,
}

impl NameEntry {
    pub fn is_group(&self) -> bool {
        self.flags & FLAG_GROUP != 0
    }

    /// The name bytes up to the first NUL, padding kept, as nbtscan prints
    /// them.
    pub fn raw(&self) -> &[u8] {
        let end = self.name.iter().position(|b| *b == 0).unwrap_or(15);
        &self.name[..end]
    }

    /// The name without its trailing padding, each byte mapped to the
    /// Unicode code point of the same value, so nothing is lost.
    pub fn text(&self) -> String {
        let raw = self.raw();
        let end = raw.iter().rposition(|b| *b != b' ').map_or(0, |i| i + 1);
        raw[..end].iter().map(|b| char::from(*b)).collect()
    }
}

/// Why a datagram isn't a usable node status reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// Shorter than the 12 byte header.
    Short(usize),
    /// A query, or a reply to another kind of request.
    NotResponse,
    /// A negative reply, with its RCODE.
    Negative(u8),
    /// A reply with no answer record.
    NoAnswer,
    /// An answer of another RR type.
    WrongType(u16),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Short(n) => write!(f, "packet too short ({n} bytes)"),
            ParseError::NotResponse => write!(f, "not a name service response"),
            ParseError::Negative(rcode) => write!(f, "negative response (rcode {rcode})"),
            ParseError::NoAnswer => write!(f, "no answer record"),
            ParseError::WrongType(t) => write!(f, "answer of type 0x{t:04x}, not NBSTAT"),
        }
    }
}

impl std::error::Error for ParseError {}

/// A node status reply. Everything after the header may be missing when the
/// datagram was cut short; `truncated` says so, and whatever was complete is
/// kept.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NodeStatus {
    pub trn_id: u16,
    pub flags: u16,
    pub qdcount: u16,
    pub ancount: u16,
    pub nscount: u16,
    pub arcount: u16,
    /// The answer's name as it was on the wire, without the length byte,
    /// e.g. "CKAAAA...".
    pub rr_name: Vec<u8>,
    pub rr_type: u16,
    pub rr_class: u16,
    pub ttl: u32,
    pub rdlength: u16,
    /// The number of names the node said it has.
    pub num_names: u8,
    /// The names that were complete in the datagram.
    pub names: Vec<NameEntry>,
    /// The unit ID from the statistics, the MAC address on Ethernet.
    pub mac: Option<Mac>,
    /// The rest of the statistics after the unit ID.
    pub stats: Vec<u8>,
    pub truncated: bool,
}

/// A cursor over a byte slice whose reads never go past the end.
struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let s = self.buf.get(self.pos..end)?;
        self.pos = end;
        Some(s)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|s| s[0])
    }

    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|s| u16::from_be_bytes([s[0], s[1]]))
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4)
            .map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn rest(&self) -> &'a [u8] {
        self.buf.get(self.pos..).unwrap_or_default()
    }
}

/// Parses a datagram as a node status reply.
pub fn parse_reply(buf: &[u8]) -> Result<NodeStatus, ParseError> {
    if buf.len() < HEADER_LEN {
        return Err(ParseError::Short(buf.len()));
    }
    let mut r = Reader { buf, pos: 0 };
    let mut s = NodeStatus {
        trn_id: r.u16().unwrap_or_default(),
        flags: r.u16().unwrap_or_default(),
        qdcount: r.u16().unwrap_or_default(),
        ancount: r.u16().unwrap_or_default(),
        nscount: r.u16().unwrap_or_default(),
        arcount: r.u16().unwrap_or_default(),
        ..NodeStatus::default()
    };
    let opcode = (s.flags >> 11) & 0x0f;
    if s.flags & 0x8000 == 0 || opcode != 0 {
        return Err(ParseError::NotResponse);
    }
    let rcode = (s.flags & 0x0f) as u8;
    if rcode != 0 {
        return Err(ParseError::Negative(rcode));
    }
    if s.ancount == 0 {
        return Err(ParseError::NoAnswer);
    }
    if parse_body(&mut r, &mut s).is_none() {
        s.truncated = true;
    }
    if s.rr_type != 0 && s.rr_type != TYPE_NBSTAT {
        return Err(ParseError::WrongType(s.rr_type));
    }
    Ok(s)
}

/// Reads the answer record into `s`. None when the datagram ends early.
fn parse_body(r: &mut Reader<'_>, s: &mut NodeStatus) -> Option<()> {
    s.rr_name = read_name(r)?;
    s.rr_type = r.u16()?;
    if s.rr_type != TYPE_NBSTAT {
        return Some(());
    }
    s.rr_class = r.u16()?;
    s.ttl = r.u32()?;
    s.rdlength = r.u16()?;
    // Read no further than RDLENGTH says, nor past the end of the datagram.
    let avail = r.rest();
    let rdata = &avail[..avail.len().min(usize::from(s.rdlength))];
    let short_rdata = rdata.len() < usize::from(s.rdlength);
    let mut d = Reader { buf: rdata, pos: 0 };
    s.num_names = d.u8()?;
    for _ in 0..s.num_names {
        let e = d.take(ENTRY_LEN)?;
        let mut name = [0u8; 15];
        name.copy_from_slice(&e[..15]);
        s.names.push(NameEntry {
            name,
            suffix: e[15],
            flags: u16::from_be_bytes([e[16], e[17]]),
        });
    }
    let mac = d.take(6)?;
    s.mac = Some(Mac(mac.try_into().ok()?));
    s.stats = d.rest().to_vec();
    if short_rdata {
        return None;
    }
    Some(())
}

/// Reads a domain style name: labels up to a zero length byte, or a
/// compression pointer. Returns the first label (the encoded NetBIOS name).
fn read_name(r: &mut Reader<'_>) -> Option<Vec<u8>> {
    let mut first: Option<Vec<u8>> = None;
    loop {
        let len = r.u8()?;
        if len == 0 {
            return Some(first.unwrap_or_default());
        }
        if len & 0xc0 == 0xc0 {
            r.u8()?;
            return Some(first.unwrap_or_default());
        }
        if len & 0xc0 != 0 {
            // Reserved label types; treat the name as unreadable.
            return None;
        }
        let label = r.take(usize::from(len))?;
        first.get_or_insert_with(|| label.to_vec());
    }
}

impl NodeStatus {
    /// The computer name: the first unique name with suffix 0x00.
    pub fn computer(&self) -> Option<&NameEntry> {
        self.names
            .iter()
            .find(|n| n.suffix == 0x00 && !n.is_group())
    }

    /// The logged in user: the last unique name with suffix 0x03, as
    /// nbtscan picks it.
    pub fn user(&self) -> Option<&NameEntry> {
        self.names
            .iter()
            .rev()
            .find(|n| n.suffix == 0x03 && !n.is_group())
    }

    /// Whether the node runs the file server service (unique 0x20).
    pub fn is_server(&self) -> bool {
        self.names.iter().any(|n| n.suffix == 0x20 && !n.is_group())
    }

    /// The workgroup or domain: the first group name with suffix 0x00.
    pub fn workgroup(&self) -> Option<&NameEntry> {
        self.names.iter().find(|n| n.suffix == 0x00 && n.is_group())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Decodes a first level encoded name. None if the length is wrong or a
    /// byte is outside 'A' to 'P'.
    fn decode_name(encoded: &[u8]) -> Option<[u8; 16]> {
        if encoded.len() != 32 {
            return None;
        }
        let mut out = [0u8; 16];
        for (i, pair) in encoded.as_chunks::<2>().0.iter().enumerate() {
            let hi = pair[0].checked_sub(b'A').filter(|n| *n < 16)?;
            let lo = pair[1].checked_sub(b'A').filter(|n| *n < 16)?;
            out[i] = hi << 4 | lo;
        }
        Some(out)
    }

    /// A name entry as it is on the wire.
    pub fn entry(name: &[u8], suffix: u8, flags: u16) -> Vec<u8> {
        let mut e = name.to_vec();
        e.resize(15, b' ');
        e.truncate(15);
        e.push(suffix);
        e.extend_from_slice(&flags.to_be_bytes());
        e
    }

    /// A whole reply with these entries, MAC and statistics length.
    pub fn reply(trn_id: u16, entries: &[Vec<u8>], mac: [u8; 6], stats: usize) -> Vec<u8> {
        let mut rdata = vec![entries.len() as u8];
        for e in entries {
            rdata.extend_from_slice(e);
        }
        rdata.extend_from_slice(&mac);
        rdata.extend(std::iter::repeat_n(0u8, stats));
        let mut p = trn_id.to_be_bytes().to_vec();
        p.extend_from_slice(&[0x84, 0x00, 0, 0, 0, 1, 0, 0, 0, 0]);
        p.push(32);
        p.extend_from_slice(b"CKAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
        p.push(0);
        p.extend_from_slice(&[0x00, 0x21, 0x00, 0x01, 0, 0, 0, 0]);
        p.extend_from_slice(&(rdata.len() as u16).to_be_bytes());
        p.extend_from_slice(&rdata);
        p
    }

    fn workstation() -> Vec<u8> {
        reply(
            0x1234,
            &[
                entry(b"DESKTOP-01", 0x00, 0x0400),
                entry(b"WORKGROUP", 0x00, 0x8400),
                entry(b"DESKTOP-01", 0x20, 0x0400),
                entry(b"WORKGROUP", 0x1e, 0x8400),
                entry(b"JDOE", 0x03, 0x0400),
            ],
            [0x00, 0x00, 0x5e, 0x00, 0x53, 0x01],
            46,
        )
    }

    #[test]
    fn query_bytes() {
        let q = build_query(0xbeef);
        let mut want = vec![0xbe, 0xef, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0x20];
        want.extend_from_slice(b"CKAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
        want.extend_from_slice(&[0, 0, 0x21, 0, 1]);
        assert_eq!(q.to_vec(), want);
    }

    #[test]
    fn name_encoding_round_trips() {
        let mut n = [b' '; 16];
        n[..6].copy_from_slice(b"FRED  ");
        n[15] = 0x20;
        let e = encode_name(&n);
        assert_eq!(&e[..8], b"EGFCEFEE");
        assert_eq!(decode_name(&e), Some(n));
        for b in 0..=255u8 {
            let n = [b; 16];
            assert_eq!(decode_name(&encode_name(&n)), Some(n));
        }
        assert_eq!(decode_name(b"CK"), None);
        assert_eq!(decode_name(&[b'Z'; 32]), None);
        assert_eq!(decode_name(&[b'@'; 32]), None);
    }

    #[test]
    fn parses_a_workstation() {
        let s = parse_reply(&workstation()).unwrap();
        assert!(!s.truncated);
        assert_eq!(s.trn_id, 0x1234);
        assert_eq!(s.flags, 0x8400);
        assert_eq!(s.ancount, 1);
        assert_eq!(s.rr_name, b"CKAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
        assert_eq!(s.rr_type, TYPE_NBSTAT);
        assert_eq!(s.rdlength, 1 + 5 * 18 + 6 + 46);
        assert_eq!(s.num_names, 5);
        assert_eq!(s.names.len(), 5);
        assert_eq!(s.names[0].raw(), b"DESKTOP-01     ");
        assert_eq!(s.names[0].text(), "DESKTOP-01");
        assert!(s.names[1].is_group());
        assert_eq!(s.mac.unwrap().to_string(), "00:00:5e:00:53:01");
        assert_eq!(s.stats.len(), 46);
        assert_eq!(s.computer().unwrap().text(), "DESKTOP-01");
        assert_eq!(s.user().unwrap().text(), "JDOE");
        assert_eq!(s.workgroup().unwrap().text(), "WORKGROUP");
        assert!(s.is_server());
    }

    #[test]
    fn picks_names_like_nbtscan() {
        let s = parse_reply(&reply(
            1,
            &[
                entry(b"ONLYGROUP", 0x00, 0x8400),
                entry(b"BOB", 0x03, 0x0400),
                entry(b"GRP", 0x03, 0x8400),
                entry(b"PC7", 0x03, 0x0400),
                entry(b"SRV", 0x20, 0x8400),
            ],
            [0; 6],
            0,
        ))
        .unwrap();
        assert_eq!(s.computer(), None);
        assert_eq!(s.user().unwrap().text(), "PC7");
        assert!(!s.is_server());
        assert_eq!(s.workgroup().unwrap().text(), "ONLYGROUP");
    }

    #[test]
    fn names_with_nul_and_high_bytes() {
        let s = parse_reply(&reply(
            1,
            &[
                entry(b"NUL\0NAME", 0x42, 0),
                entry(b"ODD\xe9NAME\x7f", 0, 0),
            ],
            [0; 6],
            0,
        ))
        .unwrap();
        assert_eq!(s.names[0].raw(), b"NUL");
        assert_eq!(s.names[1].raw(), b"ODD\xe9NAME\x7f      ");
        assert_eq!(s.names[1].text(), "ODD\u{e9}NAME\u{7f}");
    }

    #[test]
    fn every_truncation_is_handled() {
        let full = workstation();
        for len in 0..full.len() {
            match parse_reply(&full[..len]) {
                Err(ParseError::Short(n)) => assert!(len < 12 && n == len),
                Ok(s) => {
                    assert!(len >= 12);
                    assert!(s.truncated, "{len} bytes");
                    assert!(s.names.len() <= 5);
                    if s.mac.is_some() {
                        assert_eq!(s.names.len(), 5);
                    }
                }
                Err(e) => panic!("{len} bytes: {e}"),
            }
        }
        let s = parse_reply(&full[..full.len() - 46]).unwrap();
        assert!(s.truncated);
        assert!(s.mac.is_some());
        assert!(s.stats.is_empty());
    }

    #[test]
    fn rdlength_bounds_the_names() {
        let mut p = workstation();
        // RDLENGTH says only one name fits.
        let at = 12 + 34 + 8;
        p[at..at + 2].copy_from_slice(&19u16.to_be_bytes());
        let s = parse_reply(&p).unwrap();
        assert_eq!(s.names.len(), 1);
        assert_eq!(s.mac, None);
        assert!(s.truncated);
    }

    #[test]
    fn rejects_what_isnt_a_reply() {
        let mut q = build_query(7).to_vec();
        assert_eq!(parse_reply(&q), Err(ParseError::NotResponse));
        q[2] = 0x84;
        q[3] = 0x03;
        assert_eq!(parse_reply(&q), Err(ParseError::Negative(3)));
        // Opcode 5 (registration) with the response bit.
        let mut p = workstation();
        p[2] = 0x80 | 5 << 3;
        assert_eq!(parse_reply(&p), Err(ParseError::NotResponse));
        let mut p = workstation();
        p[7] = 0;
        assert_eq!(parse_reply(&p), Err(ParseError::NoAnswer));
        let mut p = workstation();
        p[12 + 34 + 1] = 0x20; // NB instead of NBSTAT
        assert_eq!(parse_reply(&p), Err(ParseError::WrongType(0x0020)));
    }

    #[test]
    fn compressed_and_odd_names() {
        // A pointer in place of the answer name.
        let mut p = vec![0, 1, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0xc0, 0x0c];
        p.extend_from_slice(&[0, 0x21, 0, 1, 0, 0, 0, 0, 0, 7, 0]);
        p.extend_from_slice(&[2, 0, 0, 0, 0, 0]);
        let s = parse_reply(&p).unwrap();
        assert!(s.rr_name.is_empty());
        assert_eq!(s.num_names, 0);
        assert_eq!(s.mac.unwrap().to_string(), "02:00:00:00:00:00");
        assert!(!s.truncated);
        // A reserved label type.
        let mut p = vec![0, 1, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0x40];
        p.extend_from_slice(&[0; 20]);
        let s = parse_reply(&p).unwrap();
        assert!(s.truncated);
        // Two labels (a scope id): the first one is kept.
        let mut p = vec![
            0, 1, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0, 2, b'A', b'B', 1, b'C', 0,
        ];
        p.extend_from_slice(&[0, 0x21, 0, 1, 0, 0, 0, 0, 0, 1, 0]);
        let s = parse_reply(&p).unwrap();
        assert_eq!(s.rr_name, b"AB");
        assert_eq!(s.mac, None);
    }

    #[test]
    fn garbage_never_panics() {
        // A small xorshift generator, so the test is repeatable.
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let base = workstation();
        for _ in 0..20_000 {
            let len = (next() % 300) as usize;
            let mut buf: Vec<u8> = (0..len).map(|_| next() as u8).collect();
            if next() % 2 == 0 && len > 7 {
                buf[2] = 0x84;
                buf[3] = 0;
                buf[6] = 0;
                buf[7] = 1;
            }
            let _ = parse_reply(&buf);
            // And the real reply with a few bytes flipped.
            let mut p = base.clone();
            for _ in 0..3 {
                let i = (next() as usize) % p.len();
                p[i] = next() as u8;
            }
            let _ = parse_reply(&p);
        }
        // A name count that claims more than there is.
        let mut p = workstation();
        p[12 + 34 + 10] = 255;
        let s = parse_reply(&p).unwrap();
        assert!(s.truncated);
        assert!(s.names.len() < 255);
    }
}
