//! Command line checks that stop before any query is sent. Scans of a fake
//! responder are in e2e.rs.

use std::io::Write;
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_nbtscan-rs");

fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn help_and_version() {
    let o = run(&["--help"]);
    assert_eq!(o.status.code(), Some(0));
    let help = out(&o);
    for opt in [
        "-v, --verbose",
        "-d, --dump",
        "-e, --etc-hosts",
        "-l, --lmhosts",
        "-t, --timeout",
        "-b, --bandwidth",
        "-r, --port-137",
        "-q, --quiet",
        "-s, --separator",
        "-h, --human",
        "-m, --retransmits",
        "-f, --file",
        "--json",
        "--port",
        "networks you own or are allowed to scan",
    ] {
        assert!(help.contains(opt), "{opt} missing from --help");
    }
    assert!(!help.contains("--man"));
    assert!(!help.contains("--completions"));
    assert_eq!(out(&run(&["-V"])), "nbtscan-rs 0.1.0\n");
    assert_eq!(out(&run(&["--version"])), "nbtscan-rs 0.1.0\n");
}

#[test]
fn man_page_and_completions() {
    let o = run(&["--man"]);
    assert_eq!(o.status.code(), Some(0));
    let man = out(&o);
    assert!(man.contains(".TH nbtscan-rs 1"));
    assert!(man.contains("lmhosts"));
    for (shell, needle) in [
        ("bash", "_nbtscan__rs()"),
        ("zsh", "#compdef nbtscan-rs"),
        ("fish", "complete -c nbtscan-rs"),
    ] {
        let o = run(&["--completions", shell]);
        assert_eq!(o.status.code(), Some(0), "{shell}");
        assert!(out(&o).contains(needle), "{shell}: {}", &out(&o)[..80]);
    }
    assert_eq!(run(&["--completions", "tcsh"]).status.code(), Some(2));
}

#[test]
fn bad_targets_exit_2() {
    for (args, msg) in [
        (
            &[][..],
            "nbtscan-rs: no targets: give an address or range, or -f FILE\n",
        ),
        (
            &["bad"],
            "nbtscan-rs: bad is not an IP address or address range\n",
        ),
        (
            &["192.0.2.1-300"],
            "nbtscan-rs: 192.0.2.1-300 is not an IP address or address range\n",
        ),
        (
            &["192.0.2.0/33"],
            "nbtscan-rs: 192.0.2.0/33 is not an IP address or address range\n",
        ),
        (
            &["192.0.2.9-1"],
            "nbtscan-rs: 192.0.2.9-1 is not an IP address or address range\n",
        ),
    ] {
        let o = run(args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert_eq!(err(&o), msg, "{args:?}");
        assert_eq!(out(&o), "");
    }
}

#[test]
fn bad_options_exit_2() {
    for args in [
        &["-h", "192.0.2.1"][..],
        &["-v", "-l", "192.0.2.1"],
        &["-v", "-e", "192.0.2.1"],
        &["-e", "-l", "192.0.2.1"],
        &["-d", "-v", "192.0.2.1"],
        &["-d", "-s", ":", "192.0.2.1"],
        &["--json", "-s", ":", "192.0.2.1"],
        &["-t", "0", "192.0.2.1"],
        &["-t", "abc", "192.0.2.1"],
        &["-m", "x", "192.0.2.1"],
        &["--port", "0", "192.0.2.1"],
        &["--no-such-option"],
    ] {
        let o = run(args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(err(&o).starts_with("error: "), "{args:?}: {}", err(&o));
        assert_eq!(out(&o), "");
    }
}

#[test]
fn unreadable_file_exits_1() {
    let o = run(&["-f", "/nonexistent/targets"]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        err(&o),
        "nbtscan-rs: can't open /nonexistent/targets: No such file or directory (os error 2)\n"
    );
}

/// A file with only comments and bad lines: the bad lines are reported and
/// nothing is scanned, so nothing is sent.
#[test]
fn file_with_no_good_lines() {
    let mut child = Command::new(BIN)
        .args(["-s", ":", "-t", "10", "-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"# nothing here\n\nnot-an-address\n")
        .unwrap();
    let o = child.wait_with_output().unwrap();
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(out(&o), "");
    assert_eq!(
        err(&o),
        "nbtscan-rs: - line 3: not-an-address is not an IP address or address range, skipped\n"
    );
    // -q drops the warning.
    let mut child = Command::new(BIN)
        .args(["-q", "-t", "10", "-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"junk\n").unwrap();
    let o = child.wait_with_output().unwrap();
    assert_eq!(err(&o), "");
}
