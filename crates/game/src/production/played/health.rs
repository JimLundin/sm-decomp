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

    pub(super) const fn energy_the_hit_leaves(&self, hit: Option<Contact>) -> types::WholeEnergy {
        self.health.energy_after_hit(impact(hit))
    }
}

const fn impact(hit: Option<Contact>) -> Impact {
    match hit {
        Some(Contact { worth, .. }) => Impact::EligibleHit { worth },
        None => player::health::Impact::Absent,
    }
}
