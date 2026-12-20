# Compared with nbtscan

nbtscan-rs takes nbtscan 1.7.2's options with the same letters and meaning and prints the same lines, so scripts that read nbtscan's output work with it.

`scripts/compare.sh` (or `make compare`) runs nbtscan 1.7.2 and nbtscan-rs with the same arguments and compares stdout, stderr and exit codes. With its default target, 127.0.0.1, both run inside a throwaway network namespace (`unshare -rn`) against the fake responder, so nothing leaves the machine; `make compare HOST=192.0.2.10` scans a real host instead. Last run: 19 cases the same and 15 known differences, listed below. The full list of cases is [below](#all-cases).

The same scan with each tool:

![nbtscan 127.0.0.1-8](images/compare-nbtscan.png)
![nbtscan-rs 127.0.0.1-8](images/compare-nbtscan-rs.png)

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

## All cases

The last run of `scripts/compare.sh` against nbtscan 1.7.2 with the fake responder (19 same, 15 known differences, 0 unexpected differences). `hosts` is a file with two addresses, `hosts-comments` adds a comment, a blank line and a range, and `nonexistent` doesn't exist.

| Result | Arguments (both tools) |
|---|---|
| same | `127.0.0.1` |
| same | `-t 300 127.0.0.1-8` |
| differs (known) | `-t 300 -v 127.0.0.1-8` |
| differs (known) | `-t 300 -v -h 127.0.0.1-8` |
| same | `-t 300 -s : 127.0.0.1-8` |
| same | `-t 300 -s ab 127.0.0.1-8` |
| same | `-t 300 -v -s : 127.0.0.1-8` |
| same | `-t 300 -v -h -s , 127.0.0.1-8` |
| same | `-t 300 -e 127.0.0.1-8` |
| same | `-t 300 -l 127.0.0.1-8` |
| same | `-t 300 -e -s : 127.0.0.1` |
| same | `-t 300 -l -s : 127.0.0.1` |
| same | `-t 300 -q 127.0.0.1-8` |
| differs (known) | `-t 300 -q -v 127.0.0.1-8` |
| differs (known) | `-t 300 -d 127.0.0.1` |
| same | `-t 300 -m 1 127.0.0.1-8` |
| same | `-t 300 -b 100000 127.0.0.1-8` |
| same | `-t 300 -f hosts` |
| differs (known) | `-t 300 -f hosts-comments` |
| differs (known) | `-t 300 -r 127.0.0.1` |
| same | `-t 300 127.0.0.0/29` |
| same | `-t 300 127.0.0.3` |
| same | `-t 300 -v 127.0.0.6-7` |
| same | `-t 300 -v -h 127.0.0.6-7` |
| same | `-t 300 -s : 127.0.0.4-5` |
| differs (known) | `-t 300 bad` |
| differs (known) | `-t 300 127.0.0.1-300` |
| differs (known) | `-t 300 -h 127.0.0.1` |
| differs (known) | `-t 300 -v -l 127.0.0.1` |
| differs (known) | `-t 300 -v -e 127.0.0.1` |
| differs (known) | `-t 0 127.0.0.1` |
| differs (known) | `-t 300 -m x 127.0.0.1` |
| differs (known) | `-t 300 -b 0 127.0.0.1` |
| differs (known) | `-t 300 -f nonexistent` |
