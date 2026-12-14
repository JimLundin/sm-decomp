use std::path::Path;

pub fn capture_wram(directory: &Path, index: u32) -> Result<Vec<u8>, String> {
    let prefix = format!("{index:04}-");
    let entries = std::fs::read_dir(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    let path = entries
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            matches!(
                path.file_name().and_then(|name| name.to_str()),
                Some(name) if name.starts_with(&prefix) && name.ends_with("-wram.bin")
            )
        })
        .ok_or_else(|| format!("no capture {index} in {}", directory.display()))?;
    std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))
}
