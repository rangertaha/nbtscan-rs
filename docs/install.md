# Install

## Requirements

* Linux
* [Rust](https://www.rust-lang.org/tools/install) 1.88 or newer to build it

nbtscan-rs needs no privileges. Only `-r`, which sends from UDP port 137, needs root or CAP_NET_BIND_SERVICE.

## Packages and builds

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
