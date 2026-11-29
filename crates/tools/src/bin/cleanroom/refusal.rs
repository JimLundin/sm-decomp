//! The follow-up brief a refused import writes beside the lane: each finding as the import
//! reported it, for the same implementer's next session. A name scan finding keeps its file,
//! line and class and drops what it found, so the brief never names a word the lexicon holds.

use std::collections::BTreeMap;
use std::fmt::Write as _;

/// How a refusal's message ends; `import` refuses with it after its findings.
pub const REFUSED: &str = "; nothing applied";
/// The brief's file name in the lane folder.
pub const BRIEF: &str = "refusal-brief.md";

const SCAN: &str = "scan: ";

/// A name scan line, `scan: PATH:LINE: CLASS: DETAIL`, without its detail.
fn redacted(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix(SCAN)?;
    let mut parts = rest.splitn(4, ": ");
    let place = parts.next()?;
    let class = parts.next().unwrap_or("hit");
    let (path, number) = place.rsplit_once(':')?;
    Some((path.to_owned(), format!("{SCAN}{path}:{number}: {class}")))
}

/// The brief for a refused import of `domain`, from the import's refusal message.
pub fn brief(domain: &str, export_commit: &str, head: &str, refusal: &str) -> String {
    let mut out = format!(
        "# Follow-up for {domain}\n\nThe import of the export at `{export_commit}` (head \
         `{head}`) was refused. Fix each finding below in the model, then end the session; the \
         import runs again.\n\n## Findings\n\n"
    );
    let mut hits: BTreeMap<String, usize> = BTreeMap::new();
    for line in refusal.lines().filter(|line| !line.trim().is_empty()) {
        if let Some((path, shown)) = redacted(line) {
            let count = hits.entry(path).or_insert(0);
            *count = count.saturating_add(1);
            let _ = writeln!(out, "- {shown}");
        } else if line.starts_with(SCAN) {
            let _ = writeln!(out, "- scan: a name scan hit");
        } else {
            let _ = writeln!(out, "- {line}");
        }
    }
    if !hits.is_empty() {
        let _ = writeln!(
            out,
            "\nThe name scan's hits, by file (rename what each line names so `cleanroom test` \
             reports none):\n"
        );
        for (path, count) in &hits {
            let _ = writeln!(out, "- {path}: {count}");
        }
    }
    let _ = writeln!(
        out,
        "\nRoot: send this file unedited with `cargo cleanroom run {domain} <this file>`."
    );
    out
}

#[cfg(test)]
mod tests;
