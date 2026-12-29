use super::rows::RowLocation;
use super::witnesses::RowWindow;
use crate::replay::{
    compare::Observation,
    health_tail::{self, Expected},
    index::FixtureFile,
    result::Outcome,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TailWitness {
    window: RowWindow,
    expected: FixtureFile,
}

impl TailWitness {
    pub(super) fn is_valid(&self) -> bool {
        self.window.is_valid() && self.expected.is_valid()
    }

    pub(super) fn load(
        &self,
        native: &std::path::Path,
    ) -> Result<std::rc::Rc<[Expected]>, Outcome> {
        let window = crate::replay::index::Window {
            row: self.window.row.clone(),
            origin: self.window.first.saturating_sub(1),
            cuts: self.window.first..=self.window.last,
        };
        Ok(health_tail::load(&self.expected, native, &window)?.into())
    }

    pub(super) fn has_tail_overlap(&self, row: &str, start: u64, end: u64) -> bool {
        self.window.row == row && start < self.window.last && end >= self.window.first
    }

    pub(super) fn has_sample(&self, place: RowLocation<&str>) -> bool {
        self.window.contains(place)
    }
}

pub(super) fn compare(
    wram: &[u8],
    actual: &player::health::State,
    cut: u64,
) -> Result<(), Outcome> {
    let expected = health_tail::decode(wram, Some(cut))?;
    crate::replay::compared(cut, &parts(&expected)?, &parts(actual)?)
}

pub(crate) fn parts(health: &player::health::State) -> Result<[Observation; 6], Outcome> {
    let quantity = |field, value| Observation::quantity(field, i64::from(value));
    Ok([
        quantity("health.energy.whole", health.energy.whole.get()),
        quantity("health.energy.fraction", health.energy.fraction),
        quantity("health.pending.whole", health.pending_loss.whole.get()),
        quantity("health.pending.fraction", health.pending_loss.fraction),
        Observation::encoded("health.warning", &health.warning)?,
        quantity("health.protection", u16::from(health.protection.get())),
    ])
}
