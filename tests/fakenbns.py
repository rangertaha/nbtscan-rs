#!/usr/bin/env python3
"""A fake NetBIOS name service for scripts/compare.sh.

Answers NBSTAT (node status) queries on UDP port 137 of a few loopback
addresses, each with a different name table. Port 137 needs root, so
compare.sh runs it inside a throwaway user and network namespace
(unshare -rn), where only the namespace's own loopback exists.

  127.0.0.1  a Windows workstation with a logged in user
  127.0.0.2  a Samba file server, master browser, MAC 00-00-00-00-00-00
  127.0.0.3  no answer
  127.0.0.4  a truncated reply
  127.0.0.5  a reply with an empty name table
  127.0.0.6  a server with a lower case name and odd bytes in another
  127.0.0.7  no unique <00> name, two <03> names, a name cut by a NUL byte
  127.0.0.8  a workstation with two <03> names, the computer's first
"""

import select
import socket
import struct
import sys

GROUP = 0x8000
ACTIVE = 0x0400


def entry(name, suffix, flags=ACTIVE):
    raw = name if isinstance(name, bytes) else name.encode()
    return raw.ljust(15, b" ")[:15] + bytes([suffix]) + struct.pack(">H", flags)


HOSTS = {
    "127.0.0.1": (
        [
            entry("DESKTOP-01", 0x00),
            entry("WORKGROUP", 0x00, GROUP | ACTIVE),
            entry("DESKTOP-01", 0x20),
            entry("WORKGROUP", 0x1E, GROUP | ACTIVE),
            entry("JDOE", 0x03),
        ],
        bytes.fromhex("00005e005301"),
    ),
    "127.0.0.2": (
        [
            entry("FILES", 0x00),
            entry("FILES", 0x03),
            entry("FILES", 0x20),
            entry(b"\x01\x02__MSBROWSE__\x02", 0x01, GROUP | ACTIVE),
            entry("LAB", 0x00, GROUP | ACTIVE),
            entry("LAB", 0x1D),
            entry("LAB", 0x1E, GROUP | ACTIVE),
        ],
        bytes(6),
    ),
    "127.0.0.4": None,
    "127.0.0.5": ([], bytes.fromhex("00005e005305")),
    "127.0.0.6": (
        [
            entry("print-srv", 0x00),
            entry("PRINT-SRV", 0x20),
            entry(b"ODD\xe9NAME\x7f", 0x00),
            entry("CORP", 0x1C, GROUP | ACTIVE),
            entry("CORP", 0x1B),
            entry("ADMIN", 0x03),
            entry("PRINT-SRV", 0xBF),
        ],
        bytes.fromhex("00005e005306"),
    ),
    "127.0.0.7": (
        [
            entry("ONLYGROUP", 0x00, GROUP | ACTIVE),
            entry("BOB", 0x03),
            entry("PC7", 0x03),
            entry("PC7", 0x20),
            entry(b"NUL\x00NAME", 0x42),
            entry("LAB", 0x1C, GROUP | ACTIVE),
        ],
        bytes.fromhex("00005e005307"),
    ),
    "127.0.0.8": (
        [
            entry("PC8", 0x00),
            entry("PC8", 0x03),
            entry("CAROL", 0x03),
        ],
        bytes.fromhex("00005e005308"),
    ),
}

# The encoded wildcard name "*", as in every NBSTAT query.
STAR = b"\x20" + b"CK" + b"AA" * 15 + b"\x00"


def reply(query, table):
    trn = query[:2]
    header = trn + struct.pack(">HHHHH", 0x8400, 0, 1, 0, 0)
    if table is None:
        return (header + STAR + struct.pack(">HHIH", 0x21, 1, 0, 200) + b"\x05")[:60]
    names, mac = table
    stats = mac + bytes(58)
    rdata = bytes([len(names)]) + b"".join(names) + stats
    return header + STAR + struct.pack(">HHIH", 0x21, 1, 0, len(rdata)) + rdata


def main():
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 137
    socks = {}
    for addr in [*HOSTS, "127.0.0.3"]:
        s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        s.bind((addr, port))
        socks[s] = addr
    print("ready", flush=True)
    while True:
        ready, _, _ = select.select(list(socks), [], [])
        for s in ready:
            query, peer = s.recvfrom(1024)
            addr = socks[s]
            if addr not in HOSTS or len(query) < 50 or query[2] & 0x80:
                continue
            s.sendto(reply(query, HOSTS[addr]), peer)


if __name__ == "__main__":
    main()
