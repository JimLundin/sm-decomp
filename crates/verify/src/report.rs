mod readme;
pub(crate) mod seeds;

#[cfg(test)]
mod tests;

use std::fs;
use std::path::Path;

pub const USAGE: &str = "tools report --write | --check";
pub const COMMAND: &str = "cargo run -p tools --bin tools -- report --write";

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn model_names(path: &Path) -> Result<Vec<String>, String> {
    Ok(readme::milestone::Plan::read(path)?
        .model
        .into_iter()
        .map(|model| model.name)
        .collect())
}

pub fn check(root: &Path) -> Result<(), String> {
    let fresh = readme::page(root)?;
    let committed = fs::read_to_string(root.join(readme::PATH)).unwrap_or_default();
    current_at(readme::PATH, &committed, &fresh)
}

fn current_at(path: &str, committed: &str, fresh: &str) -> Result<(), String> {
    if committed == fresh {
        Ok(())
    } else {
        Err(format!(
            "{path} is stale: regenerate it with `{COMMAND}` from the repository root"
        ))
    }
}

pub fn run(args: &[String]) -> Result<String, String> {
    let root = Path::new(".");
    match args {
        [flag] if flag == "--write" => {
            let page = readme::page(root)?;
            fs::write(root.join(readme::PATH), page)
                .map_err(|e| format!("{}: {e}", readme::PATH))?;
            Ok(format!("wrote {}\n", readme::PATH))
        }
        [flag] if flag == "--check" => {
            check(root).map(|()| format!("{} is current\n", readme::PATH))
        }
        _ => Err(USAGE.to_owned()),
    }
}
