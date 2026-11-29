use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::process::{Lane, git, host_git, inode, output, repo};
use crate::run::{self, Sandbox};
use crate::scan::Class;
use crate::{export, mirror, refusal, rules, scan, vocabulary};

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

    /// Names the rule owners file the adjusted vectors' checks need and the branch lacks, with the spec's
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
mod tests;
