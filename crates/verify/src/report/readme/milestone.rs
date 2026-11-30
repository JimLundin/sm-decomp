use std::path::Path;

use serde::Deserialize;

use crate::report::read;

pub(in crate::report) const PLAN: &str = "docs/architecture/domains.toml";

#[derive(Deserialize)]
pub(in crate::report) struct Plan {
    pub(in crate::report) milestone: Option<Milestone>,
    #[serde(default)]
    pub(in crate::report) model: Vec<Model>,
}

#[derive(Deserialize)]
pub(in crate::report) struct Model {
    pub(in crate::report) name: String,
}

impl Plan {
    pub(in crate::report) fn read(path: &Path) -> Result<Self, String> {
        toml::from_str(&read(path)?).map_err(|e| format!("{}: {e}", path.display()))
    }
}

#[derive(Deserialize)]
pub(in crate::report) struct Milestone {
    pub(in crate::report) name: String,
    pub(in crate::report) movie: String,
    ends: String,
}

impl Milestone {
    pub(in crate::report) fn read(root: &Path) -> Result<Self, String> {
        Plan::read(&root.join(PLAN))?
            .milestone
            .ok_or_else(|| format!("{PLAN}: missing milestone"))
    }

    pub(in crate::report) fn end(&self) -> Result<(&str, u32), String> {
        seed(&self.ends)
    }
}

pub(in crate::report) fn seed(name: &str) -> Result<(&str, u32), String> {
    name.split_once(':')
        .and_then(|(capture, index)| Some((capture, index.parse().ok()?)))
        .ok_or_else(|| format!("{PLAN}: `{name}` is not a seed, CAPTURE:INDEX"))
}
