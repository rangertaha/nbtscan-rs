# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-19

### Added

- NetBIOS node status (NBSTAT) queries over UDP, with the packets built and
  parsed by nbtscan-rs itself; truncated and malformed replies are handled
  without crashing
- Targets from arguments, CIDR blocks (network and broadcast included),
  last-octet and full start-end ranges, broadcast addresses, or a file or
  stdin (`-f`)
- nbtscan's options: `-v`, `-d`, `-e`, `-l`, `-t`, `-b`, `-r`, `-q`, `-s`,
  `-h`, `-m` and `-f`
- nbtscan's output: the table with name, server flag, user and MAC, the
  verbose name tables, service names with `-h`, script output with a
  separator, /etc/hosts and lmhosts lines, and packet dumps
- JSON output with `--json`, with the workgroup and every name of each host
- `--port` to send to another port than 137
- The scan ends as soon as every target has answered
- Man page and bash, zsh and fish completions
- Debian and RPM packages for x86_64 and aarch64 with a static musl binary
- Tests against a fake responder on loopback addresses, and a script that
  compares the output with nbtscan against a fake responder in a network
  namespace

[Unreleased]: https://github.com/rangertaha/nbtscan-rs/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/rangertaha/nbtscan-rs/releases/tag/v0.1.0
