# Contributing

Bug reports and pull requests are welcome. Please follow the
[Code of Conduct](CODE_OF_CONDUCT.md).

## Build and test

```bash
make build     # release build
make test      # unit, CLI and end to end tests
make e2e       # end to end tests only
make compare   # side by side with nbtscan, if it's installed
make lint      # clippy
make check     # fmt-check, clippy and tests
make cov       # line coverage, needs cargo-llvm-cov
make docs      # the docs site, needs mdbook
```

The end to end tests in `tests/e2e.rs` start a fake NetBIOS name service
inside the test, on 127.0.0.1 to 127.0.0.5 and a free port, and point the
binary at it with `--port`. Nothing leaves the machine and no root is needed.

`scripts/compare.sh` needs port 137, so with its default target it runs
nbtscan and nbtscan-rs inside a throwaway user and network namespace
(`unshare -rn`), where `tests/fakenbns.py` answers on 127.0.0.1 to 127.0.0.8.
It needs `unshare`, `ip` and `python3`. On Ubuntu 24.04 and newer,
unprivileged user namespaces have to be allowed first:

```bash
sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0
```

## Rules

* Run `make check` before you push. CI only runs on release tags.
* Keep pull requests small and about one thing.
* Add tests for new behavior. The packet parser must never panic: add a
  test for any malformed reply that once caused trouble.
* Tests only talk to the fake responders on loopback addresses, never to a
  real network. Use MACs from 00:00:5e:00:53:00/24 or locally administered
  ones, and addresses from the documentation ranges (192.0.2.0/24,
  198.51.100.0/24, 203.0.113.0/24) where an address is only parsed.
* Clean room: don't copy or translate code from nbtscan. Work from its man
  page, RFC 1001 and RFC 1002, and compare behavior by running both tools.

## Releases

1. Bump `version` in Cargo.toml and run `cargo build` to update Cargo.lock.
2. Move the `Unreleased` entries in CHANGELOG.md to a new version section.
3. Run `make check` and `make compare`.
4. Commit, then tag and push the tag:

```bash
git tag -a v0.2.0 -m "Release v0.2.0"
git push origin v0.2.0
```

The release workflow checks that the tag matches Cargo.toml, runs the CI
workflow (fmt, clippy, tests, cargo-deny), builds the .deb, .rpm and musl
tarball for x86_64 and aarch64, and publishes the GitHub Release with the
CHANGELOG section as notes, and the docs site with the coverage badge.
