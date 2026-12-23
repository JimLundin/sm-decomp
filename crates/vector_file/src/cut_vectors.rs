use crate::NonEmpty;
use serde::Deserialize;
use serde::de::DeserializeOwned;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File<Start, Cut> {
    vector: NonEmpty<Envelope<Start, Cut>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Constructed,
    Recorded,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<Start, Cut> {
    id: String,
    source: Source,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    row: Option<String>,
    frame: Option<u32>,
    start: Start,
    cut: NonEmpty<Cut>,
}

pub struct CutVector<Start, Cut> {
    pub id: String,
    pub start: Start,
    pub cuts: NonEmpty<Cut>,
}

pub fn parse<Start: DeserializeOwned, Cut: DeserializeOwned>(
    text: &str,
) -> Result<Vec<CutVector<Start, Cut>>, String> {
    let file: File<Start, Cut> = toml::from_str(text).map_err(|error| error.to_string())?;
    file.vector.into_iter().map(Envelope::admit).collect()
}

impl<Start, Cut> Envelope<Start, Cut> {
    fn admit(self) -> Result<CutVector<Start, Cut>, String> {
        let id = self.id;
        match (self.source, self.row, self.frame) {
            (Source::Constructed, _, _) | (Source::Recorded, Some(_), Some(_)) => Ok(CutVector {
                id,
                start: self.start,
                cuts: self.cut,
            }),
            (Source::Recorded, Some(_), None) | (Source::Recorded, None, _) => {
                Err(format!("{id}: a recorded vector names its row and frame"))
            }
        }
    }
}
