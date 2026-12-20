//! The command line, with nbtscan's option letters.

use clap::{ArgAction, Parser};

const ABOUT: &str = "Scan IPv4 networks for NetBIOS name information";

const AFTER: &str = "\
Targets are IPv4 addresses (192.0.2.1), CIDR blocks (192.0.2.0/24, network \
and broadcast included) and ranges (192.0.2.25-137 or 192.0.2.25-192.0.2.137). \
A broadcast address works too: every host that answers is listed.

Examples:
  nbtscan-rs 192.0.2.0/24
  nbtscan-rs -v -s : 192.0.2.0/24
  nbtscan-rs -f iplist

Only scan networks you own or are allowed to scan.

Exit status: 0 when the scan ran, 1 on errors, 2 on bad options or targets.";

#[derive(Debug, Parser)]
#[command(
    name = "nbtscan-rs",
    version,
    about = ABOUT,
    after_help = AFTER,
    max_term_width = 100,
    disable_help_flag = true
)]
pub struct Cli {
    /// Targets: addresses, CIDR blocks or ranges
    #[arg(value_name = "TARGET")]
    pub targets: Vec<String>,

    /// Print every name each host has, not one line per host
    #[arg(short = 'v', long, conflicts_with_all = ["lmhosts", "etc_hosts"])]
    pub verbose: bool,

    /// Print every field of each reply
    #[arg(short = 'd', long, conflicts_with_all = ["verbose", "separator"])]
    pub dump: bool,

    /// Print the hosts in /etc/hosts format
    #[arg(short = 'e', long = "etc-hosts", conflicts_with = "lmhosts")]
    pub etc_hosts: bool,

    /// Print the hosts in lmhosts format
    #[arg(short = 'l', long)]
    pub lmhosts: bool,

    /// Wait this long for replies after the last query, in ms
    #[arg(short = 't', long, value_name = "MS", default_value_t = 1000, value_parser = clap::value_parser!(u64).range(1..))]
    pub timeout: u64,

    /// Send no faster than this many bits per second (IPv4 and UDP headers included)
    #[arg(short = 'b', long, value_name = "BPS")]
    pub bandwidth: Option<u64>,

    /// Send from UDP port 137, which some old hosts need (needs root or CAP_NET_BIND_SERVICE)
    #[arg(short = 'r', long = "port-137")]
    pub port_137: bool,

    /// Leave out the banner and the column header, and don't print warnings
    #[arg(short = 'q', long)]
    pub quiet: bool,

    /// Script friendly output: no headers, fields separated by SEP
    #[arg(short = 's', long, value_name = "SEP")]
    pub separator: Option<String>,

    /// Print service names instead of suffix codes (with -v)
    #[arg(short = 'h', long, requires = "verbose")]
    pub human: bool,

    /// Send each query this many more times to hosts that haven't answered
    #[arg(short = 'm', long, value_name = "N", default_value_t = 0)]
    pub retransmits: u32,

    /// Read targets from FILE, one per line ("-" for stdin)
    #[arg(short = 'f', long, value_name = "FILE")]
    pub file: Option<String>,

    /// Print one JSON document with the hosts and the summary instead of text
    #[arg(long, conflicts_with_all = ["dump", "etc_hosts", "lmhosts", "separator", "verbose"])]
    pub json: bool,

    /// Destination UDP port
    #[arg(long, value_name = "PORT", default_value_t = 137, value_parser = clap::value_parser!(u16).range(1..))]
    pub port: u16,

    /// Print help
    #[arg(long, action = ArgAction::Help)]
    pub help: Option<bool>,

    /// Print the man page and exit
    #[arg(long, hide = true)]
    pub man: bool,

    /// Print shell completions (bash, zsh, fish, elvish, powershell) and exit
    #[arg(long, hide = true, value_name = "SHELL")]
    pub completions: Option<clap_complete::Shell>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn command_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn nbtscan_letters() {
        let c = Cli::try_parse_from([
            "nbtscan-rs",
            "-v",
            "-h",
            "-q",
            "-r",
            "-t",
            "200",
            "-b",
            "9600",
            "-m",
            "2",
            "-s",
            ":",
            "192.0.2.0/24",
        ])
        .unwrap();
        assert!(c.verbose && c.human && c.quiet && c.port_137);
        assert_eq!(c.timeout, 200);
        assert_eq!(c.bandwidth, Some(9600));
        assert_eq!(c.retransmits, 2);
        assert_eq!(c.separator.as_deref(), Some(":"));
        assert_eq!(c.targets, ["192.0.2.0/24"]);
        let c = Cli::try_parse_from(["nbtscan-rs", "-l", "-f", "-"]).unwrap();
        assert!(c.lmhosts);
        assert_eq!(c.file.as_deref(), Some("-"));
    }

    #[test]
    fn conflicts() {
        for args in [
            &["-h", "x"][..],
            &["-v", "-l", "x"],
            &["-v", "-e", "x"],
            &["-e", "-l", "x"],
            &["-d", "-v", "x"],
            &["-d", "-s", ":", "x"],
            &["--json", "-v", "x"],
            &["-t", "0", "x"],
            &["--port", "0", "x"],
        ] {
            let mut argv = vec!["nbtscan-rs"];
            argv.extend_from_slice(args);
            assert!(Cli::try_parse_from(&argv).is_err(), "{args:?}");
        }
    }
}
