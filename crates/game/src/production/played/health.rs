use super::{Rules, station::Contact};
use samus_health::Impact;

impl super::State {
    pub(super) const fn health_frame(
        &self,
        hit: Option<Contact>,
        rules: &Rules,
    ) -> samus_health::PlayedFrame {
        self.health.play_frame(impact(hit), &rules.health)
    }

    pub(super) const fn energy_the_hit_leaves(
        &self,
        hit: Option<Contact>,
        rules: &Rules,
    ) -> types::WholeEnergy {
        samus_health::State {
            pending_loss: samus_health::EnergyLoss::ZERO,
            ..self.health
        }
        .play_frame(impact(hit), &rules.health)
        .state
        .energy
        .whole
    }
}

const fn impact(hit: Option<Contact>) -> Impact {
    match hit {
        Some(Contact { worth, .. }) => Impact::EligibleHit { worth },
        None => samus_health::Impact::Absent,
    }
}
