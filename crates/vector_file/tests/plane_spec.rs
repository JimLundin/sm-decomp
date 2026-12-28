use std::{
    fs,
    path::{Path, PathBuf},
};

use vector_file::spec::{check, cited, entries};

#[test]
fn each_plane_and_flight_display_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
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

fn is_spec_area(area: &Path) -> bool {
    area.is_dir() && !area.ends_with("research") && !area.ends_with("cleanroom")
}

#[test]
fn every_behaviour_spec_reads() {
    fn spec_files(folder: &Path) -> impl Iterator<Item = PathBuf> {
        fs::read_dir(folder)
            .unwrap()
            .map(|area| area.unwrap().path())
            .filter(|area| is_spec_area(area))
            .flat_map(|area| fs::read_dir(area).unwrap())
            .map(|file| file.unwrap().path())
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let folder = root.join("docs/behaviours");
    let mut specs = std::collections::BTreeSet::new();
    let mut read = 0_usize;
    for path in spec_files(&folder) {
        let name = path.file_name().unwrap().to_string_lossy();
        let Some(domain) = name
            .strip_suffix(".md")
            .filter(|&domain| domain != "README" && !domain.contains('.'))
        else {
            continue;
        };
        assert_eq!(
            specs.replace(domain.to_owned()),
            None,
            "duplicate spec {domain}"
        );
        let found = entries(&fs::read_to_string(&path).unwrap());
        assert_eq!(found.as_ref().err(), None, "{name}");
        read += usize::from(!found.unwrap().is_empty());
    }
    assert_ne!(read, 0, "no spec with entries in {}", folder.display());
}
