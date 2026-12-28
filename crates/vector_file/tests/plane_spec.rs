#![cfg(test)]

use std::{
    collections::BTreeSet,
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
    let read = spec_files(&folder)
        .fold(SpecSurvey::default(), |survey, path| survey.read(&path))
        .with_entries;
    assert_ne!(read, 0, "no spec with entries in {}", folder.display());
}

#[derive(Default)]
struct SpecSurvey {
    domains: BTreeSet<String>,
    with_entries: usize,
}

impl SpecSurvey {
    fn read(self, path: &Path) -> Self {
        let name = path.file_name().unwrap().to_string_lossy();
        match name
            .strip_suffix(".md")
            .filter(|&domain| domain != "README" && !domain.contains('.'))
        {
            Some(domain) => self.read_domain(&name, domain, path),
            None => self,
        }
    }

    fn read_domain(self, name: &str, domain: &str, path: &Path) -> Self {
        assert_eq!(self.domains.get(domain), None, "duplicate spec {domain}");
        let found = entries(&fs::read_to_string(path).unwrap());
        assert_eq!(found.as_ref().err(), None, "{name}");
        Self {
            domains: self
                .domains
                .into_iter()
                .chain([domain.to_owned()])
                .collect(),
            with_entries: self
                .with_entries
                .strict_add(usize::from(!found.unwrap().is_empty())),
        }
    }
}
