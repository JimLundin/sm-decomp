use std::path::Path;

pub fn capture_wram(directory: &Path, index: u32) -> Result<Vec<u8>, String> {
    optional_capture_wram(directory, index)?
        .ok_or_else(|| format!("no capture {index} in {}", directory.display()))
}

pub(crate) fn optional_capture_wram(
    directory: &Path,
    index: u32,
) -> Result<Option<Vec<u8>>, String> {
    capture_path(directory, index)?
        .map(|path| std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display())))
        .transpose()
}

fn capture_path(directory: &Path, index: u32) -> Result<Option<std::path::PathBuf>, String> {
    let prefix = format!("{index:04}-");
    let entries = std::fs::read_dir(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    for entry in entries {
        let path = entry
            .map_err(|error| format!("{}: {error}", directory.display()))?
            .path();
        if matches!(
            path.file_name().and_then(|name| name.to_str()),
            Some(name) if name.starts_with(&prefix) && name.ends_with("-wram.bin")
        ) {
            return Ok(Some(path));
        }
    }
    Ok(None)
}
