mod cli;
mod output;
mod packet;
mod scan;
mod services;
mod targets;

use std::io::{self, BufReader, Write};
use std::net::{Ipv4Addr, UdpSocket};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result};
use clap::{CommandFactory, Parser};
use serde_json::json;

use cli::Cli;
use packet::NodeStatus;
use targets::Range;

const NAME: &str = env!("CARGO_PKG_NAME");
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A bad option or target: exit status 2, like nbtscan.
#[derive(Debug)]
struct Usage(String);

impl std::fmt::Display for Usage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Usage {}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return ExitCode::from(if e.use_stderr() { 2 } else { 0 });
        }
    };
    match run(&cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{NAME}: {e:#}");
            ExitCode::from(if e.downcast_ref::<Usage>().is_some() {
                2
            } else {
                1
            })
        }
    }
}

/// How each reply is printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Table,
    Script,
    Verbose,
    VerboseScript,
    EtcHosts,
    LmHosts,
    Dump,
    Json,
}

impl Mode {
    fn of(cli: &Cli) -> Mode {
        if cli.json {
            Mode::Json
        } else if cli.dump {
            Mode::Dump
        } else if cli.lmhosts {
            Mode::LmHosts
        } else if cli.etc_hosts {
            Mode::EtcHosts
        } else if cli.verbose && cli.separator.is_some() {
            Mode::VerboseScript
        } else if cli.verbose {
            Mode::Verbose
        } else if cli.separator.is_some() {
            Mode::Script
        } else {
            Mode::Table
        }
    }

    /// Whether the "Doing NBT name scan" banner is printed.
    fn banner(self) -> bool {
        matches!(self, Mode::Table | Mode::Verbose | Mode::Dump)
    }
}

fn run(cli: &Cli) -> Result<ExitCode> {
    if cli.man {
        let mut page = Vec::new();
        clap_mangen::Man::new(Cli::command()).render(&mut page)?;
        io::stdout().write_all(&page)?;
        return Ok(ExitCode::SUCCESS);
    }
    if let Some(shell) = cli.completions {
        clap_complete::generate(shell, &mut Cli::command(), NAME, &mut io::stdout());
        return Ok(ExitCode::SUCCESS);
    }
    if cli.targets.is_empty() && cli.file.is_none() {
        return Err(Usage("no targets: give an address or range, or -f FILE".into()).into());
    }
    let warn = |msg: std::fmt::Arguments| {
        if !cli.quiet {
            eprintln!("{NAME}: {msg}");
        }
    };
    let ranges = target_ranges(cli, &warn)?;

    let interval = match cli.bandwidth {
        Some(0) => {
            warn(format_args!("a bandwidth of 0 makes no sense, ignoring it"));
            None
        }
        Some(bps) => Some(scan::interval_for(bps)),
        None => None,
    };

    let mode = Mode::of(cli);
    let sep = cli.separator.as_deref().unwrap_or_default().as_bytes();

    let mut out = io::stdout().lock();
    if mode.banner() && !cli.quiet {
        let mut what = cli.targets.clone();
        what.extend(cli.file.clone());
        out.write_all(&output::banner(&what.join(" ")))?;
    }
    if mode == Mode::Table && !cli.quiet {
        out.write_all(&output::table_header())?;
    }
    out.flush()?;
    let sock = open_socket(cli.port_137)?;

    let mut hosts = Vec::new();
    let on_reply = |ip: Ipv4Addr, s: NodeStatus| -> io::Result<()> {
        let text = match mode {
            Mode::Json => {
                hosts.push(output::host_json(ip, &s));
                return Ok(());
            }
            Mode::Table => output::table_row(ip, &s),
            Mode::Script => output::script_row(ip, &s, sep),
            Mode::Verbose => output::verbose_block(ip, &s, cli.human),
            Mode::VerboseScript => output::verbose_script(ip, &s, sep, cli.human),
            Mode::EtcHosts => output::hosts_line(ip, &s, false),
            Mode::LmHosts => output::hosts_line(ip, &s, true),
            Mode::Dump => output::dump(ip, &s),
        };
        out.write_all(&text)?;
        out.flush()
    };
    let on_error = |ip: Ipv4Addr, e: &io::Error| warn(format_args!("can't send to {ip}: {e}"));
    let cfg = scan::Config {
        timeout: Duration::from_millis(cli.timeout),
        retransmits: cli.retransmits,
        interval,
        port: cli.port,
    };
    let summary = match scan::run(&sock, &ranges, &cfg, on_reply, on_error) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => return Ok(ExitCode::SUCCESS),
        Err(e) => return Err(anyhow::Error::new(e).context("scan failed")),
    };

    if mode == Mode::Json {
        let doc = json!({
            "format": 1,
            "version": VERSION,
            "hosts": hosts,
            "summary": {
                "scanned": summary.scanned,
                "responded": summary.responded,
                "queries_sent": summary.sent,
                "elapsed_s": (summary.elapsed.as_secs_f64() * 1000.0).round() / 1000.0,
            },
        });
        let mut out = io::stdout().lock();
        writeln!(out, "{}", serde_json::to_string_pretty(&doc)?)?;
        out.flush()?;
    }
    Ok(ExitCode::SUCCESS)
}

/// The ranges from the command line and from --file, in the order given.
fn target_ranges(cli: &Cli, warn: &dyn Fn(std::fmt::Arguments)) -> Result<Vec<Range>> {
    let mut ranges = Vec::new();
    for t in &cli.targets {
        let r = targets::parse(t)
            .ok_or_else(|| Usage(format!("{t} is not an IP address or address range")))?;
        ranges.push(r);
    }
    if let Some(f) = &cli.file {
        let lines = if f == "-" {
            targets::read_list(io::stdin().lock())
        } else {
            let file = std::fs::File::open(f).with_context(|| format!("can't open {f}"))?;
            targets::read_list(BufReader::new(file))
        }
        .with_context(|| format!("can't read {f}"))?;
        for line in lines {
            match targets::parse(&line.text) {
                Some(r) => ranges.push(r),
                None => warn(format_args!(
                    "{f} line {}: {} is not an IP address or address range, skipped",
                    line.number, line.text
                )),
            }
        }
    }
    Ok(ranges)
}

/// A non-blocking UDP socket that may send to broadcast addresses, bound to
/// port 137 with -r.
fn open_socket(port_137: bool) -> Result<UdpSocket> {
    let port = if port_137 { packet::PORT } else { 0 };
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).map_err(|e| {
        if port_137 && e.kind() == io::ErrorKind::PermissionDenied {
            anyhow::anyhow!(
                "can't bind to UDP port 137: {e}. -r needs root or CAP_NET_BIND_SERVICE"
            )
        } else {
            anyhow::anyhow!("can't bind to UDP port {port}: {e}")
        }
    })?;
    sock.set_broadcast(true)
        .context("can't allow broadcasts on the socket")?;
    sock.set_nonblocking(true)?;
    Ok(sock)
}
