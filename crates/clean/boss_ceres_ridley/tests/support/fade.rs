//! `[[fade_steps]]` vectors: the steps a door's fade has taken when the shaft's actors run,
//! from the passage's fade (`FadeStepsTaken`).

use boss_ceres_ridley::FadeSteps;
use serde::Deserialize;
use types::passage_fade::PassageFade;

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

/// The passage's fade as the vectors write it: a phase with its `t`, or `"None"`.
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
pub struct FadeStepsVector {
    pub id: String,
    pub source: Source,
    pub entries: Vec<String>,
    #[expect(dead_code, reason = "the record's row names the cut, for the observer")]
    row: Option<String>,
    #[expect(
        dead_code,
        reason = "the record's frame names the cut, for the observer"
    )]
    frame: Option<u32>,
    passage: PassageRow,
    after: StepsRow,
}

impl FadeStepsVector {
    pub fn check(&self) -> Option<String> {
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
        (actual != self.after)
            .then(|| format!("{}: expected {:?}, got {actual:?}", self.id, self.after))
    }
}
