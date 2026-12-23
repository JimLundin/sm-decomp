use actors::passage_fade::FadeSteps;
use actors::passage_fade::PassageFade;
use serde::Deserialize;

use super::source::Source;

#[derive(Deserialize, Clone, Copy)]
enum FadePhaseName {
    Brightening,
    Darkening,
}

#[derive(Deserialize, Clone, Copy)]
enum OutsideName {
    None,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PassageRow {
    Fading { phase: FadePhaseName, t: u8 },
    Outside(OutsideName),
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct StepsRow {
    steps: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FadeStepsVector {
    pub id: String,
    #[serde(rename = "source")]
    pub _source: Source,
    pub entries: Vec<String>,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "frame")]
    _frame: Option<u32>,
    passage: PassageRow,
    after: StepsRow,
}

impl FadeStepsVector {
    pub(crate) fn check(&self) -> Option<String> {
        let fade = match self.passage {
            PassageRow::Fading {
                phase: FadePhaseName::Brightening,
                t,
            } => Some(PassageFade::brightening(t).expect("a brightening's t is 0 to 14")),
            PassageRow::Fading {
                phase: FadePhaseName::Darkening,
                t,
            } => Some(PassageFade::darkening(t).expect("a darkening's t is 0 to 13")),
            PassageRow::Outside(OutsideName::None) => None,
        };
        let actual = StepsRow {
            steps: FadeSteps::taken(fade).steps(),
        };
        if actual == self.after {
            None
        } else {
            Some(format!(
                "{}: expected {:?}, got {actual:?}",
                self.id, self.after
            ))
        }
    }
}
