use crate::NonEmpty;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct File<Start, Cut> {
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
    entries: Vec<String>,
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

impl<Start, Cut> File<Start, Cut> {
    pub(crate) fn into_vectors(self) -> Result<Vec<CutVector<Start, Cut>>, String> {
        self.vector.into_iter().map(Envelope::admit).collect()
    }
}

impl<Start, Cut> Envelope<Start, Cut> {
    fn admit(self) -> Result<CutVector<Start, Cut>, String> {
        let id = self.id;
        if self.entries.is_empty() {
            return Err(format!("{id}: a vector cites its spec entries"));
        }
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
