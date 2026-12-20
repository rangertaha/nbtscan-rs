//! Human readable names for NetBIOS name suffixes, for -h.

use crate::packet::NameEntry;

/// Suffixes of unique names.
const UNIQUE: &[(u8, &str)] = &[
    (0x00, "Workstation Service"),
    (0x01, "Messenger Service"),
    (0x03, "Messenger Service"),
    (0x06, "RAS Server Service"),
    (0x1b, "Domain Master Browser"),
    (0x1d, "Master Browser"),
    (0x1f, "NetDDE Service"),
    (0x20, "File Server Service"),
    (0x21, "RAS Client Service"),
    (0x22, "Microsoft Exchange Interchange(MSMail Connector)"),
    (0x23, "Microsoft Exchange Store"),
    (0x24, "Microsoft Exchange Directory"),
    (0x2b, "Lotus Notes Server Service"),
    (0x30, "Modem Sharing Server Service"),
    (0x31, "Modem Sharing Client Service"),
    (0x43, "SMS Clients Remote Control"),
    (0x44, "SMS Administrators Remote Control Tool"),
    (0x45, "SMS Clients Remote Chat"),
    (0x46, "SMS Clients Remote Transfer"),
    (0x4c, "DEC Pathworks TCPIP service on Windows NT"),
    (0x52, "DEC Pathworks TCPIP service on Windows NT"),
    (0x6a, "Microsoft Exchange IMC"),
    (0x87, "Microsoft Exchange MTA"),
    (0xbe, "Network Monitor Agent"),
    (0xbf, "Network Monitor Application"),
];

/// Suffixes of group names.
const GROUP: &[(u8, &str)] = &[
    (0x00, "Domain Name"),
    (0x1c, "Domain Controllers"),
    (0x1e, "Browser Service Elections"),
];

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// The service a name stands for, or "Unknown service (code N)".
pub fn describe(e: &NameEntry) -> String {
    let group = e.is_group();
    let raw = e.raw();
    let special = match (e.suffix, group) {
        (0x01, true) if contains(raw, b"__MSBROWSE__") => Some("Master Browser"),
        (0x1c, true) if raw.starts_with(b"INet~Services") => Some("IIS"),
        (0x00, false) if raw.starts_with(b"IS~") => Some("IIS"),
        _ => None,
    };
    let table = if group { GROUP } else { UNIQUE };
    special
        .or_else(|| {
            table
                .iter()
                .find(|(s, _)| *s == e.suffix)
                .map(|(_, name)| *name)
        })
        .map_or_else(
            || format!("Unknown service (code {:x})", e.suffix),
            str::to_string,
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(name: &[u8], suffix: u8, group: bool) -> NameEntry {
        let mut n = [b' '; 15];
        n[..name.len()].copy_from_slice(name);
        NameEntry {
            name: n,
            suffix,
            flags: if group { 0x8400 } else { 0x0400 },
        }
    }

    #[test]
    fn known_services() {
        assert_eq!(describe(&e(b"PC", 0x00, false)), "Workstation Service");
        assert_eq!(describe(&e(b"LAB", 0x00, true)), "Domain Name");
        assert_eq!(describe(&e(b"LAB", 0x1c, true)), "Domain Controllers");
        assert_eq!(describe(&e(b"LAB", 0x1d, false)), "Master Browser");
        assert_eq!(
            describe(&e(b"PC", 0xbf, false)),
            "Network Monitor Application"
        );
        assert_eq!(
            describe(&e(b"\x01\x02__MSBROWSE__\x02", 0x01, true)),
            "Master Browser"
        );
        assert_eq!(describe(&e(b"__MSBROWSE__", 0x01, true)), "Master Browser");
        assert_eq!(describe(&e(b"INet~Services", 0x1c, true)), "IIS");
        assert_eq!(describe(&e(b"IS~PC", 0x00, false)), "IIS");
    }

    #[test]
    fn unknown_services() {
        assert_eq!(
            describe(&e(b"PC", 0x42, false)),
            "Unknown service (code 42)"
        );
        assert_eq!(describe(&e(b"PC", 0x02, false)), "Unknown service (code 2)");
        assert_eq!(describe(&e(b"G", 0x01, true)), "Unknown service (code 1)");
        assert_eq!(describe(&e(b"G", 0x03, true)), "Unknown service (code 3)");
        assert_eq!(describe(&e(b"G", 0x1b, true)), "Unknown service (code 1b)");
        assert_eq!(
            describe(&e(b"PC", 0x1c, false)),
            "Unknown service (code 1c)"
        );
    }
}
