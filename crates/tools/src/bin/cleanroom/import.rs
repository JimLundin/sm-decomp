use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::process::{Lane, git, host_git, inode, output, repo};
use crate::run::{self, Sandbox};
use crate::scan::Class;
use crate::{export, held, mirror, refusal, rules, scan, vocabulary};

const CAPABILITY: &[&str] = &[
    "-A",
    "warnings",
    "-A",
    "clippy::all",
    "-A",
    "clippy::pedantic",
    "-A",
    "clippy::nursery",
    "-A",
    "clippy::restriction",
    "-A",
    "missing_docs",
];

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Mirror(PathBuf);

/// What a session's git leaves in `.git`, with `config`, `info` and `hooks`, which the box
/// mounts read-only.
const GIT_ENTRIES: &[&str] = &[
    "objects",
    "refs",
    "HEAD",
    "index",
    "logs",
    "COMMIT_EDITMSG",
    "ORIG_HEAD",
    "config",
    "info",
    "hooks",
];
pub const GIT_READ_ONLY: &[&str] = &["config", "info", "hooks"];
const MIRROR_MAX_MB: u64 = 1024;

/// Everything in an export's `.git` that a session's git work doesn't leave, one a line: a
/// `.git` other than the folder `cleanroom export` made, a configuration other than the one it
/// wrote, anything in `info` or `hooks`, an entry beyond `GIT_ENTRIES`, anything but files and
/// folders, alternates, which point git elsewhere, and a `.git` anywhere else in the export,
/// which host git would take for a repository of its own.
pub fn git_breaches(lane: &Lane) -> Result<Vec<String>, String> {
    let src = lane.export.join(".git");
    let meta = fs::symlink_metadata(&src).map_err(|e| format!("{}: {e}", src.display()))?;
    if !meta.is_dir() {
        return Ok(vec![format!("{} is not a directory", src.display())]);
    }
    let read = |path: &Path| fs::read(path).map_err(|e| format!("{}: {e}", path.display()));
    if read(&lane.git_inode())? != inode(&meta).into_bytes() {
        return Ok(vec![format!(
            "{} is not the folder `cleanroom export` made",
            src.display()
        )]);
    }
    let mut found = Vec::new();
    if fs::read(src.join("config")).ok() != Some(read(&lane.git_config())?) {
        found.push(format!(
            "{} is not the exported configuration",
            src.join("config").display()
        ));
    }
    for folder in ["info", "hooks"] {
        let dir = src.join(folder);
        let empty = fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir())
            && fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_none());
        if !empty {
            found.push(format!(
                "{} is not the empty exported folder",
                dir.display()
            ));
        }
    }
    for entry in fs::read_dir(&src).map_err(|e| format!("{}: {e}", src.display()))? {
        let name = entry.map_err(|e| e.to_string())?.file_name();
        if !GIT_ENTRIES.iter().any(|e| name == *e) {
            found.push(format!("{} is not git's", src.join(name).display()));
        }
    }
    let mut stack = vec![src.clone()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            let path = entry.path();
            if kind.is_dir() {
                stack.push(path);
            } else if !kind.is_file() {
                found.push(format!("{} is not a file or folder", path.display()));
            }
        }
    }
    for pointer in ["objects/info/alternates", "objects/info/http-alternates"] {
        if fs::symlink_metadata(src.join(pointer)).is_ok() {
            found.push(format!(
                "{} points git elsewhere",
                src.join(pointer).display()
            ));
        }
    }
    let mut stack = vec![lane.export.clone()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if path == src {
                continue;
            }
            if entry.file_name() == ".git" {
                found.push(format!(
                    "{} is a .git other than the export's",
                    path.display()
                ));
            } else if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
                stack.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

fn size(dir: &Path) -> Result<u64, String> {
    let mut total = 0u64;
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let meta = entry.metadata().map_err(|e| e.to_string())?;
        total = total.saturating_add(if meta.is_dir() {
            size(&entry.path())?
        } else {
            meta.len()
        });
    }
    Ok(total)
}

impl Mirror {
    fn of(lane: &Lane, at: &Path, max_mb: u64) -> Result<Self, String> {
        let src = lane.export.join(".git");
        let breaches = git_breaches(lane)?;
        if !breaches.is_empty() {
            return Err(format!(
                "the export's .git holds what no session's git leaves:\n{}",
                breaches.join("\n")
            ));
        }
        let bytes = size(&src.join("objects"))?;
        if bytes > max_mb.saturating_mul(1 << 20) {
            return Err(format!(
                "{} holds {bytes} bytes, over CLEANROOM_MIRROR_MAX_MB={max_mb}",
                src.join("objects").display()
            ));
        }
        output(
            git(Path::new("."))
                .args(["init", "-q", "--bare", "--template="])
                .arg(at),
        )?;
        copy_files(&src.join("objects"), &at.join("objects"))?;
        let head = main_ref(&src)?;
        let mirror = Self(at.to_owned());
        output(mirror.git().args(["update-ref", "refs/heads/main", &head]))?;
        output(
            mirror
                .git()
                .args(["symbolic-ref", "HEAD", "refs/heads/main"]),
        )?;
        Ok(mirror)
    }

    fn git(&self) -> Command {
        git(&self.0)
    }

    fn text(&self, args: &[&str]) -> Result<String, String> {
        output(self.git().args(args))
    }

    /// A blob as stored: `cat-file` applies no attributes, so no filter or `export-ignore` the
    /// export wrote changes what the checks read.
    fn blob(&self, object: &str) -> Result<Vec<u8>, String> {
        let out = self
            .git()
            .args(["cat-file", "blob", object])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(out.stdout)
        } else {
            Err(format!("can't read {object}"))
        }
    }

    fn show(&self, rev: &str, path: &str) -> Option<String> {
        String::from_utf8(self.blob(&format!("{rev}:{path}")).ok()?).ok()
    }

    fn lines(&self, args: &[&str]) -> Result<Vec<String>, String> {
        Ok(self.text(args)?.lines().map(str::to_owned).collect())
    }
}

pub fn copy_files(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_files(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target).map_err(|e| e.to_string())?;
        } else {
            return Err(format!(
                "{} is not a file or folder",
                entry.path().display()
            ));
        }
    }
    Ok(())
}

fn main_ref(git_dir: &Path) -> Result<String, String> {
    fs::read_to_string(git_dir.join("refs/heads/main"))
        .map(|text| text.trim().to_owned())
        .map_err(|_| format!("{} has no main branch", git_dir.display()))
}

/// Writes the plain files under `paths` at `rev` into `dest`, each blob read as stored.
fn unpack(mirror: &Mirror, rev: &str, paths: &[&str], dest: &Path) -> Result<(), String> {
    let listing = mirror.text(&[&["ls-tree", "-r", "-z", rev, "--"][..], paths].concat())?;
    for entry in listing.split('\0').filter(|e| !e.is_empty()) {
        let (meta, path) = entry.split_once('\t').unwrap_or((entry, ""));
        let [mode, _, object] = meta.split(' ').collect::<Vec<_>>()[..] else {
            return Err(format!("can't read the tree entry {entry}"));
        };
        let plain = Path::new(path)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
        if !matches!(mode, "100644" | "100755") || !plain {
            return Err(format!("{path} in {rev} is not a plain file"));
        }
        let target = dest.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&target, mirror.blob(object)?).map_err(|e| e.to_string())?;
    }
    Ok(())
}

const DENY: &str = "deny.toml";
const PLAN: &str = "docs/architecture/domains.toml";
const OWNERS: &str = "tools/cleanroom/adjusted_rule_owners";

/// The wrappers in a `deny.toml` row: the quoted names between `wrappers = [` and `]`, with
/// the text before and after them.
fn wrappers(line: &str) -> Option<(&str, Vec<&str>, &str)> {
    let open = line
        .find("wrappers = [")?
        .saturating_add("wrappers = [".len());
    let (head, rest) = line.split_at(open);
    let (list, tail) = rest.split_at(rest.find(']')?);
    let names = list
        .split(',')
        .map(|n| n.trim().trim_matches('"'))
        .filter(|n| !n.is_empty())
        .collect();
    Some((head, names, tail))
}

/// TEXT of `deny.toml` with KRATE registered as a clean model: a wrapper of `types`, appended
/// as that list runs in landing order, and of `vector_file`, in its sorted place; and a row of
/// its own taking `game` and `verify`, after the other models' rows. A row already there stays.
fn register_deny(text: &str, krate: &str) -> Result<String, String> {
    let row = |name: &str| format!("{{ crate = \"{name}\", wrappers = [");
    let mut lines: Vec<String> = Vec::new();
    let mut found = [false; 2];
    let own = text
        .lines()
        .any(|l| l.trim_start().starts_with(&row(krate)));
    for line in text.lines() {
        let at = line.trim_start();
        let shared = [row("types"), row("vector_file")]
            .iter()
            .position(|r| at.starts_with(r));
        let Some(which) = shared else {
            lines.push(line.to_owned());
            continue;
        };
        if let Some(seen) = found.get_mut(which) {
            *seen = true;
        }
        let (head, mut names, tail) =
            wrappers(line).ok_or_else(|| format!("{DENY}: unreadable row: {line}"))?;
        if !names.contains(&krate) {
            names.push(krate);
            if which == 1 {
                names.sort_unstable();
            }
        }
        if which == 1 && !own {
            lines.push(format!(
                "  {}\"game\", \"verify\"], reason = \"MODEL §5: a model depends on types only\" }},",
                row(krate)
            ));
        }
        let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
        lines.push(format!("{head}{}{tail}", quoted.join(", ")));
    }
    if found != [true; 2] {
        return Err(format!("{DENY} has no row for types or vector_file"));
    }
    Ok(lines.join("\n") + "\n")
}

/// TEXT of `domains.toml` with a `[[model]]` entry for DOMAIN after the last one, unless it has
/// one.
fn register_model(text: &str, domain: &str) -> Result<String, String> {
    let entry = format!("[[model]]\nname = \"{domain}\"\n");
    if text.contains(&entry) {
        return Ok(text.to_owned());
    }
    let last = text
        .rfind("[[model]]\n")
        .ok_or_else(|| format!("{PLAN} has no [[model]] entry"))?;
    let end = text
        .get(last..)
        .and_then(|rest| rest.find("\n\n"))
        .map_or(text.len(), |at| last.saturating_add(at).saturating_add(2));
    let (before, after) = text.split_at(end);
    Ok(format!("{before}{entry}\n{after}"))
}

/// The Parameter entries of SPEC, in its order: each `### Name` heading whose entry carries a
/// `- switch: parameter` line, as the adjusted-vectors runner reads them.
fn parameter_entries(spec: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut entry = None;
    for line in spec.lines() {
        if let Some(heading) = line.strip_prefix("### ") {
            entry = heading.split_whitespace().next();
        } else if let Some(name) = entry
            && line
                .strip_prefix("- switch:")
                .map(|rest| rest.trim_start().trim_start_matches('*'))
                .is_some_and(|rest| {
                    rest.get(..9)
                        .is_some_and(|w| w.eq_ignore_ascii_case("parameter"))
                })
        {
            found.push(name);
            entry = None;
        }
    }
    found
}

/// Why a commit may not touch `path`, or None. A commit changes the shared types or the
/// model, and in them only the manifest and the Rust sources under `src/` and `tests/`.
fn refused(path: &str, model: &str) -> Option<&'static str> {
    let Some(rest) = path
        .strip_prefix("crates/clean/types/")
        .or_else(|| path.strip_prefix(model)?.strip_prefix('/'))
    else {
        return Some("is outside the shared types and the model");
    };
    let parts: Vec<&str> = rest.split('/').collect();
    if parts.contains(&".gitattributes") {
        return Some("is an attributes file");
    }
    if parts.contains(&".cargo") {
        return Some("is cargo configuration");
    }
    if parts.iter().any(|p| p.starts_with('.') || p.is_empty()) {
        return Some("is hidden");
    }
    if parts.last() == Some(&"build.rs") {
        return Some("is a build script");
    }
    match parts.as_slice() {
        ["Cargo.toml"] => None,
        ["src" | "tests", .., file] if Path::new(file).extension().is_some_and(|e| e == "rs") => {
            None
        }
        _ => Some("is not the manifest or a Rust source under src/ or tests/"),
    }
}

struct Import {
    repo: PathBuf,
    domain: String,
    model: String,
    mirror: Mirror,
    root: String,
}

pub fn run(name: &str) -> Result<(String, bool), String> {
    let repo = repo()?;
    if let Some(pid) = held::running_gate(&repo)? {
        return Err(format!(
            "IMPORT REFUSED: a gate (pid {pid}) is running in {}; nothing applied",
            repo.display()
        ));
    }
    let lane = Lane::of(name)?;
    run_at(&repo, &lane, name).map_err(|refusal| with_brief(&repo, &lane, name, refusal))
}

/// A refusal with the follow-up brief written beside the lane, for the root to send unedited.
fn with_brief(repo: &Path, lane: &Lane, name: &str, refusal: String) -> String {
    if !refusal.ends_with(refusal::REFUSED) {
        return refusal;
    }
    let exported = fs::read_to_string(lane.export_root()).unwrap_or_default();
    let head = output(host_git(repo).args(["rev-parse", "--short", "HEAD"])).unwrap_or_default();
    let text = refusal::brief(name, exported.trim(), head.trim(), &refusal);
    let path = lane.dir.join(refusal::BRIEF);
    match fs::write(&path, text) {
        Ok(()) => format!("{refusal}\nrefusal brief: {}", path.display()),
        Err(error) => format!("{refusal}\nno refusal brief: {}: {error}", path.display()),
    }
}

fn run_at(repo: &Path, lane: &Lane, name: &str) -> Result<(String, bool), String> {
    let branch = output(host_git(repo).args(["branch", "--show-current"]))?;
    let dirty = output(host_git(repo).args(["status", "--porcelain", "--untracked-files=no"]))?;
    if branch.trim().is_empty() || !dirty.trim().is_empty() {
        return Err("check out the lane branch, with nothing uncommitted, first".to_owned());
    }
    let scratch = Scratch(lane.dir.join("import"));
    let _ = fs::remove_dir_all(&scratch.0);
    fs::create_dir_all(&scratch.0).map_err(|e| e.to_string())?;
    let max_mb = match std::env::var("CLEANROOM_MIRROR_MAX_MB") {
        Ok(mb) => mb
            .parse()
            .map_err(|e| format!("CLEANROOM_MIRROR_MAX_MB={mb}: {e}"))?,
        Err(_) => MIRROR_MAX_MB,
    };
    let mirror = Mirror::of(lane, &scratch.0.join("export.git"), max_mb)?;
    let roots = mirror.lines(&["rev-list", "--max-parents=0", "main"])?;
    let exported = fs::read_to_string(lane.export_root())
        .map_err(|e| format!("{}: {e}", lane.export_root().display()))?;
    if roots.as_slice() != [exported.trim()] {
        return Err(format!(
            "the export's history doesn't start at its export commit {}",
            exported.trim()
        ));
    }
    let import = Import {
        domain: name.to_owned(),
        model: format!("crates/clean/{}", name.replace('-', "_")),
        root: exported.trim().to_owned(),
        repo: repo.to_owned(),
        mirror,
    };
    let mut out = String::new();
    let commits = import.commits(&mut out)?;
    import.rules(&scratch.0.join("head"), &mut out)?;
    import.names(&mut out)?;
    import.mirror_scan(&mut out)?;
    import.apply(&scratch.0, commits, &mut out)
}

fn refuse(out: &str, why: &str) -> Result<(), String> {
    Err(format!("{out}{why}{}", refusal::REFUSED))
}

impl Import {
    fn commits(&self, out: &mut String) -> Result<usize, String> {
        if !self
            .mirror
            .text(&["rev-list", "--merges", "main"])?
            .trim()
            .is_empty()
        {
            return Err("the export holds a merge commit".to_owned());
        }
        let commits =
            self.mirror
                .lines(&["rev-list", "--reverse", &format!("{}..main", self.root)])?;
        if commits.is_empty() {
            return Err("no commits after the export's".to_owned());
        }
        let mut refused_any = false;
        for c in &commits {
            let subject = self.mirror.text(&["log", "-1", "--format=%s", c])?;
            let short = c.get(..9).unwrap_or(c);
            for line in self.mirror.lines(&[
                "diff-tree",
                "-r",
                "--no-commit-id",
                "--no-renames",
                "--raw",
                c,
            ])? {
                let (meta, path) = line.split_once('\t').unwrap_or((&line, ""));
                let mode = meta.split_whitespace().nth(1).unwrap_or_default();
                if let Some(why) = refused(path, &self.model) {
                    let _ = writeln!(out, "refused {short} {}: {path} {why}", subject.trim());
                    refused_any = true;
                }
                if matches!(mode, "120000" | "160000") {
                    let _ = writeln!(
                        out,
                        "refused {short} {}: {path} is a symlink or submodule",
                        subject.trim()
                    );
                    refused_any = true;
                }
            }
            let role =
                self.mirror
                    .text(&["log", "-1", "--format=%(trailers:key=Role,valueonly)", c])?;
            if role.trim() != "implementer" {
                let _ = writeln!(
                    out,
                    "refused {short} {}: no 'Role: implementer' trailer",
                    subject.trim()
                );
                refused_any = true;
            }
        }
        if refused_any {
            refuse(out, "a commit reaches outside the clean crates")?;
        }
        Ok(commits.len())
    }

    fn rules(&self, head: &Path, out: &mut String) -> Result<(), String> {
        unpack(&self.mirror, "main", &["crates"], head)?;
        fs::copy(self.repo.join("Cargo.toml"), head.join("Cargo.toml"))
            .map_err(|e| e.to_string())?;
        let found = rules::check(head, &rules::Policy::load(&self.repo)?)?;
        for finding in &found {
            let _ = writeln!(out, "{finding}");
        }
        if !found.is_empty() {
            refuse(
                out,
                &format!("the code rules refuse {} things", found.len()),
            )?;
        }
        out.push_str("import: the code rules pass\n");
        Ok(())
    }

    fn names(&self, out: &mut String) -> Result<(), String> {
        let (lex, allow) = vocabulary(&self.repo)?;
        let changed = self.mirror.lines(&[
            "diff",
            "--name-only",
            "--no-renames",
            "--diff-filter=d",
            &self.root,
            "main",
            "--",
            "crates/clean",
        ])?;
        let mut added = 0usize;
        for path in &changed {
            let head = self.mirror.show("main", path).unwrap_or_default();
            let start = self.mirror.show(&self.root, path);
            for f in scan::added(&lex, &allow, path, start.as_deref(), &head) {
                let _ = writeln!(
                    out,
                    "scan: {}:{}: {}: {}",
                    f.path, f.line, f.class, f.detail
                );
                added = added.saturating_add(1);
            }
        }
        if added > 0 {
            refuse(
                out,
                &format!("the name scan finds {added} hits the export's start doesn't hold"),
            )?;
        }
        let _ = writeln!(
            out,
            "import: the name scan finds nothing new in {} changed files",
            changed.len()
        );
        Ok(())
    }

    fn model_sources(&self, rev: &str) -> Result<Vec<(String, String)>, String> {
        let files = self
            .mirror
            .lines(&["ls-tree", "-r", "--name-only", rev, "--", &self.model])?;
        Ok(files
            .into_iter()
            .filter(|f| Path::new(f).extension().is_some_and(|e| e == "rs"))
            .filter_map(|f| self.mirror.show(rev, &f).map(|text| (f, text)))
            .collect())
    }

    fn mirror_scan(&self, out: &mut String) -> Result<(), String> {
        let show =
            |path: &str| output(host_git(&self.repo).args(["show", &format!("HEAD:{path}")]));
        let spec_path = format!("docs/behaviours/{}.md", self.domain);
        let spec = show(&spec_path)
            .map_err(|_| format!("no spec {spec_path} on the branch; nothing applied"))?;
        let decode = show(
            &Path::new(&spec_path)
                .with_extension("decode.md")
                .display()
                .to_string(),
        )
        .unwrap_or_default();
        let (lex, _) = vocabulary(&self.repo)?;
        let entry_points = |rev: &str| -> Result<Vec<(String, String)>, String> {
            let mut failed = false;
            let (found, _) = mirror::check(
                &lex,
                &spec_path,
                &spec,
                &decode,
                &self.model_sources(rev)?,
                &mut failed,
            );
            Ok(found
                .into_iter()
                .filter(|f| f.class == Class::EntryPoint)
                .map(|f| (f.path, f.detail))
                .collect())
        };
        let start = entry_points(&self.root)?;
        let new: Vec<_> = entry_points("main")?
            .into_iter()
            .filter(|f| !start.contains(f))
            .collect();
        for (path, detail) in &new {
            let _ = writeln!(out, "mirror: {path}: {detail}");
        }
        if !new.is_empty() {
            refuse(
                out,
                "a new function opens with an entry whose source is one routine",
            )?;
        }
        out.push_str("import: the mirror scan finds no new single-routine function\n");
        Ok(())
    }

    fn repo_git(&self) -> Command {
        host_git(&self.repo)
    }

    fn cargo(&self) -> Command {
        let mut cmd = Command::new("cargo");
        cmd.current_dir(&self.repo);
        cmd
    }

    fn head(&self) -> Result<String, String> {
        Ok(output(self.repo_git().args(["rev-parse", "HEAD"]))?
            .trim()
            .to_owned())
    }

    fn apply(
        &self,
        scratch: &Path,
        commits: usize,
        out: &mut String,
    ) -> Result<(String, bool), String> {
        let before = self.head()?;
        self.scaffold(out)?;
        self.owners(out)?;
        let scaffolded = self.head()?;
        let patches = self
            .mirror
            .git()
            .args(["format-patch", "--no-textconv", "--no-ext-diff", "--stdout"])
            .arg(format!("{}..main", self.root))
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let stdout = patches.stdout.ok_or("git format-patch gave no output")?;
        let applied = self
            .repo_git()
            .args(["am", "-q", "--3way", "--include=crates/clean/types/*"])
            .arg(format!("--include={}/*", self.model))
            .stdin(stdout)
            .status()
            .map_err(|e| e.to_string())?
            .success();
        if !applied {
            let _ = self.repo_git().args(["am", "--abort"]).status();
            return Err(format!(
                "{out}a patch didn't apply; the branch is at {scaffolded}"
            ));
        }
        self.applied(&before, &scaffolded, out)?;
        self.clippy(scratch, &before, commits, out)
    }

    /// Commits the clean crates the branch lacks as the export's start holds them, and a new
    /// model's registration in `deny.toml` and `domains.toml`, so its branch passes the
    /// dependency rules without hand edits.
    fn scaffold(&self, out: &mut String) -> Result<(), String> {
        let missing: Vec<&str> = ["crates/clean/types", self.model.as_str()]
            .into_iter()
            .filter(|dir| !self.repo.join(dir).join("Cargo.toml").exists())
            .collect();
        if !missing.is_empty() {
            unpack(&self.mirror, &self.root, &missing, &self.repo)?;
            output(
                self.cargo()
                    .args(["metadata", "-q", "--offline", "--format-version", "1"]),
            )?;
            let mut registered: Vec<&str> = Vec::new();
            if missing.contains(&self.model.as_str()) {
                self.register()?;
                registered.extend([DENY, PLAN]);
            }
            output(
                self.repo_git()
                    .arg("add")
                    .arg("--")
                    .args(&missing)
                    .args(&registered)
                    .arg("Cargo.lock"),
            )?;
            output(self.repo_git().args([
                "commit",
                "-q",
                "-m",
                &format!(
                    "Clean room: the empty clean crates for {}, as exported and registered [exact]",
                    self.domain
                ),
            ]))?;
            let _ = writeln!(out, "import: scaffold committed for {}", missing.join(" "));
            if !registered.is_empty() {
                let _ = writeln!(
                    out,
                    "import: registered the model in {}",
                    registered.join(" and ")
                );
            }
        }
        Ok(())
    }

    /// Registers the model in `deny.toml` and `domains.toml`, writing neither unless both read.
    fn register(&self) -> Result<(), String> {
        let read = |path: &str| {
            fs::read_to_string(self.repo.join(path)).map_err(|e| format!("{path}: {e}"))
        };
        let krate = self.model.trim_start_matches("crates/clean/");
        let edits = [
            (DENY, register_deny(&read(DENY)?, krate)?),
            (PLAN, register_model(&read(PLAN)?, &self.domain)?),
        ];
        for (path, text) in edits {
            fs::write(self.repo.join(path), text).map_err(|e| format!("{path}: {e}"))?;
        }
        Ok(())
    }

    /// Names the rule owners file the gate needs and the branch lacks, with the spec's
    /// Parameter entries it must cover: the owner of each rule is a reviewed choice.
    fn owners(&self, out: &mut String) -> Result<(), String> {
        let path = format!("{OWNERS}/{}.toml", self.domain);
        let spec = format!("docs/behaviours/{}.md", self.domain);
        let text = fs::read_to_string(self.repo.join(&spec)).map_err(|e| format!("{spec}: {e}"))?;
        let entries = parameter_entries(&text);
        if !entries.is_empty() && !self.repo.join(&path).exists() {
            let _ = writeln!(
                out,
                "import: add {path}, an owner for each rule of the Parameter entries {}",
                entries.join(", ")
            );
        }
        Ok(())
    }

    /// Checks what `git am` left: no path outside the clean crates, and the code rules over the
    /// branch's crates as applied, since a three-way merge can leave other code than the export
    /// holds. On a refusal the branch goes back to BEFORE.
    fn applied(&self, before: &str, scaffolded: &str, out: &mut String) -> Result<(), String> {
        let outside: Vec<String> =
            output(
                self.repo_git()
                    .args(["diff", "--name-only", scaffolded, "HEAD"]),
            )?
            .lines()
            .filter(|p| refused(p, &self.model).is_some())
            .map(str::to_owned)
            .collect();
        let found = rules::check(&self.repo, &rules::Policy::load(&self.repo)?)?;
        if outside.is_empty() && found.is_empty() {
            return Ok(());
        }
        output(self.repo_git().args(["reset", "-q", "--hard", before]))?;
        for finding in &found {
            let _ = writeln!(out, "{finding}");
        }
        if !outside.is_empty() {
            let _ = writeln!(
                out,
                "applied changes outside the clean crates: {}",
                outside.join(" ")
            );
        }
        Err(format!(
            "{out}the applied branch fails the checks; nothing applied"
        ))
    }

    /// Writes the applied branch's clean crates, and the files an export of each one's domain
    /// carries, into DIR at their paths, as a workspace of its own with the allow-listed
    /// registry crates vendored beside them, and returns the crates' package names.
    fn candidate(&self, dir: &Path) -> Result<Vec<String>, String> {
        let head = self.head()?;
        let branch = Mirror(self.repo.clone());
        unpack(&branch, &head, &["crates/clean"], dir)?;
        let mut packages = Vec::new();
        for entry in fs::read_dir(dir.join("crates/clean")).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.join("Cargo.toml").exists()
                && let Some(name) = path.file_name()
            {
                packages.push(name.to_string_lossy().into_owned());
            }
        }
        packages.sort();
        let carried: std::collections::BTreeSet<String> = packages
            .iter()
            .filter(|p| *p != "types")
            .flat_map(|p| export::entries(&export::domain_of(p), export::Role::Implementer))
            .filter(|path| !path.starts_with("crates/clean/"))
            .collect();
        let carried: Vec<&str> = carried.iter().map(String::as_str).collect();
        unpack(&branch, &head, &carried, dir)?;
        export::manifest(&self.repo, &head, &packages, dir)?;
        export::vendor(&self.repo, &head, dir)?;
        Ok(packages)
    }

    /// Runs cargo with ARGS on the candidate workspace in the box, never on the host: a build
    /// script or proc macro the commits hold runs there, with no network, the candidate
    /// read-only and only the target folder writable. Cargo builds `--frozen` from the vendored
    /// crates, and its home is the box's own `/tmp`, so it needs nothing of the host's.
    fn cargo_boxed(
        &self,
        scratch: &Path,
        env: &[(&str, &str)],
        args: &[&str],
    ) -> Result<std::process::Output, String> {
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        let (candidate, target) = (scratch.join("candidate"), scratch.join("target"));
        fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        let mut cell = Sandbox::bare(&candidate, &self.repo, scratch)?;
        cell.mount(&candidate, &candidate, false)?;
        cell.mount(&target, &target, true)?;
        cell.env("CARGO_TARGET_DIR", &target.display().to_string());
        for (key, value) in env {
            cell.env(key, value);
        }
        let name = format!(
            "cleanroom-import-{}-{}",
            std::process::id(),
            RUNS.fetch_add(1, Ordering::Relaxed)
        );
        let mut command = vec!["cargo"];
        command.extend(args);
        cell.command(&name, &command)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| e.to_string())
    }

    fn clippy(
        &self,
        scratch: &Path,
        before: &str,
        commits: usize,
        out: &mut String,
    ) -> Result<(String, bool), String> {
        let package = self.model.trim_start_matches("crates/clean/");
        run::image(&self.repo)?;
        let packages = self.candidate(&scratch.join("candidate"))?;
        let conf = scratch.join("candidate/crates/clean").display().to_string();
        let capability = self.cargo_boxed(
            scratch,
            &[("CLIPPY_CONF_DIR", &conf)],
            &[
                &[
                    "clippy",
                    "--frozen",
                    "-p",
                    "types",
                    "-p",
                    package,
                    "--all-targets",
                    "--no-deps",
                    "--",
                ][..],
                CAPABILITY,
            ]
            .concat(),
        )?;
        if !capability.status.success() {
            out.push_str(&errors(&capability.stderr));
            output(self.repo_git().args(["reset", "-q", "--hard", before]))?;
            return Err(format!(
                "{out}the capability rule refused the export's crates; nothing applied"
            ));
        }
        let mut args = vec![
            "clippy",
            "--frozen",
            "--keep-going",
            "--all-targets",
            "--no-deps",
        ];
        for p in &packages {
            args.extend(["-p", p]);
        }
        args.extend(["--", "-D", "warnings"]);
        let lint = self.cargo_boxed(scratch, &[], &args)?;
        let applied = format!(
            "{}..{}",
            before.get(..9).unwrap_or(before),
            self.head()?.get(..9).unwrap_or_default()
        );
        if !lint.status.success() {
            out.push_str("IMPORT CLIPPY FAIL\n");
            out.push_str(&errors(&lint.stderr));
            let _ = writeln!(
                out,
                "the patches are applied ({applied}): commit a mechanical fix as the root, or git reset --hard {before} and send the change back"
            );
            return Ok((std::mem::take(out), true));
        }
        let _ = writeln!(out, "IMPORT OK {commits} commits, {applied}");
        Ok((std::mem::take(out), false))
    }
}

fn errors(stderr: &[u8]) -> String {
    let mut out = String::new();
    for line in String::from_utf8_lossy(stderr)
        .lines()
        .filter(|l| l.starts_with("error") || l.starts_with("warning") || l.contains("-->"))
        .take(20)
    {
        let _ = writeln!(out, "{line}");
    }
    out
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{
        Import, Mirror, git_breaches, parameter_entries, refused, register_deny, register_model,
        run_at,
    };
    use crate::process::{Lane, git, output};

    const MODEL: &str = "crates/clean/world_haze";

    #[test]
    fn a_patch_may_touch_only_the_sources_and_manifests_of_the_shared_types_and_its_model() {
        for path in [
            "crates/clean/types/src/lib.rs",
            "crates/clean/types/Cargo.toml",
            "crates/clean/world_haze/Cargo.toml",
            "crates/clean/world_haze/src/lib.rs",
            "crates/clean/world_haze/src/motion/step.rs",
            "crates/clean/world_haze/tests/vectors.rs",
        ] {
            assert_eq!(refused(path, MODEL), None, "{path}");
        }
        for path in [
            "crates/clean/world_hazel/src/lib.rs",
            "crates/clean/samus_movement/src/lib.rs",
            "crates/vector_file/src/lib.rs",
            "docs/behaviours/world-haze.md",
            "Cargo.toml",
            ".cargo/config.toml",
            "crates/clean/world_haze/.cargo/config.toml",
            "crates/clean/world_haze/.gitattributes",
            "crates/clean/world_haze/src/.gitattributes",
            "crates/clean/world_haze/build.rs",
            "crates/clean/world_haze/src/build.rs",
            "crates/clean/world_haze/src/.hidden.rs",
            "crates/clean/world_haze/src/lib.txt",
            "crates/clean/world_haze/benches/b.rs",
            "crates/clean/world_haze/Cargo.lock",
        ] {
            assert!(refused(path, MODEL).is_some(), "{path}");
        }
    }

    /// An export of `world-haze` with its lane folder and a lane branch to import onto, all in
    /// one temporary folder that is removed on drop.
    struct Round {
        base: PathBuf,
        lane: Lane,
        repo: PathBuf,
    }

    impl Drop for Round {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }

    fn run(dir: &Path, args: &[&str]) -> String {
        output(git(dir).args(args)).unwrap()
    }

    fn write(dir: &Path, path: &str, text: &str) {
        let target = dir.join(path);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, text).unwrap();
    }

    impl Round {
        fn new(tag: &str) -> Self {
            let base =
                std::env::temp_dir().join(format!("cleanroom-import-{tag}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&base);
            let lane = Lane {
                export: base.join("world-haze"),
                dir: base.join("world-haze.lane"),
            };
            let repo = base.join("repo");
            for dir in [&lane.export, &lane.dir, &repo] {
                fs::create_dir_all(dir).unwrap();
            }
            for dir in [&lane.dir, &repo] {
                run(dir, &["init", "-q", "--template=", "-b", "main"]);
            }
            // The import commits with the host repository's identity; give this one its own, so
            // the test needs no global git configuration.
            for (key, value) in [("user.name", "lane"), ("user.email", "lane@invalid")] {
                run(&repo, &["config", key, value]);
            }
            crate::export::init(&lane.export).unwrap();
            lane.record_git().unwrap();
            for krate in ["types", "world_haze"] {
                let manifest = format!("[package]\nname = \"{krate}\"\n");
                write(
                    &lane.export,
                    &format!("crates/clean/{krate}/Cargo.toml"),
                    &manifest,
                );
                write(
                    &lane.export,
                    &format!("crates/clean/{krate}/src/lib.rs"),
                    "//! A crate.\n",
                );
            }
            run(&lane.export, &["add", "-A"]);
            run(
                &lane.export,
                &["commit", "-q", "-m", "Clean-room export: world-haze"],
            );
            fs::write(
                lane.export_root(),
                run(&lane.export, &["rev-parse", "HEAD"]),
            )
            .unwrap();
            write(&repo, "README.md", "lane\n");
            run(&repo, &["add", "-A"]);
            run(&repo, &["commit", "-q", "-m", "lane"]);
            Self { base, lane, repo }
        }

        fn commit(&self, message: &str) {
            run(&self.lane.export, &["add", "-A"]);
            run(&self.lane.export, &["commit", "-q", "-m", message]);
        }

        /// The import's refusal, after checking it applied nothing.
        fn refusal(&self) -> String {
            let before = run(&self.repo, &["rev-parse", "HEAD"]);
            let result = run_at(&self.repo, &self.lane, "world-haze");
            assert_eq!(run(&self.repo, &["rev-parse", "HEAD"]), before);
            assert_eq!(run(&self.repo, &["status", "--porcelain"]), "");
            result.expect_err("the import was refused")
        }
    }

    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &to.join(entry.file_name()));
            } else {
                fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
            }
        }
    }

    const TRAILER: &str = "model: a change\n\nRole: implementer";

    #[test]
    fn the_import_refuses_a_commit_outside_the_model() {
        let round = Round::new("outside");
        write(
            &round.lane.export,
            "docs/behaviours/world-haze.md",
            "changed\n",
        );
        round.commit(TRAILER);
        assert!(
            round
                .refusal()
                .contains("docs/behaviours/world-haze.md is outside")
        );
    }

    #[test]
    fn the_import_refuses_a_symlink() {
        let round = Round::new("symlink");
        std::os::unix::fs::symlink(
            "/etc/passwd",
            round.lane.export.join(MODEL).join("src/link.rs"),
        )
        .unwrap();
        round.commit(TRAILER);
        assert!(
            round
                .refusal()
                .contains("src/link.rs is a symlink or submodule")
        );
    }

    #[test]
    fn the_import_refuses_a_submodule() {
        let round = Round::new("submodule");
        let head = run(&round.lane.export, &["rev-parse", "HEAD"]);
        let entry = format!("160000,{},{MODEL}/src/sub", head.trim());
        run(
            &round.lane.export,
            &["update-index", "--add", "--cacheinfo", &entry],
        );
        run(&round.lane.export, &["commit", "-q", "-m", TRAILER]);
        assert!(
            round
                .refusal()
                .contains("src/sub is a symlink or submodule")
        );
    }

    #[test]
    fn the_import_refuses_a_commit_without_the_role_trailer() {
        let round = Round::new("trailer");
        write(
            &round.lane.export,
            &format!("{MODEL}/src/lib.rs"),
            "//! Changed.\n",
        );
        round.commit("model: a change");
        assert!(round.refusal().contains("no 'Role: implementer' trailer"));
    }

    #[test]
    fn the_import_refuses_an_attributes_file() {
        let round = Round::new("attributes");
        write(
            &round.lane.export,
            &format!("{MODEL}/.gitattributes"),
            "*.rs -diff\n",
        );
        round.commit(TRAILER);
        assert!(
            round
                .refusal()
                .contains("/.gitattributes is an attributes file")
        );
    }

    #[test]
    fn the_import_refuses_a_build_script_an_attributes_file_hides() {
        let round = Round::new("build");
        write(
            &round.lane.export,
            &format!("{MODEL}/.gitattributes"),
            "build.rs export-ignore\n",
        );
        write(
            &round.lane.export,
            &format!("{MODEL}/build.rs"),
            "fn main() {}\n",
        );
        round.commit(TRAILER);
        assert!(round.refusal().contains("/build.rs is a build script"));
    }

    #[test]
    fn the_import_refuses_a_hidden_file() {
        let round = Round::new("hidden");
        write(
            &round.lane.export,
            &format!("{MODEL}/src/.hidden.rs"),
            "fn f() {}\n",
        );
        round.commit(TRAILER);
        assert!(round.refusal().contains("src/.hidden.rs is hidden"));
    }

    #[test]
    fn the_import_refuses_a_history_that_does_not_start_at_the_export() {
        let round = Round::new("root");
        run(
            &round.lane.export,
            &["checkout", "-q", "--orphan", "forged"],
        );
        round.commit(TRAILER);
        run(&round.lane.export, &["branch", "-q", "-M", "main"]);
        assert!(
            round
                .refusal()
                .contains("doesn't start at its export commit")
        );
    }

    #[test]
    fn the_import_refuses_an_export_whose_git_holds_more_than_a_session_leaves() {
        let round = Round::new("breach");
        write(
            &round.lane.export,
            &format!("{MODEL}/src/lib.rs"),
            "//! Changed.\n",
        );
        round.commit(TRAILER);
        let git = round.lane.export.join(".git");
        assert_eq!(git_breaches(&round.lane).unwrap(), Vec::<String>::new());
        for (made, found) in [
            ("hooks/post-checkout", "is not the empty exported folder"),
            ("info/attributes", "is not the empty exported folder"),
            (
                "hooks/sub/post-checkout",
                "is not the empty exported folder",
            ),
            ("config.worktree", "is not git's"),
            ("commondir", "is not git's"),
            ("packed-refs", "is not git's"),
            ("objects/info/alternates", "points git elsewhere"),
        ] {
            write(&git, made, "x\n");
            let refusal = round.refusal();
            assert!(refusal.contains(found), "{made}: {refusal}");
            let _ = fs::remove_file(git.join(made));
        }
        let _ = fs::remove_dir(git.join("hooks/sub"));
        let config = fs::read(git.join("config")).unwrap();
        write(&git, "config", "[core]\n\tfsmonitor = /bin/true\n");
        assert!(
            round
                .refusal()
                .contains("is not the exported configuration")
        );
        fs::write(git.join("config"), &config).unwrap();
        let moved = round.base.join("moved-git");
        fs::rename(&git, &moved).unwrap();
        copy(&moved, &git);
        assert!(
            round
                .refusal()
                .contains("is not the folder `cleanroom export` made")
        );
        fs::remove_dir_all(&git).unwrap();
        fs::rename(&moved, &git).unwrap();
        std::os::unix::fs::symlink("/etc", git.join("refs/link")).unwrap();
        assert!(round.refusal().contains("is not a file or folder"));
        fs::remove_file(git.join("refs/link")).unwrap();
        let nested = round.lane.export.join(MODEL).join("src");
        for (made, folder) in [("target/x/.git", true), ("src/.git", false)] {
            let path = round.lane.export.join(MODEL).join(made);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            if folder {
                fs::create_dir(&path).unwrap();
            } else {
                fs::write(&path, "gitdir: /etc\n").unwrap();
            }
            let refusal = round.refusal();
            assert!(
                refusal.contains(&format!("{} is a .git other than", path.display())),
                "{made}: {refusal}"
            );
            let _ = fs::remove_dir(&path).or_else(|_| fs::remove_file(&path));
        }
        std::os::unix::fs::symlink("/etc", nested.join(".git")).unwrap();
        assert!(round.refusal().contains("is a .git other than"));
    }

    #[test]
    fn the_mirror_refuses_objects_over_its_cap() {
        let round = Round::new("cap");
        let mut state = 0x2545_f491_u32;
        let noise: String = (0..3 << 20)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                char::from(b'a'.saturating_add(u8::try_from(state % 26).unwrap_or(0)))
            })
            .collect();
        write(&round.lane.export, &format!("{MODEL}/src/big.rs"), &noise);
        round.commit(TRAILER);
        let over = Mirror::of(&round.lane, &round.base.join("small.git"), 1);
        let under = Mirror::of(&round.lane, &round.base.join("large.git"), 1024);
        assert!(
            over.err()
                .is_some_and(|e| e.contains("over CLEANROOM_MIRROR_MAX_MB=1"))
        );
        assert!(under.is_ok());
    }

    #[test]
    fn the_code_rules_read_what_an_attributes_file_would_leave_out_of_an_archive() {
        let round = Round::new("archive");
        write(
            &round.lane.export,
            &format!("{MODEL}/.gitattributes"),
            "build.rs export-ignore\n",
        );
        write(
            &round.lane.export,
            &format!("{MODEL}/build.rs"),
            "fn main() {}\n",
        );
        round.commit(TRAILER);
        let mirror = Mirror::of(&round.lane, &round.base.join("mirror.git"), 1024).unwrap();
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .unwrap();
        let import = Import {
            repo: repo.to_owned(),
            domain: "world-haze".to_owned(),
            model: MODEL.to_owned(),
            mirror,
            root: String::new(),
        };
        let mut out = String::new();
        let refusal = import
            .rules(&round.base.join("head"), &mut out)
            .unwrap_err();
        assert!(refusal.contains("build.rs"), "{refusal}");
    }

    #[test]
    fn the_code_rules_run_again_on_the_applied_branch() {
        let round = Round::new("applied");
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .unwrap();
        for path in ["Cargo.toml", "tools/cleanroom/allowed_deps.txt"] {
            write(
                &round.repo,
                path,
                &fs::read_to_string(repo.join(path)).unwrap(),
            );
        }
        run(&round.repo, &["add", "-A"]);
        run(&round.repo, &["commit", "-q", "-m", "trusted"]);
        let before = run(&round.repo, &["rev-parse", "HEAD"]);
        write(&round.repo, &format!("{MODEL}/build.rs"), "fn main() {}\n");
        run(&round.repo, &["add", "-A"]);
        run(&round.repo, &["commit", "-q", "-m", "applied"]);
        let applied = run(&round.repo, &["rev-parse", "HEAD"]);
        let import = Import {
            repo: round.repo.clone(),
            domain: "world-haze".to_owned(),
            model: MODEL.to_owned(),
            mirror: Mirror::of(&round.lane, &round.base.join("mirror.git"), 1024).unwrap(),
            root: String::new(),
        };
        let mut out = String::new();
        let refusal = import
            .applied(before.trim(), applied.trim(), &mut out)
            .unwrap_err();
        assert!(refusal.contains("build.rs"), "{refusal}");
        assert_eq!(run(&round.repo, &["rev-parse", "HEAD"]), before);
    }

    /// The workspace's own copy of PATH.
    fn trunk(path: &str) -> String {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .unwrap();
        fs::read_to_string(repo.join(path)).unwrap()
    }

    /// The wrappers of the deny.toml row for KRATE.
    fn wrappers_of(deny: &str, krate: &str) -> Vec<String> {
        let rules: toml::Table = toml::from_str(deny).unwrap();
        let rows = rules["bans"]["deny"].as_array().unwrap();
        let row = rows
            .iter()
            .find(|r| r["crate"].as_str() == Some(krate))
            .unwrap_or_else(|| panic!("no row for {krate}"));
        row["wrappers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w.as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn a_new_model_takes_its_deny_rows_as_the_file_orders_them() {
        let before = trunk("deny.toml");
        let after = register_deny(&before, "world_fog").unwrap();
        let mut types = wrappers_of(&before, "types");
        types.push("world_fog".to_owned());
        assert_eq!(wrappers_of(&after, "types"), types);
        let mut vectors = wrappers_of(&before, "vector_file");
        vectors.push("world_fog".to_owned());
        vectors.sort();
        assert_eq!(wrappers_of(&after, "vector_file"), vectors);
        assert_eq!(wrappers_of(&after, "world_fog"), ["game", "verify"]);
        let own = "  { crate = \"world_fog\", wrappers = [\"game\", \"verify\"], reason = \"MODEL §5: a model depends on types only\" },";
        let (old, new): (Vec<&str>, Vec<&str>) =
            (before.lines().collect(), after.lines().collect());
        let at = new.iter().position(|l| *l == own).unwrap();
        assert!(new[at + 1].starts_with("  { crate = \"vector_file\""));
        let changed =
            |l: &&str| l.contains("crate = \"types\"") || l.contains("crate = \"vector_file\"");
        let kept = |lines: &[&str]| -> Vec<String> {
            lines
                .iter()
                .filter(|l| !changed(l) && **l != own)
                .map(|l| (*l).to_owned())
                .collect()
        };
        assert_eq!(kept(&new), kept(&old));
        assert_eq!(new.len(), old.len() + 1);
        assert_eq!(register_deny(&after, "world_fog").unwrap(), after);
    }

    #[test]
    fn a_model_already_registered_keeps_its_deny_rows() {
        let before = trunk("deny.toml");
        assert_eq!(register_deny(&before, "world_shaft_entry").unwrap(), before);
        assert!(register_deny("[bans]\ndeny = []\n", "world_fog").is_err());
    }

    #[test]
    fn a_new_model_takes_a_plan_entry_after_the_last_one() {
        let before = trunk("docs/architecture/domains.toml");
        let after = register_model(&before, "world-fog").unwrap();
        let last = before.rfind("[[model]]\n").unwrap();
        let end = last + before[last..].find("\n\n").unwrap() + 2;
        assert_eq!(
            after,
            format!(
                "{}[[model]]\nname = \"world-fog\"\n\n{}",
                &before[..end],
                &before[end..]
            )
        );
        let plan: toml::Table = toml::from_str(&after).unwrap();
        let models = plan["model"].as_array().unwrap();
        assert_eq!(models.last().unwrap()["name"].as_str(), Some("world-fog"));
        assert_eq!(register_model(&after, "world-fog").unwrap(), after);
        assert!(register_model("[[domain]]\nname = \"x\"\n", "world-fog").is_err());
    }

    #[test]
    fn the_parameter_entries_are_the_headings_whose_switch_is_a_parameter() {
        let spec = "### Drifts (rule)\n- switch: none\n\n### Thickens\n- switch: **Parameter** depth\n\n### Fades\n- switch: parameter\n- switch: parameter\n### Lone\n";
        assert_eq!(parameter_entries(spec), ["Thickens", "Fades"]);
    }

    const DENY_RULES: &str = "[bans]\ndeny = [\n  { crate = \"types\", wrappers = [\"game\", \"world_quake\"] },\n  { crate = \"world_quake\", wrappers = [\"game\", \"verify\"] },\n  { crate = \"vector_file\", wrappers = [\"world_quake\"] },\n]\n";
    const PLAN: &str = "[[model]]\nname = \"world-quake\"\n\n[[domain]]\nname = \"world\"\n";

    #[test]
    fn the_scaffold_registers_a_new_model_and_names_the_owners_file_it_lacks() {
        let round = Round::new("scaffold");
        write(
            &round.repo,
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/clean/*\"]\nresolver = \"3\"\n",
        );
        write(&round.repo, "deny.toml", DENY_RULES);
        write(&round.repo, "docs/architecture/domains.toml", PLAN);
        write(
            &round.repo,
            "docs/behaviours/world-haze.md",
            "# World haze\n\n### Thickens\n- switch: parameter\n\n### Clears\n- switch: parameter\n",
        );
        run(&round.repo, &["add", "-A"]);
        run(&round.repo, &["commit", "-q", "-m", "trusted"]);
        let root = run(&round.lane.export, &["rev-parse", "HEAD"])
            .trim()
            .to_owned();
        let import = Import {
            repo: round.repo.clone(),
            domain: "world-haze".to_owned(),
            model: MODEL.to_owned(),
            mirror: Mirror::of(&round.lane, &round.base.join("mirror.git"), 1024).unwrap(),
            root,
        };
        let mut out = String::new();
        import.scaffold(&mut out).unwrap();
        import.owners(&mut out).unwrap();
        assert_eq!(run(&round.repo, &["status", "--porcelain"]), "");
        let files = run(&round.repo, &["show", "--name-only", "--format=", "HEAD"]);
        for path in [
            "deny.toml",
            "docs/architecture/domains.toml",
            "Cargo.lock",
            "crates/clean/world_haze/Cargo.toml",
        ] {
            assert!(files.lines().any(|l| l == path), "{path} in {files}");
        }
        let deny = fs::read_to_string(round.repo.join("deny.toml")).unwrap();
        assert_eq!(deny, register_deny(DENY_RULES, "world_haze").unwrap());
        let plan = fs::read_to_string(round.repo.join("docs/architecture/domains.toml")).unwrap();
        assert_eq!(plan, register_model(PLAN, "world-haze").unwrap());
        assert!(
            out.contains("import: add tools/cleanroom/adjusted_rule_owners/world-haze.toml, an owner for each rule of the Parameter entries Thickens, Clears\n"),
            "{out}"
        );
        write(
            &round.repo,
            "tools/cleanroom/adjusted_rule_owners/world-haze.toml",
            "[owners]\n",
        );
        let mut again = String::new();
        import.scaffold(&mut again).unwrap();
        import.owners(&mut again).unwrap();
        assert_eq!(again, "");
    }

    /// The lane branch of ROUND with the trusted files cargo reads, the tools project's files
    /// the relay's `image` runs from, and the clean crates `types` and the model, with FILES
    /// over them, committed as if `git am` had applied them; and an import of it, with the
    /// commit before them.
    fn applied(round: &Round, files: &[(&str, &str)]) -> (Import, String) {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .unwrap();
        let relay = run(
            repo,
            &[
                "ls-files",
                "tools/pyproject.toml",
                "tools/uv.lock",
                "tools/src/sm_tools/__init__.py",
                "tools/src/sm_tools/cleanroom",
            ],
        );
        for path in [
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
            "tools/cleanroom/allowed_deps.txt",
            "crates/clean/.clippy.toml",
        ]
        .into_iter()
        .chain(relay.lines())
        {
            write(
                &round.repo,
                path,
                &fs::read_to_string(repo.join(path)).unwrap(),
            );
        }
        run(&round.repo, &["add", "-A"]);
        run(&round.repo, &["commit", "-q", "-m", "trusted"]);
        let before = run(&round.repo, &["rev-parse", "HEAD"]).trim().to_owned();
        for krate in ["types", "world_haze"] {
            write(
                &round.repo,
                &format!("crates/clean/{krate}/Cargo.toml"),
                &manifest(krate),
            );
            write(
                &round.repo,
                &format!("crates/clean/{krate}/src/lib.rs"),
                "//! A crate.\n",
            );
        }
        for (path, text) in files {
            write(&round.repo, path, text);
        }
        run(&round.repo, &["add", "-A"]);
        run(&round.repo, &["commit", "-q", "-m", "applied"]);
        let import = Import {
            repo: round.repo.clone(),
            domain: "world-haze".to_owned(),
            model: MODEL.to_owned(),
            mirror: Mirror::of(&round.lane, &round.base.join("mirror.git"), 1024).unwrap(),
            root: String::new(),
        };
        (import, before)
    }

    fn found(dir: &Path, name: &str) -> bool {
        fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
            let path = e.path();
            e.file_name() == name || (path.is_dir() && found(&path, name))
        })
    }

    #[test]
    fn the_import_lints_a_model_in_the_box() {
        let round = Round::new("lint");
        let (import, before) = applied(&round, &[]);
        let scratch = round.base.join("scratch");
        fs::create_dir_all(&scratch).unwrap();
        let (clean, failed) = import
            .clippy(&scratch, &before, 1, &mut String::new())
            .unwrap();
        assert!(!failed, "{clean}");
        assert!(clean.contains("IMPORT OK 1 commits"), "{clean}");
        write(
            &round.repo,
            &format!("{MODEL}/src/lib.rs"),
            "//! A crate.\npub fn f() {}\n",
        );
        run(&round.repo, &["commit", "-q", "-am", "undocumented"]);
        let (lint, failed) = import
            .clippy(&scratch, &before, 1, &mut String::new())
            .unwrap();
        assert!(failed, "{lint}");
        assert!(lint.contains("missing documentation"), "{lint}");
    }

    fn manifest(krate: &str) -> String {
        format!(
            "[package]\nname = \"{krate}\"\nversion.workspace = true\nedition.workspace = true\nlicense.workspace = true\npublish.workspace = true\ndescription = \"A crate\"\n\n[lib]\ndoctest = false\n\n[lints]\nworkspace = true\n"
        )
    }

    fn spec_test(domain: &str) -> String {
        format!(
            "//! The spec.\n\n#[test]\nfn the_spec_names_the_domain() {{\n    assert!(include_str!(\"../../../../docs/behaviours/{domain}.md\").contains(\"World\"));\n}}\n"
        )
    }

    #[test]
    fn the_box_lints_crates_whose_tests_include_their_specs() {
        let round = Round::new("spec");
        let (import, before) = applied(
            &round,
            &[
                ("docs/behaviours/world-haze.md", "# World haze\n"),
                (&format!("{MODEL}/tests/spec.rs"), &spec_test("world-haze")),
                ("docs/behaviours/world-mist.md", "# World mist\n"),
                (
                    "crates/clean/world_mist/Cargo.toml",
                    &manifest("world_mist"),
                ),
                ("crates/clean/world_mist/src/lib.rs", "//! A crate.\n"),
                (
                    "crates/clean/world_mist/tests/spec.rs",
                    &spec_test("world-mist"),
                ),
            ],
        );
        let scratch = round.base.join("scratch");
        fs::create_dir_all(&scratch).unwrap();
        let (lint, failed) = import
            .clippy(&scratch, &before, 1, &mut String::new())
            .unwrap();
        assert!(!failed, "{lint}");
        assert!(lint.contains("IMPORT OK 1 commits"), "{lint}");
    }

    /// The capability rule end to end: a model that reads a file or changes an owner, applied,
    /// linted in the box under the real `crates/clean/.clippy.toml`, and taken back.
    #[test]
    fn the_boxed_clippy_refuses_a_model_that_reaches_outside_its_process() {
        for (tag, call, path) in [
            (
                "read",
                "std::fs::read(\"/etc/passwd\").map_or(0, |b| b.len())",
                "std::fs::read",
            ),
            (
                "chown",
                "usize::from(std::os::unix::fs::chown(\"/tmp/x\", Some(0), None).is_ok())",
                "std::os::unix::fs::chown",
            ),
        ] {
            let round = Round::new(&format!("capability-{tag}"));
            let lib = format!(
                "//! A crate.\n\n/// Reaches outside.\n#[must_use]\npub fn reach() -> usize {{\n    {call}\n}}\n"
            );
            let model = format!("{MODEL}/src/lib.rs");
            let (import, before) = applied(&round, &[(&model, &lib)]);
            let scratch = round.base.join("scratch");
            fs::create_dir_all(&scratch).unwrap();
            let refusal = import
                .clippy(&scratch, &before, 1, &mut String::new())
                .unwrap_err();
            assert!(
                refusal.contains("the capability rule refused"),
                "{tag}: {refusal}"
            );
            assert!(
                refusal.contains(&format!("disallowed method `{path}`")),
                "{tag}: {refusal}"
            );
            assert_eq!(run(&round.repo, &["rev-parse", "HEAD"]).trim(), before);
        }
    }

    #[test]
    fn a_build_script_the_rules_miss_runs_in_the_box_and_writes_nothing_on_the_host() {
        let round = Round::new("escape");
        let escaped = round.base.join("escaped");
        let script = format!(
            "//! Writes outside the build.\nfn main() {{\n    let _ = std::fs::write({:?}, \"escaped\");\n    if let Some(out) = std::env::var_os(\"OUT_DIR\") {{\n        let _ = std::fs::write(std::path::Path::new(&out).join(\"ran\"), \"ran\");\n    }}\n}}\n",
            escaped.display().to_string()
        );
        let build = format!("{MODEL}/build.rs");
        let (import, before) = applied(
            &round,
            &[(&build, &script), ("crates/clean/.clippy.toml", "")],
        );
        let scratch = round.base.join("scratch");
        fs::create_dir_all(&scratch).unwrap();
        let (out, failed) = import
            .clippy(&scratch, &before, 1, &mut String::new())
            .unwrap();
        assert!(!failed, "{out}");
        assert!(found(&scratch.join("target"), "ran"), "{out}");
        assert!(!escaped.exists());
    }

    #[test]
    fn host_git_reads_no_attributes_from_outside_the_repository() {
        let round = Round::new("xdg");
        write(&round.base, "xdg/git/attributes", "* export-ignore\n");
        let seen = output(
            crate::process::host_git(&round.repo)
                .env("XDG_CONFIG_HOME", round.base.join("xdg"))
                .args(["check-attr", "export-ignore", "--", "README.md"]),
        )
        .unwrap();
        assert_eq!(seen, "README.md: export-ignore: unspecified\n");
        let isolated = git(&round.repo);
        assert!(
            isolated
                .get_envs()
                .any(|(k, v)| k == "GIT_ATTR_NOSYSTEM" && v == Some("1".as_ref()))
        );
    }
}
