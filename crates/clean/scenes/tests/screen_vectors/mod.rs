use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Source {
    Recorded,
    Constructed,
}
