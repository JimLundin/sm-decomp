use super::witnesses::RowWindow;
use crate::replay::{
    compare::Observation, data_failure, health_tail::Expected, index::FixtureFile, result::Outcome,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TailWitness {
    window: RowWindow,
    expected: FixtureFile,
}

#[derive(Deserialize)]
struct TailTape {
    row: String,
    opportunity: Vec<Expected>,
}

impl TailWitness {
    pub(super) fn valid(&self) -> bool {
        self.window.valid() && self.expected.valid()
    }

    pub(super) fn load(
        &self,
        native: &std::path::Path,
    ) -> Result<std::rc::Rc<[Expected]>, Outcome> {
        let tape: TailTape = self.expected.read(native)?;
        if tape.row != self.window.row
            || tape
                .opportunity
                .iter()
                .map(|entry| entry.end_cut)
                .ne(self.window.first..=self.window.last)
        {
            return Err(data_failure(None, "played Health tail observation window"));
        }
        Ok(tape.opportunity.into())
    }

    pub(super) fn intersects(&self, row: &str, start: u64, end: u64) -> bool {
        self.window.row == row && start < self.window.last && end >= self.window.first
    }

    pub(super) fn contains(&self, place: (&str, u64)) -> bool {
        self.window.contains(place)
    }
}

pub(crate) fn parts(health: &player::health::State) -> [Observation; 6] {
    [
        ("health.energy.whole", health.energy.whole.get()),
        ("health.energy.fraction", health.energy.fraction),
        ("health.pending.whole", health.pending_loss.whole.get()),
        ("health.pending.fraction", health.pending_loss.fraction),
        (
            "health.warning",
            u16::from(health.warning == player::health::Warning::On),
        ),
        ("health.protection", u16::from(health.protection.get())),
    ]
    .map(|(field, value)| Observation::quantity(field, i64::from(value)))
}
