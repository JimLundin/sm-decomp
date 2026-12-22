use serde::Deserialize;
use vector_file::NonEmpty;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(super) enum CutCompletion {
    Overrun,
    Finished,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recording<Cut> {
    pub id: String,
    pub entries: NonEmpty<String>,
    pub row: String,
    pub first: u32,
    pub cuts: NonEmpty<Cut>,
}

impl<Cut> Recording<Cut> {
    pub(crate) fn context(&self) -> String {
        format!(
            "{} ({}, frame {}, {:?})",
            self.id, self.row, self.first, self.entries
        )
    }
}

#[derive(Deserialize)]
#[serde(tag = "source", rename_all = "lowercase")]
enum Case<Cut, Example> {
    Recorded(Recording<Cut>),
    Constructed(Example),
}

#[derive(Deserialize)]
#[serde(
    try_from = "Vec<Case<Cut, Example>>",
    bound(deserialize = "Cut: Deserialize<'de>, Example: Deserialize<'de>")
)]
pub(super) struct Cases<Cut, Example> {
    pub recorded: NonEmpty<Recording<Cut>>,
    pub constructed: NonEmpty<Example>,
}

impl<Cut, Example> TryFrom<Vec<Case<Cut, Example>>> for Cases<Cut, Example> {
    type Error = &'static str;

    fn try_from(cases: Vec<Case<Cut, Example>>) -> Result<Self, Self::Error> {
        let mut recorded = Vec::new();
        let mut constructed = Vec::new();
        for case in cases {
            match case {
                Case::Recorded(row) => recorded.push(row),
                Case::Constructed(row) => constructed.push(row),
            }
        }
        Ok(Self {
            recorded: recorded.try_into().map_err(|_| "missing recorded cases")?,
            constructed: constructed
                .try_into()
                .map_err(|_| "missing constructed cases")?,
        })
    }
}
