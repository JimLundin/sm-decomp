use std::{fs, path::Path};

use vector_file::spec::{check, cited};

#[test]
fn each_shared_plane_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // Model exports carry their own catalogue and omit the repository verifier.
    if !root.join("crates/verify/Cargo.toml").is_file() {
        return Ok(());
    }
    let spec = fs::read_to_string(root.join("docs/behaviours/plane.md"))
        .map_err(|error| error.to_string())?;
    let vectors = vector_file::read("plane")?;
    check(&spec, &cited(&vectors)?)
}
