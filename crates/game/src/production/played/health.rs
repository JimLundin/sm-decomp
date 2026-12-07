use super::{Rules, station::Contact};
use player::health::Impact;

impl super::State {
    pub(super) const fn health_frame(
        &self,
        hit: Option<Contact>,
        rules: &Rules,
    ) -> player::health::PlayedFrame {
        self.health.play_frame(impact(hit), &rules.health)
    }

    pub(super) const fn energy_the_hit_leaves(
        &self,
        hit: Option<Contact>,
        rules: &Rules,
    ) -> types::WholeEnergy {
        player::health::State {
            pending_loss: player::health::EnergyAmount::ZERO,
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
        None => player::health::Impact::Absent,
    }
}
