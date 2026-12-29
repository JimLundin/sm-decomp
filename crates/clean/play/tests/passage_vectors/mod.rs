use serde::Deserialize;
use vector_file::NonEmpty;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum CutCompletion {
    Overrun,
    Finished,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Recording<Cut> {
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
#[serde(try_from = "Vec<Case<Cut, Example>>")]
pub(crate) struct Cases<Cut, Example> {
    pub recorded: NonEmpty<Recording<Cut>>,
    pub constructed: NonEmpty<Example>,
}

struct Sorted<Cut, Example> {
    recorded: Vec<Recording<Cut>>,
    constructed: Vec<Example>,
}

impl<Cut, Example> Sorted<Cut, Example> {
    fn with(mut self, case: Case<Cut, Example>) -> Self {
        match case {
            Case::Recorded(row) => self.recorded.push(row),
            Case::Constructed(row) => self.constructed.push(row),
        }
        self
    }
}

impl<Cut, Example> TryFrom<Vec<Case<Cut, Example>>> for Cases<Cut, Example> {
    type Error = String;

    fn try_from(cases: Vec<Case<Cut, Example>>) -> Result<Self, Self::Error> {
        let empty = Sorted {
            recorded: Vec::new(),
            constructed: Vec::new(),
        };
        let Sorted {
            recorded,
            constructed,
        } = cases.into_iter().fold(empty, Sorted::with);
        Ok(Self {
            recorded: recorded
                .try_into()
                .map_err(|_| "missing recorded cases".to_owned())?,
            constructed: constructed
                .try_into()
                .map_err(|_| "missing constructed cases".to_owned())?,
        })
    }
}
