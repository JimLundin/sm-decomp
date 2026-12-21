use std::{fs, path::Path};

use vector_file::spec::{check, cited};

#[test]
fn each_plane_and_flight_display_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !root.join("crates/verify/Cargo.toml").is_file() {
        return Ok(());
    }
    for (area, domain) in [("game", "plane"), ("screens", "screens-flight-display")] {
        let name = format!("{area}/{domain}.md");
        let spec = fs::read_to_string(root.join("docs/behaviours").join(name))
            .map_err(|error| format!("{domain} spec: {error}"))?;
        let vectors = fs::read_to_string(
            root.join("scenarios/vectors")
                .join(format!("{domain}.toml")),
        )
        .map_err(|error| format!("{domain} vectors: {error}"))?;
        check(&spec, &cited(&vectors)?)?;
    }
    Ok(())
}
