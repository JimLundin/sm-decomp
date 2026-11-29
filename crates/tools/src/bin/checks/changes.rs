//! What a change adds since its base: the base is the merge base of a named commit and `HEAD`,
//! and the change runs from there to the working tree, untracked files included.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io::Read as _;
use std::path::Path;
use std::process::{Command, Stdio};

/// One line a change adds, numbered as the working tree has it.
#[derive(Debug, PartialEq, Eq)]
pub struct Added {
    pub path: String,
    pub line: usize,
    pub text: String,
}

fn rust(path: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|extension| extension == "rs")
}

pub fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .current_dir(root)
        .args(["-c", "core.quotePath=off"])
        .args(args)
        .output()
        .map_err(|e| format!("git {}: {e}", args.join(" ")))?;
    if !output.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|e| format!("git {}: {e}", args.join(" ")))
}

/// The commit the change starts from: the merge base of `base` and `HEAD`.
pub fn merge_base(root: &Path, base: &str) -> Result<String, String> {
    Ok(git(root, &["merge-base", base, "HEAD"])?.trim().to_owned())
}

/// The added lines of a `git diff -U0` patch, numbered in the new file.
pub fn parse_diff(diff: &str) -> Vec<Added> {
    let mut added = Vec::new();
    let mut path: Option<String> = None;
    let mut next = 0_usize;
    let mut header = false;
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            header = true;
            path = None;
        } else if header && let Some(new) = line.strip_prefix("+++ ") {
            path = new.strip_prefix("b/").map(str::to_owned);
        } else if let Some(hunk) = line.strip_prefix("@@ ") {
            header = false;
            next = hunk
                .split(' ')
                .find_map(|range| range.strip_prefix('+'))
                .and_then(|range| range.split(',').next())
                .and_then(|start| start.parse().ok())
                .unwrap_or(0);
        } else if !header && let (Some(text), Some(path)) = (line.strip_prefix('+'), &path) {
            added.push(Added {
                path: path.clone(),
                line: next,
                text: text.to_owned(),
            });
            next = next.saturating_add(1);
        }
    }
    added
}

/// The Rust lines added under `directories` since `base`, in the working tree.
pub fn added(root: &Path, base: &str, directories: &[&str]) -> Result<Vec<Added>, String> {
    let mut args = vec![
        "diff",
        "--no-color",
        "--no-ext-diff",
        "--no-renames",
        "-U0",
        base,
        "--",
    ];
    args.extend(directories);
    let mut lines = parse_diff(&git(root, &args)?);
    let mut untracked = vec!["ls-files", "-z", "--others", "--exclude-standard", "--"];
    untracked.extend(directories);
    for path in git(root, &untracked)?.split('\0').filter(|p| !p.is_empty()) {
        let text = fs::read_to_string(root.join(path)).map_err(|e| format!("{path}: {e}"))?;
        lines.extend((1_usize..).zip(text.lines()).map(|(line, text)| Added {
            path: path.to_owned(),
            line,
            text: text.to_owned(),
        }));
    }
    lines.retain(|line| rust(&line.path));
    Ok(lines)
}

/// The places added lines sit at, by path and line.
pub fn places(added: &[Added]) -> BTreeSet<(&str, usize)> {
    added
        .iter()
        .map(|line| (line.path.as_str(), line.line))
        .collect()
}

/// The Rust files under `directories` at `commit`, with their text.
pub fn files_at(
    root: &Path,
    commit: &str,
    directories: &[&str],
) -> Result<Vec<(String, String)>, String> {
    let mut args = vec!["ls-tree", "-r", "-z", "--name-only", commit, "--"];
    args.extend(directories);
    let paths: Vec<String> = git(root, &args)?
        .split('\0')
        .filter(|path| rust(path))
        .map(str::to_owned)
        .collect();
    let request = paths.iter().fold(String::new(), |mut request, path| {
        let _ = writeln!(request, "{commit}:{path}");
        request
    });
    let mut child = Command::new("git")
        .current_dir(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git cat-file: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("git cat-file: no stdin")?;
    let writer =
        std::thread::spawn(move || std::io::Write::write_all(&mut stdin, request.as_bytes()));
    let mut out = Vec::new();
    child
        .stdout
        .take()
        .ok_or("git cat-file: no stdout")?
        .read_to_end(&mut out)
        .map_err(|e| format!("git cat-file: {e}"))?;
    writer
        .join()
        .map_err(|_| "git cat-file: the writer failed")?
        .map_err(|e| format!("git cat-file: {e}"))?;
    child.wait().map_err(|e| format!("git cat-file: {e}"))?;
    let mut files = Vec::new();
    let mut rest = out.as_slice();
    for path in paths {
        let header_end = rest
            .iter()
            .position(|&byte| byte == b'\n')
            .ok_or("git cat-file: short output")?;
        let (header, after) = rest.split_at(header_end);
        let size: usize = String::from_utf8_lossy(header)
            .rsplit(' ')
            .next()
            .and_then(|size| size.parse().ok())
            .ok_or_else(|| format!("git cat-file: {path}: unreadable header"))?;
        let body = after
            .get(1..size.saturating_add(1))
            .ok_or("git cat-file: short output")?;
        files.push((path, String::from_utf8_lossy(body).into_owned()));
        rest = after.get(size.saturating_add(2)..).unwrap_or_default();
    }
    Ok(files)
}

/// One file's text at `commit`, or `None` where it has none.
pub fn file_at(root: &Path, commit: &str, path: &str) -> Result<Option<String>, String> {
    if git(root, &["ls-tree", "--name-only", commit, "--", path])?.is_empty() {
        return Ok(None);
    }
    git(root, &["show", &format!("{commit}:{path}")]).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_gives_its_added_lines_numbered_in_the_new_file() {
        let patch = "diff --git a/a.rs b/a.rs\nindex 1..2 100644\n--- a/a.rs\n+++ b/a.rs\n\
                     @@ -3 +3,2 @@ fn a() {\n-old\n+new\n++++ looks like a header\n\
                     diff --git a/gone.rs b/gone.rs\n--- a/gone.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-x\n\
                     diff --git a/b.rs b/b.rs\nnew file mode 100644\n--- /dev/null\n+++ b/b.rs\n\
                     @@ -0,0 +1 @@\n+first\n\\ No newline at end of file\n";
        let added = parse_diff(patch);
        let shown: Vec<_> = added
            .iter()
            .map(|a| (a.path.as_str(), a.line, a.text.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                ("a.rs", 3, "new"),
                ("a.rs", 4, "+++ looks like a header"),
                ("b.rs", 1, "first"),
            ]
        );
    }
}
