# Usage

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

## Options

| Option | Meaning |
|---|---|
| `-v`, `--verbose` | Print the whole name table of each host |
| `-d`, `--dump` | Print every field of each reply |
| `-e`, `--etc-hosts` | /etc/hosts lines |
| `-l`, `--lmhosts` | lmhosts lines |
| `-t MS`, `--timeout` | Wait for replies after the last query, in ms (default 1000) |
| `-b BPS`, `--bandwidth` | Send no faster than BPS bits per second |
| `-r`, `--port-137` | Send from UDP port 137 |
| `-q`, `--quiet` | No banner, column header or warnings |
| `-s SEP`, `--separator` | Script output, fields separated by SEP |
| `-h`, `--human` | Service names instead of suffixes, with `-v` |
| `-m N`, `--retransmits` | Query hosts that didn't answer N more times |
| `-f FILE`, `--file` | Read targets from FILE, `-` for stdin |
| `--json` | One JSON document |
| `--port PORT` | Destination port (default 137) |
| `-V`, `--version` | Print the version |
| `--help` | Print the help |

`-v` can't be used with `-e` or `-l`, `-e` not with `-l`, `-d` not with `-v` or `-s`, and `-h` needs `-v`. With `-s`, `-e` and `-l` take precedence over it, as in nbtscan.
