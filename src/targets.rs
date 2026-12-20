//! Target parsing: single addresses, CIDR blocks and ranges, as nbtscan
//! takes them, plus full start-end ranges.

use std::io::BufRead;
use std::net::Ipv4Addr;

/// An inclusive range of IPv4 addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub start: u32,
    pub end: u32,
}

impl Range {
    pub fn len(&self) -> u64 {
        u64::from(self.end - self.start) + 1
    }

    pub fn iter(&self) -> impl Iterator<Item = Ipv4Addr> + use<> {
        (self.start..=self.end).map(Ipv4Addr::from)
    }
}

/// Parses one target: `192.0.2.1`, `192.0.2.0/24` (every address of the
/// block, network and broadcast included), `192.0.2.10-20` (last octet) or
/// `192.0.2.10-192.0.2.20`.
pub fn parse(spec: &str) -> Option<Range> {
    let spec = spec.trim();
    if let Some((addr, bits)) = spec.split_once('/') {
        let addr: Ipv4Addr = addr.parse().ok()?;
        if bits.is_empty() || !bits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let bits: u32 = bits.parse().ok().filter(|b| *b <= 32)?;
        let mask = u32::MAX.checked_shl(32 - bits).unwrap_or(0);
        let start = u32::from(addr) & mask;
        return Some(Range {
            start,
            end: start | !mask,
        });
    }
    if let Some((from, to)) = spec.split_once('-') {
        let start: Ipv4Addr = from.parse().ok()?;
        let end = if to.contains('.') {
            to.parse::<Ipv4Addr>().ok()?
        } else {
            if to.is_empty() || !to.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let last: u8 = to.parse().ok()?;
            let o = start.octets();
            Ipv4Addr::new(o[0], o[1], o[2], last)
        };
        let (start, end) = (u32::from(start), u32::from(end));
        return (start <= end).then_some(Range { start, end });
    }
    let a: Ipv4Addr = spec.parse().ok()?;
    Some(Range {
        start: a.into(),
        end: a.into(),
    })
}

/// A line of a target file that isn't blank or a comment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub number: usize,
    pub text: String,
}

/// Reads a target file: one target per line, blank lines and lines starting
/// with `#` skipped.
pub fn read_list(r: impl BufRead) -> std::io::Result<Vec<Line>> {
    let mut out = Vec::new();
    for (i, line) in r.lines().enumerate() {
        let line = line?;
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        out.push(Line {
            number: i + 1,
            text: t.to_string(),
        });
    }
    Ok(out)
}

/// The number of addresses in all the ranges.
pub fn count(ranges: &[Range]) -> u64 {
    ranges.iter().map(Range::len).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(a: &str, b: &str) -> Option<Range> {
        Some(Range {
            start: a.parse::<Ipv4Addr>().unwrap().into(),
            end: b.parse::<Ipv4Addr>().unwrap().into(),
        })
    }

    #[test]
    fn single_addresses() {
        assert_eq!(parse("192.0.2.1"), r("192.0.2.1", "192.0.2.1"));
        assert_eq!(parse(" 192.0.2.1 "), r("192.0.2.1", "192.0.2.1"));
        assert_eq!(parse("192.0.2"), None);
        assert_eq!(parse("192.0.2.256"), None);
        assert_eq!(parse("localhost"), None);
        assert_eq!(parse(""), None);
    }

    #[test]
    fn cidr_blocks() {
        assert_eq!(parse("192.0.2.0/24"), r("192.0.2.0", "192.0.2.255"));
        assert_eq!(parse("192.0.2.77/30"), r("192.0.2.76", "192.0.2.79"));
        assert_eq!(parse("192.0.2.7/32"), r("192.0.2.7", "192.0.2.7"));
        assert_eq!(parse("10.1.2.3/0"), r("0.0.0.0", "255.255.255.255"));
        assert_eq!(parse("0.0.0.0/0").unwrap().len(), 1 << 32);
        assert_eq!(parse("192.0.2.0/33"), None);
        assert_eq!(parse("192.0.2.0/"), None);
        assert_eq!(parse("192.0.2.0/+8"), None);
        assert_eq!(parse("192.0.2.0/x"), None);
    }

    #[test]
    fn ranges() {
        assert_eq!(parse("192.0.2.25-137"), r("192.0.2.25", "192.0.2.137"));
        assert_eq!(parse("192.0.2.5-5"), r("192.0.2.5", "192.0.2.5"));
        assert_eq!(
            parse("192.0.2.250-192.0.3.4"),
            r("192.0.2.250", "192.0.3.4")
        );
        assert_eq!(parse("192.0.2.250-3"), None);
        assert_eq!(parse("192.0.2.1-300"), None);
        assert_eq!(parse("192.0.2.1-"), None);
        assert_eq!(parse("192.0.2.1-+5"), None);
        assert_eq!(parse("192.0.2.9-192.0.2.1"), None);
    }

    #[test]
    fn iterates_in_order() {
        let got: Vec<_> = parse("192.0.2.254-192.0.3.1").unwrap().iter().collect();
        assert_eq!(got.len(), 4);
        assert_eq!(got[0], Ipv4Addr::new(192, 0, 2, 254));
        assert_eq!(got[3], Ipv4Addr::new(192, 0, 3, 1));
        let top: Vec<_> = parse("255.255.255.254/31").unwrap().iter().collect();
        assert_eq!(top.len(), 2);
        assert_eq!(
            count(&[parse("192.0.2.0/24").unwrap(), parse("192.0.2.1").unwrap()]),
            257
        );
    }

    #[test]
    fn target_files() {
        let text = "# hosts\n192.0.2.1\n\n  192.0.2.8/30  \nnot an address\n";
        let lines = read_list(text.as_bytes()).unwrap();
        assert_eq!(
            lines,
            vec![
                Line {
                    number: 2,
                    text: "192.0.2.1".into()
                },
                Line {
                    number: 4,
                    text: "192.0.2.8/30".into()
                },
                Line {
                    number: 5,
                    text: "not an address".into()
                },
            ]
        );
    }
}
