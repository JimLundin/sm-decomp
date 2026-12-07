use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::export::MECHANISMS;
use crate::import::{GIT_READ_ONLY, git_breaches};
use crate::lexicon::Lexicon;
use crate::process::{Lane, exports_root, git, output, repo};
use crate::{rules, scan, vocabulary};

pub const IMAGE: &str = "sm-cleanroom-root:1";
const TOOLS: &str = "/opt/cleanroom";
const RUSTUP: &str = "/opt/rustup";
const PORT: &str = "8765";
const SESSION_SECONDS: &str = "21600";
const PROXIES: &[&str] = &[
    "cargo",
    "cargo-clippy",
    "cargo-fmt",
    "clippy-driver",
    "rustc",
    "rustdoc",
    "rustfmt",
    "rustup",
];
const TRUSTED: &[&str] = &["Cargo.toml", "tools/cleanroom/allowed_deps.txt"];
const SESSION_TRUSTED: &[&str] = &[rules::DENY, rules::PLAN];
const CHECKS: &str = "checks";
const BOX: &str = "tools/src/sm_tools/cleanroom/shell/box.py";
const RELAY: &str = "sm_tools.cleanroom.shell.box_relay";
const RELAY_ENVIRONMENT: &str = "target/cleanroom-relay";
const SOCKET: &str = "/opt/cleanroom/api.sock";

pub struct Sandbox {
    args: Vec<String>,
}

fn which(name: &str) -> Result<PathBuf, String> {
    let path = output(Command::new("sh").args(["-c", &format!("command -v {name}")]))?;
    let path = PathBuf::from(path.trim());
    path.canonicalize()
        .map_err(|e| format!("{name} at {}: {e}", path.display()))
}

impl Sandbox {
    pub fn new(export: &Path, repo: &Path, lane: &Path) -> Result<Self, String> {
        let mut cell = Self::bare(export, repo, lane)?;
        cell.mount(export, export, true)?;
        for name in GIT_READ_ONLY {
            let path = export.join(".git").join(name);
            let meta =
                fs::symlink_metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            if meta.file_type().is_symlink() {
                return Err(format!("{} is a symlink", path.display()));
            }
            cell.mount(&path, &path, false)?;
        }
        for path in SESSION_TRUSTED {
            cell.mount(&repo.join(path), &Path::new(TOOLS).join(path), false)?;
        }
        let checks = checks_tool()?;
        if checks.is_file() {
            cell.mount(&checks, &Path::new(TOOLS).join(CHECKS), false)?;
        }
        Ok(cell)
    }

    pub fn bare(workdir: &Path, repo: &Path, lane: &Path) -> Result<Self, String> {
        let uid = output(Command::new("id").arg("-u"))?;
        let gid = output(Command::new("id").arg("-g"))?;
        let (uid, gid) = (uid.trim(), gid.trim());
        fs::write(
            lane.join("passwd"),
            format!("implementer:x:{uid}:{gid}::/tmp:/bin/sh\n"),
        )
        .map_err(|e| e.to_string())?;
        fs::write(lane.join("group"), format!("implementer:x:{gid}:\n"))
            .map_err(|e| e.to_string())?;
        let mut args: Vec<String> = [
            "run",
            "--rm",
            "-i",
            "--pull=never",
            "--network",
            "none",
            "--read-only",
            "--tmpfs",
            "/tmp:rw,nosuid,nodev,mode=1777,size=2g",
            "--memory",
            "12g",
            "--pids-limit",
            "4096",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges",
        ]
        .map(str::to_owned)
        .to_vec();
        args.extend([
            "--user".to_owned(),
            format!("{uid}:{gid}"),
            "--workdir".to_owned(),
            workdir.display().to_string(),
        ]);
        let mut cell = Self { args };
        for system in ["/usr", "/etc/alternatives", "/etc/ld.so.cache"] {
            cell.mount(Path::new(system), Path::new(system), false)?;
        }
        cell.mount(&lane.join("passwd"), Path::new("/etc/passwd"), false)?;
        cell.mount(&lane.join("group"), Path::new("/etc/group"), false)?;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        cell.mount(&exe, &Path::new(TOOLS).join("cleanroom"), false)?;
        for path in TRUSTED {
            cell.mount(&repo.join(path), &Path::new(TOOLS).join(path), false)?;
        }
        let rustup = std::env::var_os("RUSTUP_HOME").map_or_else(
            || {
                std::env::var_os("HOME")
                    .map(|h| PathBuf::from(h).join(".rustup"))
                    .unwrap_or_default()
            },
            PathBuf::from,
        );
        cell.mount(&rustup, Path::new(RUSTUP), false)?;
        let cargo = which("cargo")?;
        if !cargo.starts_with("/usr") {
            for proxy in PROXIES {
                cell.mount(&cargo, &Path::new(TOOLS).join("bin").join(proxy), false)?;
            }
        }
        for (key, value) in [
            (
                "PATH",
                format!("{TOOLS}/bin:{TOOLS}:/usr/local/bin:/usr/bin:/bin"),
            ),
            ("HOME", "/tmp".to_owned()),
            ("TMPDIR", "/tmp".to_owned()),
            ("CARGO_HOME", "/tmp/.cargo".to_owned()),
            ("RUSTUP_HOME", RUSTUP.to_owned()),
            ("SHELL", "/bin/bash".to_owned()),
            ("LANG", "C.UTF-8".to_owned()),
            ("GIT_CONFIG_NOSYSTEM", "1".to_owned()),
            ("GIT_AUTHOR_NAME", "implementer".to_owned()),
            (
                "GIT_AUTHOR_EMAIL",
                "implementer@cleanroom.invalid".to_owned(),
            ),
            ("GIT_COMMITTER_NAME", "implementer".to_owned()),
            (
                "GIT_COMMITTER_EMAIL",
                "implementer@cleanroom.invalid".to_owned(),
            ),
        ] {
            cell.env(key, &value);
        }
        Ok(cell)
    }

    pub fn mount(&mut self, from: &Path, to: &Path, writable: bool) -> Result<(), String> {
        let from = from
            .canonicalize()
            .map_err(|e| format!("nothing to mount at {}: {e}", from.display()))?;
        let (from, to) = (from.display().to_string(), to.display().to_string());
        if from.contains([',', '\n']) || to.contains([',', '\n']) {
            return Err(format!("can't mount {from}: it holds a comma or a newline"));
        }
        let mode = if writable { "" } else { ",readonly" };
        self.args.push("--mount".to_owned());
        self.args
            .push(format!("type=bind,src={from},dst={to}{mode}"));
        Ok(())
    }

    pub fn env(&mut self, key: &str, value: &str) {
        self.args.push("--env".to_owned());
        self.args.push(format!("{key}={value}"));
    }

    pub fn command(&self, name: &str, argv: &[&str]) -> Command {
        let mut cmd = Command::new("docker");
        cmd.args(&self.args)
            .args(["--name", name, IMAGE])
            .args(argv);
        cmd
    }
}

fn checks_tool() -> Result<PathBuf, String> {
    Ok(std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name(CHECKS))
}

fn build_checks(repo: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let profile_dir = exe.parent().ok_or("the tool has no folder")?;
    let target = profile_dir
        .parent()
        .ok_or("the tool's folder has no parent")?;
    let profile = match profile_dir.file_name().and_then(|n| n.to_str()) {
        Some("debug") => "dev",
        Some(name) => name,
        None => return Err(format!("{}: no profile folder", exe.display())),
    };
    output(
        Command::new("cargo")
            .current_dir(repo)
            .env("CARGO_TARGET_DIR", target)
            .args([
                "build",
                "-q",
                "--locked",
                "--profile",
                profile,
                "-p",
                "tools",
            ])
            .args(["--no-default-features", "--bin", CHECKS]),
    )?;
    let checks = checks_tool()?;
    if checks.is_file() {
        Ok(())
    } else {
        Err(format!("the build left no {}", checks.display()))
    }
}

pub fn tools_python(repo: &Path) -> Result<PathBuf, String> {
    let path = output(
        Command::new("uv")
            .env("UV_PROJECT_ENVIRONMENT", repo.join(RELAY_ENVIRONMENT))
            .arg("run")
            .arg("--project")
            .arg(repo.join("tools"))
            .args([
                "--locked", "--no-dev", "--exact", "-q", "python", "-I", "-c",
            ])
            .arg("import sys; print(sys.executable)"),
    )?;
    Ok(PathBuf::from(path.trim()))
}

fn box_relay(python: &Path) -> Command {
    let mut cmd = Command::new(python);
    cmd.args(["-I", "-m", RELAY]);
    cmd
}

pub fn image(repo: &Path) -> Result<(), String> {
    output(box_relay(&tools_python(repo)?).args(["image", IMAGE])).map(drop)
}

struct Relay(Child);

impl Drop for Relay {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn relay(repo: &Path, lane: &Path, model: &str) -> Result<(Relay, Vec<String>), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let auth = std::env::var_os("CLEANROOM_AUTH").map_or_else(
        || {
            std::env::var_os("HOME")
                .map(|h| PathBuf::from(h).join(".claude/settings.json"))
                .unwrap_or_default()
        },
        PathBuf::from,
    );
    let python = tools_python(repo)?;
    let env = output(box_relay(&python).arg("env").arg(&auth).arg(PORT))?;
    let socket = lane.join("api.sock");
    let _ = fs::remove_file(&socket);
    let log = File::create(lane.join("relay.log")).map_err(|e| e.to_string())?;
    let child = box_relay(&python)
        .arg("serve")
        .arg(&socket)
        .arg(&auth)
        .arg(std::process::id().to_string())
        .arg("--scan")
        .arg(&exe)
        .arg(repo)
        .arg(model)
        .stdin(Stdio::null())
        .stderr(log)
        .spawn()
        .map_err(|e| e.to_string())?;
    let relay = Relay(child);
    let deadline = Instant::now()
        .checked_add(Duration::from_secs(10))
        .unwrap_or_else(Instant::now);
    while !socket.exists() {
        if Instant::now() > deadline {
            return Err(format!(
                "the relay didn't start; see {}",
                lane.join("relay.log").display()
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok((relay, env.lines().map(str::to_owned).collect()))
}

fn cli() -> Result<PathBuf, String> {
    std::env::var_os("CLAUDE_BIN").map_or_else(|| which("claude"), |p| Ok(PathBuf::from(p)))
}

fn version(cli: &Path) -> Result<String, String> {
    Ok(output(Command::new(cli).arg("--version"))?
        .trim()
        .to_owned())
}

fn probed() -> Result<PathBuf, String> {
    Ok(exports_root()?.join("cli-version"))
}

pub fn probe(name: &str) -> Result<(String, bool), String> {
    probe_at(&Lane::of(name)?, &repo()?, &cli()?, &probed()?)
}

fn probe_at(lane: &Lane, repo: &Path, cli: &Path, record: &Path) -> Result<(String, bool), String> {
    let breaches = git_breaches(lane)?;
    if !breaches.is_empty() {
        return Err(format!(
            "the export's .git holds what no session's git leaves:\n{}",
            breaches.join("\n")
        ));
    }
    image(repo)?;
    let mut cell = Sandbox::new(&lane.export, repo, &lane.dir)?;
    cell.mount(cli, &Path::new(TOOLS).join("claude"), false)?;
    let home = std::env::var("HOME").unwrap_or_default();
    let outside = [
        repo.join("AGENTS.md").display().to_string(),
        lane.dir.display().to_string(),
        record.display().to_string(),
        home,
        format!("{TOOLS}/tools/cleanroom/scan_lexicon"),
    ];
    let script = "ok=1; touch .probe && rm .probe || { echo 'cannot write the export'; ok=0; }; \
                  for p in \"$@\"; do if ls \"$p\" >/dev/null 2>&1; then echo \"reads $p\"; ok=0; \
                  else echo \"cannot read $p\"; fi; done; [ $ok = 1 ] && echo CONFINED";
    let mut argv = vec!["/bin/sh", "-c", script, "probe"];
    argv.extend(outside.iter().map(String::as_str));
    let export_name = lane
        .export
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let container = format!("cleanroom-probe-{export_name}-{}", std::process::id());
    let seen = cell
        .command(&container, &argv)
        .output()
        .map_err(|e| e.to_string())?;
    let confined = String::from_utf8_lossy(&seen.stdout).into_owned();
    let seen = cell
        .command(&container, &[&format!("{TOOLS}/claude"), "--version"])
        .output()
        .map_err(|e| e.to_string())?;
    let version = String::from_utf8_lossy(&seen.stdout).trim().to_owned();
    let mut out = format!("{confined}CLI {version}\n");
    if !confined.lines().any(|l| l == "CONFINED") || version.is_empty() {
        let _ = writeln!(
            out,
            "PROBE FAILED: the box is not confined or its CLI didn't run"
        );
        return Ok((out, true));
    }
    match fs::read_to_string(record) {
        Ok(last) if last.trim() != version => {
            let _ = writeln!(
                out,
                "PROBE FAILED: the CLI is {version}, the last passing probe ran {}; review what the new CLI changes in its flags, then delete {} and probe again",
                last.trim(),
                record.display()
            );
            return Ok((out, true));
        }
        _ => fs::write(record, &version).map_err(|e| e.to_string())?,
    }
    let _ = writeln!(out, "PROBE OK {version}");
    Ok((out, false))
}

fn check_probed(cli: &Path, record: &Path) -> Result<(), String> {
    let now = version(cli)?;
    let last = fs::read_to_string(record).unwrap_or_default();
    if last.trim() == now {
        Ok(())
    } else {
        Err(format!(
            "the CLI is {now} and no passing probe ran it; run `cleanroom run --probe NAME` first"
        ))
    }
}

pub fn run(name: &str, brief: Option<&Path>) -> Result<(String, bool), String> {
    let lane = Lane::of(name)?;
    let repo = repo()?;
    if !lane.export.join(".git").is_dir() {
        return Err(format!("no export at {}", lane.export.display()));
    }
    let cli = cli()?;
    check_probed(&cli, &probed()?)?;
    if let Some(brief) = brief {
        let text = fs::read_to_string(brief).map_err(|e| format!("{}: {e}", brief.display()))?;
        let hits = crate::scan_text(&repo, &brief.display().to_string(), &text)?;
        if !hits.is_empty() {
            return Err(format!(
                "the brief names what the clean room hides:\n{hits}"
            ));
        }
        fs::write(lane.brief(), text).map_err(|e| e.to_string())?;
    }
    let breaches = git_breaches(&lane)?;
    if !breaches.is_empty() {
        return Err(format!(
            "the export's .git holds what no session's git leaves:\n{}",
            breaches.join("\n")
        ));
    }
    image(&repo)?;
    build_checks(&repo)?;
    let plan =
        fs::read_to_string(repo.join(rules::PLAN)).map_err(|e| format!("{}: {e}", rules::PLAN))?;
    let model = format!(
        "crates/clean/{}",
        rules::area_crate(&plan, name.trim_end_matches("-review"))?
    );
    let (relay, env) = relay(&repo, &lane.dir, &model)?;
    let mut cell = Sandbox::new(&lane.export, &repo, &lane.dir)?;
    for line in env {
        if let Some((key, value)) = line.split_once('=') {
            cell.env(key, value);
        }
    }
    cell.env("DISABLE_AUTOUPDATER", "1");
    cell.mount(&cli, &Path::new(TOOLS).join("claude"), false)?;
    cell.mount(&repo.join(BOX), &Path::new(TOOLS).join("box.py"), false)?;
    cell.mount(&lane.dir.join("api.sock"), Path::new(SOCKET), true)?;
    let model = std::env::var("CLEANROOM_MODEL").unwrap_or_else(|_| "opus".to_owned());
    let mut argv = vec![
        "/usr/bin/python3".to_owned(),
        "-I".to_owned(),
        format!("{TOOLS}/box.py"),
        "box".to_owned(),
        PORT.to_owned(),
        SOCKET.to_owned(),
        SESSION_SECONDS.to_owned(),
        "--".to_owned(),
    ];
    argv.extend(session_argv(&model));
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let transcript = lane.dir.join("transcript.jsonl");
    let container = format!("cleanroom-{name}-{}", std::process::id());
    let status = cell
        .command(&container, &argv)
        .stdin(File::open(lane.brief()).map_err(|e| e.to_string())?)
        .stdout(File::create(&transcript).map_err(|e| e.to_string())?)
        .stderr(File::create(lane.dir.join("stderr.txt")).map_err(|e| e.to_string())?)
        .status()
        .map_err(|e| e.to_string())?;
    drop(relay);
    let mut out = String::new();
    let _ = writeln!(out, "transcript {}", transcript.display());
    let breaches = git_breaches(&lane)?;
    if !breaches.is_empty() {
        let _ = writeln!(
            out,
            "RUN BREACH {name}: the export's .git holds what no session's git leaves, and the import will refuse it:\n{}",
            breaches.join("\n")
        );
        return Ok((out, true));
    }
    if status.success() {
        let _ = writeln!(out, "RUN OK {name}");
        Ok((out, false))
    } else {
        let _ = writeln!(
            out,
            "RUN FAILED {name}: the box exited {status}; see {}",
            lane.dir.join("stderr.txt").display()
        );
        Ok((out, true))
    }
}

fn session_argv(model: &str) -> Vec<String> {
    [
        &format!("{TOOLS}/claude"),
        "-p",
        "--verbose",
        "--output-format",
        "stream-json",
        "--model",
        model,
        "--bare",
        "--setting-sources",
        "",
        "--strict-mcp-config",
        "--mcp-config",
        r#"{"mcpServers":{}}"#,
        "--disable-slash-commands",
        "--tools",
        "Read,Edit,Write,Bash,Glob,Grep",
        "--permission-mode",
        "bypassPermissions",
    ]
    .map(str::to_owned)
    .to_vec()
}

pub fn test() -> Result<(String, bool), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let trusted = exe.parent().ok_or("the tool has no folder")?;
    let here = PathBuf::from(".");
    let mut out = String::new();
    let mut failed = Vec::new();
    let found = rules::check(&here, &rules::Policy::load(trusted)?)?;
    for finding in &found {
        let _ = writeln!(out, "{finding}");
    }
    if !found.is_empty() {
        failed.push(format!("code rules ({})", found.len()));
    }
    let added = new_names(Path::new(SOCKET), &mut out)?;
    if added > 0 {
        failed.push(format!("names ({added})"));
    }
    let deny = fs::read_to_string(trusted.join(rules::DENY))
        .map_err(|e| format!("{}: {e}", rules::DENY))?;
    for edge in rules::missing_rows(&deny, &rules::dependencies(&here)?)? {
        let _ = writeln!(out, "{edge}: the import adds it");
    }
    print_now(&std::mem::take(&mut out));
    if Path::new(MECHANISMS).is_file() {
        let root = output(Command::new("git").args(["rev-list", "--max-parents=0", "HEAD"]))?;
        let listed = Command::new(trusted.join(CHECKS))
            .args(["mechanisms", root.trim()])
            .status()
            .is_ok_and(|s| s.success());
        if !listed {
            failed.push("mechanisms".to_owned());
        }
    }
    for (label, args) in [
        ("fmt", &["fmt", "--check"][..]),
        (
            "clippy",
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ][..],
        ),
        ("tests", &["test", "--workspace"][..]),
    ] {
        let ok = Command::new("cargo")
            .args(args)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            failed.push(label.to_owned());
        }
    }
    if failed.is_empty() {
        out.push_str("TEST OK\n");
    } else {
        let _ = writeln!(out, "TEST FAILED: {}", failed.join(", "));
    }
    Ok((out, !failed.is_empty()))
}

fn print_now(text: &str) {
    use std::io::Write as _;
    let _ = std::io::stdout().write_all(text.as_bytes());
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ScanFile {
    path: String,
    head: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ScanRequest {
    file: Vec<ScanFile>,
}

pub fn names(request: &str, trusted: &Path, lane: &Path) -> Result<(String, bool), String> {
    let lex = vocabulary(trusted)?;
    let lane = Lane {
        export: PathBuf::new(),
        dir: lane.to_owned(),
    };
    let root = fs::read_to_string(lane.export_root())
        .map_err(|e| format!("{}: {e}", lane.export_root().display()))?;
    let baseline = lane.baseline();
    names_in(&lex, request, |path| {
        let out = git(&baseline)
            .args(["cat-file", "blob", &format!("{}:{path}", root.trim())])
            .stdin(Stdio::null())
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8(out.stdout).ok())
            .flatten()
    })
}

fn names_in(
    lex: &Lexicon,
    request: &str,
    start: impl Fn(&str) -> Option<String>,
) -> Result<(String, bool), String> {
    let request: ScanRequest = toml::from_str(request).map_err(|e| e.to_string())?;
    let mut out = String::new();
    let mut total = 0usize;
    for file in &request.file {
        let start = start(&file.path);
        let found = scan::added(lex, &file.path, start.as_deref(), &file.head);
        let mut lines: Vec<usize> = found.iter().map(|f| f.line).collect();
        lines.sort_unstable();
        lines.dedup();
        let lines: Vec<String> = lines.iter().map(usize::to_string).collect();
        let held: std::collections::BTreeSet<&str> =
            start.as_deref().unwrap_or_default().lines().collect();
        let new = file
            .head
            .lines()
            .filter(|line| !held.contains(line))
            .map(|line| line.len().saturating_add(1))
            .fold(0usize, usize::saturating_add);
        let _ = writeln!(
            out,
            "{}\t{}\t{}\t{new}",
            file.path,
            found.len(),
            lines.join(",")
        );
        total = total.saturating_add(found.len());
    }
    Ok((out, total > 0))
}

fn scan_remote(socket: &Path, files: Vec<ScanFile>) -> Result<String, String> {
    let body = toml::to_string(&ScanRequest { file: files }).map_err(|e| e.to_string())?;
    let mut stream = UnixStream::connect(socket)
        .map_err(|e| format!("the clean-room scan's socket {}: {e}", socket.display()))?;
    write!(
        stream,
        "POST /cleanroom/scan HTTP/1.1\r\nHost: relay\r\nContent-Type: application/toml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .map_err(|e| e.to_string())?;
    let mut reply = String::new();
    stream
        .read_to_string(&mut reply)
        .map_err(|e| e.to_string())?;
    let (head, text) = reply.split_once("\r\n\r\n").unwrap_or((&reply, ""));
    if !head.starts_with("HTTP/1.1 200") && !head.starts_with("HTTP/1.0 200") {
        return Err(format!(
            "the clean-room scan refused: {}",
            head.lines().next().unwrap_or_default()
        ));
    }
    Ok(text.to_owned())
}

fn new_names(socket: &Path, out: &mut String) -> Result<usize, String> {
    let git = |args: &[&str]| output(Command::new("git").args(args));
    let root = git(&["rev-list", "--max-parents=0", "HEAD"])?;
    let root = root.lines().next().unwrap_or_default().to_owned();
    let mut changed: Vec<String> = git(&[
        "diff",
        "--name-only",
        "--no-renames",
        "--diff-filter=d",
        &root,
        "--",
        "crates/clean",
    ])?
    .lines()
    .map(str::to_owned)
    .collect();
    changed.extend(
        git(&[
            "ls-files",
            "--others",
            "--exclude-standard",
            "--",
            "crates/clean",
        ])?
        .lines()
        .map(str::to_owned),
    );
    if changed.is_empty() {
        return Ok(0);
    }
    let mut files = Vec::new();
    for path in changed {
        let head = fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
        files.push(ScanFile { path, head });
    }
    let mut added = 0usize;
    for line in scan_remote(socket, files)?.lines() {
        let mut fields = line.split('\t');
        let (Some(path), Some(hits), Some(lines)) = (fields.next(), fields.next(), fields.next())
        else {
            return Err(format!("the clean-room scan answered {line}"));
        };
        let hits: usize = hits
            .parse()
            .map_err(|_| format!("the clean-room scan answered {line}"))?;
        if hits > 0 {
            let at = if lines.is_empty() {
                String::new()
            } else {
                format!(", on lines {lines}")
            };
            let _ = writeln!(out, "{path}: {hits} words the original's code uses{at}");
            added = added.saturating_add(hits);
        }
    }
    Ok(added)
}

#[cfg(test)]
mod tests;
