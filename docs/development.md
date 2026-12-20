# Development

```bash
make build        # release build
make test         # unit, CLI and end to end tests
make check        # fmt, clippy and the tests
make e2e          # the end to end tests only
make compare      # comparison with nbtscan, if it's installed
make cov          # line coverage with cargo-llvm-cov
make assets       # man page and completions in target/dist
make deb rpm      # packages
make docs         # this site, in target/book
```

## Layout

| File | What it does |
|---|---|
| `src/packet.rs` | Builds the node status query and parses replies, as pure functions over byte slices |
| `src/services.rs` | Service names for the suffixes (`-h`) |
| `src/targets.rs` | Addresses, CIDR blocks, ranges and target files |
| `src/scan.rs` | The UDP loop: sends, paces, reads replies and waits for late ones |
| `src/output.rs` | Every output format, built as bytes since names are printed as received |
| `src/cli.rs` | The options |

## Tests

Nothing in the tests sends a packet off the machine.

* The unit tests check the query against fixed bytes, the parser against good replies, every truncation of one, a lying name count or RDLENGTH, compressed and reserved names, and 40000 random or corrupted datagrams, and every output format line by line.
* `tests/cli.rs` runs the binary with arguments that stop before a query is sent: help, version, the man page, completions, bad targets and options.
* `tests/e2e.rs` starts a fake NetBIOS name service in the test on 127.0.0.1 to 127.0.0.5 (Linux answers on all of 127.0.0.0/8), on a free port, and scans it with `--port`. One host never answers, one sends a truncated reply, and one only answers the second query, for `-m`.

## The fake responder for the comparison

nbtscan always sends to port 137, so `scripts/compare.sh` runs both tools inside a new user and network namespace (`unshare -rn`), where port 137 can be bound without root and only the namespace's loopback exists. `tests/fakenbns.py` answers there:

| Address | Host |
|---|---|
| 127.0.0.1 | a Windows workstation, DESKTOP-01 in WORKGROUP, user JDOE |
| 127.0.0.2 | a Samba server, FILES in LAB, master browser, MAC 00:00:00:00:00:00 |
| 127.0.0.3 | no answer |
| 127.0.0.4 | a truncated reply |
| 127.0.0.5 | an empty name table |
| 127.0.0.6 | a lower case name, a name with bytes 0xe9 and 0x7f, IIS style suffixes |
| 127.0.0.7 | no unique `<00>` name, two `<03>` names, a name cut by a NUL byte |
| 127.0.0.8 | two `<03>` names, the computer's first |

To try it by hand:

```bash
make build
unshare -rn sh -c 'ip link set lo up; python3 tests/fakenbns.py & sleep 0.5; target/release/nbtscan-rs -v 127.0.0.1-8; kill $!'
```

## Releases

Releases are built by GitHub Actions when a `vX.Y.Z` tag is pushed. The tag has to match the version in Cargo.toml, and the release notes come from that version's section in CHANGELOG.md. The release workflow calls the CI workflow first, so nothing is published unless fmt, clippy, the tests and cargo-deny pass. The same run measures line coverage and publishes `coverage.json` with this site for the coverage badge.

See [CONTRIBUTING.md](https://github.com/rangertaha/nbtscan-rs/blob/main/CONTRIBUTING.md) for the rest.
