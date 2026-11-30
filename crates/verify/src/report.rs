mod progress;
pub(crate) mod seeds;

#[cfg(test)]
mod tests;

use std::fs;
use std::path::Path;

pub const USAGE: &str = "tools report [--check]";

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn model_names(path: &Path) -> Result<Vec<String>, String> {
    Ok(progress::milestone::Plan::read(path)?
        .model
        .into_iter()
        .map(|model| model.name)
        .collect())
}

pub fn run(args: &[String]) -> Result<String, String> {
    let root = Path::new(".");
    match args {
        [] => progress::page(root),
        [flag] if flag == "--check" => {
            progress::page(root).map(|_| String::from("replay progress verified\n"))
        }
        _ => Err(USAGE.to_owned()),
    }
}
