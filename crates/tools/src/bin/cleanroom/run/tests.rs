use std::fs;
use std::io::{Read as _, Write as _};
use std::os::unix::net::UnixListener;
use std::path::Path;

use super::{
    Sandbox, ScanFile, check_probed, image, names_in, probe_at, scan_remote, session_argv,
};
use crate::process::{Lane, output};

fn repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap()
}

/// An export with the `.git` folders the box mounts read-only, its lane folder, and a CLI
/// that prints VERSION, all under BASE.
fn probe_lane(base: &Path, version: &str) -> (Lane, std::path::PathBuf) {
    let lane = Lane {
        export: base.join("probe"),
        dir: base.join("probe.lane"),
    };
    for dir in [&lane.export, &lane.dir] {
        fs::create_dir_all(dir).unwrap();
    }
    crate::export::init(&lane.export).unwrap();
    lane.record_git().unwrap();
    let cli = base.join("claude");
    fs::write(&cli, format!("#!/bin/sh\necho '{version}'\n")).unwrap();
    let mut perms = fs::metadata(&cli).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    fs::set_permissions(&cli, perms).unwrap();
    (lane, cli)
}

#[test]
fn the_probe_records_the_cli_and_refuses_a_changed_one() {
    let base = std::env::temp_dir().join(format!("cleanroom-probe-{}", std::process::id()));
    let (lane, cli) = probe_lane(&base, "9.9.9 (Claude Code)");
    let record = base.join("cli-version");
    let first = probe_at(&lane, repo(), &cli, &record).unwrap();
    let recorded = fs::read_to_string(&record).unwrap();
    let session = check_probed(&cli, &record);
    fs::write(&record, "1.0.0 (Claude Code)").unwrap();
    let changed = probe_at(&lane, repo(), &cli, &record).unwrap();
    let kept = fs::read_to_string(&record).unwrap();
    let refused = check_probed(&cli, &record);
    fs::remove_dir_all(&base).unwrap();
    assert!(!first.1, "{}", first.0);
    assert!(
        first
            .0
            .contains("CONFINED\nCLI 9.9.9 (Claude Code)\nPROBE OK"),
        "{}",
        first.0
    );
    assert_eq!(recorded, "9.9.9 (Claude Code)");
    assert!(session.is_ok());
    assert!(changed.1);
    assert!(
        changed.0.contains("the last passing probe ran 1.0.0"),
        "{}",
        changed.0
    );
    assert_eq!(kept, "1.0.0 (Claude Code)");
    assert!(refused.is_err());
}
use crate::lexicon::Lexicon;
use crate::scan::Allow;

#[test]
fn the_cli_loads_no_settings_mcp_servers_or_commands_of_its_own() {
    let argv = session_argv("opus");
    let after = |flag: &str| {
        let at = argv.iter().position(|a| a == flag);
        at.and_then(|i| argv.get(i.saturating_add(1))).cloned()
    };
    for flag in ["--bare", "--strict-mcp-config", "--disable-slash-commands"] {
        assert!(argv.iter().any(|a| a == flag), "{flag}");
    }
    assert_eq!(after("--setting-sources").as_deref(), Some(""));
    assert_eq!(
        after("--mcp-config").as_deref(),
        Some(r#"{"mcpServers":{}}"#)
    );
}

#[test]
fn the_name_scan_answers_counts_lines_and_new_bytes_and_never_the_words() {
    let mut lex = Lexicon::default();
    lex.names.insert(crate::salted::hash(&lex.salt, "u:quux"));
    let request = "[[file]]\npath = \"a.rs\"\nhead = \"fn f() {}\\nlet quux = 1;\\n\"\n\n\
                       [[file]]\npath = \"b.rs\"\nhead = \"quux\\nnew\\n\"\n";
    let start = |path: &str| (path == "b.rs").then(|| "quux\n".to_owned());
    let (out, failed) = names_in(&lex, &Allow::parse(""), request, start).unwrap();
    assert_eq!(out, "a.rs\t1\t2\t24\nb.rs\t0\t\t4\n");
    assert!(failed);
}

/// The attack the third review found: a request that names its own start W and sends W as
/// the head, twice, to have W scanned for free. The start is the host's, so W is new.
#[test]
fn a_request_cannot_name_a_file_s_start_and_pays_for_every_line_the_export_did_not_hold() {
    let lex = Lexicon::default();
    let w = "let guess = 1;\n".repeat(20_000);
    let named = format!(
        "[[file]]\npath = \"crates/clean/a/src/w.rs\"\nstart = '''{w}'''\nhead = '''{w}'''\n"
    );
    assert!(names_in(&lex, &Allow::parse(""), &named, |_| None).is_err());
    let twice = format!(
        "[[file]]\npath = \"crates/clean/a/src/w.rs\"\nhead = '''{w}'''\n\n\
             [[file]]\npath = \"crates/clean/a/src/w.rs\"\nhead = '''{w}'''\n"
    );
    let (out, _) = names_in(&lex, &Allow::parse(""), &twice, |_| None).unwrap();
    let charged: Vec<usize> = out
        .lines()
        .map(|l| l.rsplit('\t').next().unwrap().parse().unwrap())
        .collect();
    assert_eq!(charged, [w.len(), w.len()]);
}

#[test]
fn the_name_scan_reads_the_start_from_the_lane_s_baseline_alone() {
    let base = std::env::temp_dir().join(format!("cleanroom-baseline-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let lane = Lane {
        export: base.join("haze"),
        dir: base.join("haze.lane"),
    };
    for dir in [&lane.export, &lane.dir] {
        fs::create_dir_all(dir).unwrap();
    }
    crate::export::init(&lane.export).unwrap();
    let path = "crates/clean/haze/src/lib.rs";
    fs::create_dir_all(lane.export.join("crates/clean/haze/src")).unwrap();
    fs::write(lane.export.join(path), "//! Haze.\n").unwrap();
    let git = |args: &[&str]| output(crate::process::git(&lane.export).args(args)).unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "export"]);
    fs::write(lane.export_root(), git(&["rev-parse", "HEAD"])).unwrap();
    crate::export::baseline(&lane).unwrap();
    fs::remove_dir_all(&lane.export).unwrap();
    let request = format!(
        "[[file]]\npath = \"{path}\"\nhead = \"//! Haze.\\nx\\n\"\n\n\
             [[file]]\npath = \"crates/clean/haze/src/new.rs\"\nhead = \"//! Haze.\\n\"\n"
    );
    let answer = super::names(&request, repo(), &lane.dir);
    fs::remove_dir_all(&base).unwrap();
    assert_eq!(
        answer.unwrap().0,
        format!("{path}\t0\t\t2\ncrates/clean/haze/src/new.rs\t0\t\t10\n")
    );
}

/// The whole request on `stream`: its headers, then as many body bytes as its
/// Content-Length names. Answering before the body is all read would close the socket
/// under a client still writing it.
fn read_request(stream: &mut std::os::unix::net::UnixStream) -> String {
    let mut request = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        let n = stream.read(&mut chunk).unwrap();
        assert_ne!(n, 0, "the client closed before its request was whole");
        request.extend_from_slice(&chunk[..n]);
        let text = String::from_utf8_lossy(&request);
        if let Some(end) = text.find("\r\n\r\n") {
            let length = text[..end]
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|value| value.trim().parse::<usize>().unwrap())
                })
                .unwrap_or(0);
            if request.len().saturating_sub(end.saturating_add(4)) >= length {
                return text.into_owned();
            }
        }
    }
}

#[test]
fn the_box_asks_the_relay_for_the_name_scan() {
    let dir = std::env::temp_dir().join(format!("cleanroom-scan-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let socket = dir.join("api.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let relay = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let request = read_request(&mut stream);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\na.rs\t2\t3,7\n")
            .unwrap();
        request
    });
    let answer = scan_remote(
        &socket,
        vec![ScanFile {
            path: "a.rs".to_owned(),
            head: "x".to_owned(),
        }],
    );
    let request = relay.join().unwrap();
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(answer.unwrap(), "a.rs\t2\t3,7\n");
    assert!(
        request.starts_with("POST /cleanroom/scan HTTP/1.1\r\n"),
        "{request}"
    );
    assert!(
        request.ends_with("[[file]]\npath = \"a.rs\"\nhead = \"x\"\n"),
        "{request}"
    );
}

#[test]
fn the_box_reads_its_export_and_nothing_outside_it() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap();
    image(repo).unwrap();
    let base = std::env::temp_dir().join(format!("cleanroom-box-{}", std::process::id()));
    let (export, lane) = (base.join("export"), base.join("lane"));
    for dir in [&export.join(".git/info"), &export.join(".git/hooks"), &lane] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::write(export.join(".git/config"), "").unwrap();
    fs::write(export.join("inside.txt"), "inside").unwrap();
    fs::write(base.join("outside.txt"), "outside").unwrap();
    let sandbox = Sandbox::new(&export, repo, &lane).unwrap();
    let read = |path: &Path| {
        let name = format!("cleanroom-probe-{}", std::process::id());
        let out = sandbox
            .command(&name, &["/usr/bin/cat", &path.display().to_string()])
            .output()
            .unwrap();
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let write = |path: &Path| {
        let name = format!("cleanroom-probe-{}", std::process::id());
        let script = format!("echo x >> '{}'", path.display());
        sandbox
            .command(&name, &["/bin/sh", "-c", &script])
            .output()
            .unwrap()
            .status
            .success()
    };
    let written = write(&export.join("written.txt"));
    let git_written: Vec<_> = ["config", "info/attributes", "hooks/pre-commit"]
        .iter()
        .filter(|p| write(&export.join(".git").join(p)))
        .collect();
    let inside = read(&export.join("inside.txt"));
    let outside: Vec<_> = [
        base.join("outside.txt"),
        repo.join("README.md"),
        repo.join("docs/behaviours/samus-movement.decode.md"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"),
        Path::new("/opt/cleanroom/tools/cleanroom/scan_lexicon/salt").to_owned(),
        Path::new("/opt/cleanroom/tools/cleanroom/scan_lexicon/names").to_owned(),
        Path::new("/opt/cleanroom/tools/cleanroom/scan_lexicon/routes").to_owned(),
        repo.join("tools/cleanroom/scan_lexicon/names"),
        repo.join("tools/cleanroom/scan_lexicon/routes"),
    ]
    .iter()
    .filter_map(|p| read(p).map(|_| p.display().to_string()))
    .collect();
    fs::remove_dir_all(&base).unwrap();
    assert_eq!(inside.as_deref(), Some("inside"));
    assert!(written);
    assert_eq!(git_written, Vec::<&&str>::new());
    assert_eq!(outside, Vec::<String>::new());
}
