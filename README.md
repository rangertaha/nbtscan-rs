# nbtscan-rs

[![Build](https://github.com/rangertaha/nbtscan-rs/actions/workflows/release.yml/badge.svg)](https://github.com/rangertaha/nbtscan-rs/actions/workflows/release.yml) [![Coverage](https://img.shields.io/endpoint?url=https://rangertaha.github.io/nbtscan-rs/coverage.json)](https://rangertaha.github.io/nbtscan-rs/) [![Release](https://img.shields.io/github/v/release/rangertaha/nbtscan-rs)](https://github.com/rangertaha/nbtscan-rs/releases/latest) [![crates.io](https://img.shields.io/crates/v/nbtscan-rs.svg)](https://crates.io/crates/nbtscan-rs) [![Docs](https://img.shields.io/badge/docs-site-blue.svg)](https://rangertaha.github.io/nbtscan-rs/) [![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE) [![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange.svg)](https://www.rust-lang.org) [![Dependencies](https://deps.rs/repo/github/rangertaha/nbtscan-rs/status.svg)](https://deps.rs/repo/github/rangertaha/nbtscan-rs) [![Downloads](https://img.shields.io/github/downloads/rangertaha/nbtscan-rs/total)](https://github.com/rangertaha/nbtscan-rs/releases) [![Stars](https://img.shields.io/github/stars/rangertaha/nbtscan-rs)](https://github.com/rangertaha/nbtscan-rs/stargazers)

A Rust rewrite of nbtscan for Linux. Sends NetBIOS node status queries to a range of IPv4 addresses and lists the hosts that answer, with their NetBIOS name, logged in user and MAC address.

* Scans single addresses, CIDR blocks, ranges and broadcast addresses, or a file of targets
* Builds and parses the NetBIOS name service packets itself (RFC 1002), over a plain UDP socket
* The whole name table of each host, with service names for the suffixes
* nbtscan's options and output formats: the table, verbose name tables, script output with a separator, /etc/hosts and lmhosts lines, packet dumps
* JSON output
* Bandwidth limit, retransmits to hosts that didn't answer, and an early finish once every host has answered

Only scan networks you own or are allowed to scan. Scanning a network that isn't yours can break its rules or the law.

![nbtscan-rs 127.0.0.1-8](docs/images/usage.png)

## Requirements

* Linux
* [Rust](https://www.rust-lang.org/tools/install) 1.88 or newer to build it

nbtscan-rs needs no privileges. Only `-r`, which sends from UDP port 137, needs root or CAP_NET_BIND_SERVICE.

## Installation

From the [Releases](https://github.com/rangertaha/nbtscan-rs/releases) page, install the .deb or .rpm for x86_64 or aarch64. Both hold a static binary, so they install on any distribution release.

```bash
sudo apt install ./nbtscan-rs_0.1.0-1_amd64.deb      # or _arm64.deb
sudo dnf install ./nbtscan-rs-0.1.0-1.x86_64.rpm     # or .aarch64.rpm
```

The packages install the man page and bash, zsh and fish completions. There's also a static musl tarball for each architecture with the same files.

With cargo:

```bash
cargo install nbtscan-rs --locked
```

From source:

```bash
git clone https://github.com/rangertaha/nbtscan-rs
cd nbtscan-rs
make build          # target/release/nbtscan-rs
make deb rpm        # packages, needs cargo-deb and cargo-generate-rpm
```

## Usage

Give targets as addresses (`192.0.2.1`), CIDR blocks (`192.0.2.0/24`, network and broadcast included) or ranges (`192.0.2.25-137`, or `192.0.2.25-192.0.2.137`). `-f FILE` reads one target per line, or stdin with `-f -`. A broadcast address works too: every host that answers is listed.

The examples here were run against the fake NetBIOS name service that `scripts/compare.sh` starts in a network namespace (`tests/fakenbns.py`). It answers on 127.0.0.1 to 127.0.0.8: a Windows workstation, a Samba server, a host that doesn't answer, a truncated reply, an empty name table and a few odd ones.

```
$ nbtscan-rs 127.0.0.1-8
Doing NBT name scan for addresses from 127.0.0.1-8

IP address       NetBIOS Name     Server    User             MAC address
------------------------------------------------------------------------------
127.0.0.1        DESKTOP-01       <server>  JDOE             00:00:5e:00:53:01
127.0.0.2        FILES            <server>  FILES            00:00:00:00:00:00
127.0.0.4        <unknown>                  <unknown>
127.0.0.5        <unknown>                  <unknown>        00:00:5e:00:53:05
127.0.0.6        print-srv        <server>  ADMIN            00:00:5e:00:53:06
127.0.0.7        <unknown>        <server>  PC7              00:00:5e:00:53:07
127.0.0.8        PC8                        CAROL            00:00:5e:00:53:08
```

The name is the host's first unique name with suffix `<00>`, `<server>` means it runs the file server service (a unique `<20>` name), and the user is its last unique `<03>` name, as nbtscan picks them. Samba sends a MAC of all zeros. `-q` leaves out the banner and the column header.

`-v` prints the whole name table of each host, and `-h` with it names the services:

```
$ nbtscan-rs -v 127.0.0.2
Doing NBT name scan for addresses from 127.0.0.2


NetBIOS Name Table for Host 127.0.0.2:

Name             Service          Type
----------------------------------------
FILES            <00>             UNIQUE
FILES            <03>             UNIQUE
FILES            <20>             UNIQUE
^A^B__MSBROWSE__^B  <01>              GROUP
LAB              <00>              GROUP
LAB              <1d>             UNIQUE
LAB              <1e>              GROUP

Adapter address: 00:00:00:00:00:00
----------------------------------------

$ nbtscan-rs -v -h -q 127.0.0.1

NetBIOS Name Table for Host 127.0.0.1:

Name             Service          Type
----------------------------------------
DESKTOP-01       Workstation Service
WORKGROUP        Domain Name
DESKTOP-01       File Server Service
WORKGROUP        Browser Service Elections
JDOE             Messenger Service

Adapter address: 00:00:5e:00:53:01
----------------------------------------
```

Names are printed as the bytes received, like nbtscan, so the control characters in `__MSBROWSE__` reach the terminal (shown here as `^A^B`).

`-s SEP` drops the headers and separates the fields with SEP, for scripts. With `-v`, each name is one line ending in its suffix and U (unique) or G (group):

```
$ nbtscan-rs -s : 127.0.0.1-3
127.0.0.1:DESKTOP-01     :<server>:JDOE           :00:00:5e:00:53:01
127.0.0.2:FILES          :<server>:FILES          :00:00:00:00:00:00

$ nbtscan-rs -v -s : 127.0.0.1
127.0.0.1:DESKTOP-01     :00U
127.0.0.1:WORKGROUP      :00G
127.0.0.1:DESKTOP-01     :20U
127.0.0.1:WORKGROUP      :1eG
127.0.0.1:JDOE           :03U
127.0.0.1:MAC:00:00:5e:00:53:01
```

`-e` prints /etc/hosts lines and `-l` lmhosts lines (tab separated). `-d` prints every field of each reply.

```
$ nbtscan-rs -l 127.0.0.1-2
127.0.0.1	DESKTOP-01     	#PRE
127.0.0.2	FILES          	#PRE
```

Replies are printed as they arrive. After the last query nbtscan-rs waits `-t` ms for late replies (default 1000), or stops as soon as every target has answered. `-m N` sends N more queries to the hosts that haven't answered. `-b BPS` keeps the queries under BPS bits per second, counting the IPv4 and UDP headers (78 bytes a query). `-r` sends from port 137, which some old Windows hosts need. `--port` sends to another port than 137.

`--json` prints one JSON document when the scan is done, with every name of each host. The `format` field changes only if the layout changes in a way that breaks readers.

```
$ nbtscan-rs --json 127.0.0.1
{
  "format": 1,
  "version": "0.1.0",
  "hosts": [
    {
      "ip": "127.0.0.1",
      "name": "DESKTOP-01",
      "workgroup": "WORKGROUP",
      "user": "JDOE",
      "server": true,
      "mac": "00:00:5e:00:53:01",
      "names": [
        {
          "name": "DESKTOP-01",
          "suffix": "00",
          "group": false,
          "service": "Workstation Service",
          "flags": 1024
        },
        ...
      ],
      "truncated": false
    }
  ],
  "summary": {
    "scanned": 1,
    "responded": 1,
    "queries_sent": 1,
    "elapsed_s": 0.0
  }
}
```

Results go to stdout, warnings and errors to stderr. The exit code is 0 when the scan ran, 1 on errors and 2 on bad options or targets, like nbtscan.

## Compared with nbtscan

nbtscan-rs takes nbtscan 1.7.2's options with the same letters and meaning and prints the same lines, so scripts that read nbtscan's output work with it.

`scripts/compare.sh` (or `make compare`) runs nbtscan 1.7.2 and nbtscan-rs with the same arguments and compares stdout, stderr and exit codes. With its default target, 127.0.0.1, both run inside a throwaway network namespace (`unshare -rn`) against the fake responder, so nothing leaves the machine; `make compare HOST=192.0.2.10` scans a real host instead. Last run: 19 cases the same and 15 known differences, listed below. The full list of cases is in the [docs](https://rangertaha.github.io/nbtscan-rs/comparison.html).

The same scan with each tool:

![nbtscan 127.0.0.1-8](docs/images/compare-nbtscan.png)
![nbtscan-rs 127.0.0.1-8](docs/images/compare-nbtscan-rs.png)

Differences:

* Bad options and targets: nbtscan prints its message and the whole usage text on stdout. nbtscan-rs prints one line on stderr (`nbtscan-rs: bad is not an IP address or address range`, or clap's message for options). Both exit with 2.
* Other errors and warnings start with `nbtscan-rs:` and are worded differently, for example "can't open FILE" and "can't bind to UDP port 137".
* `-v` and `-d`: nbtscan prints "Incomplete packet, N bytes long." when a reply is shorter than it expects, and after the first such reply it prints it for every later host too. nbtscan-rs prints what it could read without a message (`--json` marks the host `"truncated": true`).
* `-d`: nbtscan prints the flags of each name with the two bytes swapped (`0x0084` for a group name); nbtscan-rs prints them as sent (`0x8400`).
* `-f` skips blank lines and lines starting with `#`, and takes ranges and CIDR blocks. nbtscan takes one address per line and warns about anything else. A bad line is reported with its line number and skipped.
* Several targets can be given on the command line, and `-f` can be used with them. nbtscan takes one.
* Ranges can also be written as `192.0.2.250-192.0.3.4`.
* The scan ends as soon as every target has answered, instead of always waiting out `-t`.
* `-b` counts the IPv4 and UDP headers in the bandwidth.
* `-V`, `--json` and `--port` are new. nbtscan has no `-V`.

## Documentation

* `nbtscan-rs --help` and `man nbtscan-rs` list every option.
* The [docs site](https://rangertaha.github.io/nbtscan-rs/) has the install notes, usage, the comparison with nbtscan and how the tests work.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). The end to end tests start a fake NetBIOS name service inside the test on loopback addresses, so `make test` needs no root and never sends a packet off the machine.

## TODO

* Test against real Windows and Samba hosts and busy networks (so far only the fake responders)
* Print the hosts found so far when the scan is stopped with Ctrl-C

## License

Copyright (C) 2026 Rangertaha

This program is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.

This program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for more details.

You should have received a copy of the GNU General Public License along with this program. If not, see <https://www.gnu.org/licenses/>. The full text is in [LICENSE](LICENSE).
