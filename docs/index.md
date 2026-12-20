# nbtscan-rs

[![Build](https://github.com/rangertaha/nbtscan-rs/actions/workflows/release.yml/badge.svg)](https://github.com/rangertaha/nbtscan-rs/actions/workflows/release.yml) [![Coverage](https://img.shields.io/endpoint?url=https://rangertaha.github.io/nbtscan-rs/coverage.json)](https://rangertaha.github.io/nbtscan-rs/) [![Release](https://img.shields.io/github/v/release/rangertaha/nbtscan-rs)](https://github.com/rangertaha/nbtscan-rs/releases/latest) [![crates.io](https://img.shields.io/crates/v/nbtscan-rs.svg)](https://crates.io/crates/nbtscan-rs) [![Docs](https://img.shields.io/badge/docs-site-blue.svg)](https://rangertaha.github.io/nbtscan-rs/) [![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](https://github.com/rangertaha/nbtscan-rs/blob/main/LICENSE) [![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange.svg)](https://www.rust-lang.org) [![Dependencies](https://deps.rs/repo/github/rangertaha/nbtscan-rs/status.svg)](https://deps.rs/repo/github/rangertaha/nbtscan-rs) [![Downloads](https://img.shields.io/github/downloads/rangertaha/nbtscan-rs/total)](https://github.com/rangertaha/nbtscan-rs/releases) [![Stars](https://img.shields.io/github/stars/rangertaha/nbtscan-rs)](https://github.com/rangertaha/nbtscan-rs/stargazers)

A Rust rewrite of nbtscan for Linux. Sends NetBIOS node status queries to a range of IPv4 addresses and lists the hosts that answer, with their NetBIOS name, logged in user and MAC address.

* Scans single addresses, CIDR blocks, ranges and broadcast addresses, or a file of targets
* Builds and parses the NetBIOS name service packets itself (RFC 1002), over a plain UDP socket
* The whole name table of each host, with service names for the suffixes
* nbtscan's options and output formats: the table, verbose name tables, script output with a separator, /etc/hosts and lmhosts lines, packet dumps
* JSON output
* Bandwidth limit, retransmits to hosts that didn't answer, and an early finish once every host has answered

Only scan networks you own or are allowed to scan. Scanning a network that isn't yours can break its rules or the law.

![nbtscan-rs 127.0.0.1-8](images/usage.png)

Source, issues and releases: <https://github.com/rangertaha/nbtscan-rs>
