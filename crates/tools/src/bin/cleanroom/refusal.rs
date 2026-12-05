use std::collections::BTreeMap;
use std::fmt::Write as _;

pub const REFUSED: &str = "; nothing applied";
pub const BRIEF: &str = "refusal-brief.md";

const SCAN: &str = "scan: ";

fn redacted(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix(SCAN)?;
    let mut parts = rest.splitn(4, ": ");
    let place = parts.next()?;
    let class = parts.next().unwrap_or("hit");
    let (path, number) = place.rsplit_once(':')?;
    Some((path.to_owned(), format!("{SCAN}{path}:{number}: {class}")))
}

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
            let _ = writeln!(out, "- scan: a clean-room scan hit");
        } else {
            let _ = writeln!(out, "- {line}");
        }
    }
    if !hits.is_empty() {
        let _ = writeln!(
            out,
            "\nThe clean-room scan's hits, by file (remove what each line holds so `cleanroom test` \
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
