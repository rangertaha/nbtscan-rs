# Security

## Reporting a vulnerability

Please don't open a public issue. Use GitHub private vulnerability reporting:
go to the Security tab of this repository and click "Report a vulnerability",
or open https://github.com/rangertaha/nbtscan-rs/security/advisories/new.

Include the version (`nbtscan-rs --version`), how it was installed, and the
steps to reproduce. I'll reply as soon as I can and credit you in the release
notes unless you'd rather not be named.

## Supported versions

Only the latest release gets fixes.

## Scope

nbtscan-rs sends UDP queries and parses the replies it gets back from
whatever answers, so replies are untrusted input. Bugs that make it panic,
hang, read memory it shouldn't or print something other than what was
received on a crafted reply are in scope, as are bugs that make it send
queries the user didn't ask for. It needs no privileges, except binding to
port 137 with -r.

## Use

nbtscan-rs is for networks you own or are allowed to scan. Scanning other
people's networks can break their rules or the law.
