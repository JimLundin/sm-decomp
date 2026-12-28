use super::Rules;
use play::PopulationHit;
use player::health::Impact;

impl super::State {
    pub(super) const fn health_frame(
        &self,
        hit: Option<PopulationHit>,
        rules: &Rules,
    ) -> player::health::PlayedFrame {
        self.health.play_frame(impact(hit), &rules.health)
    }

    pub(super) const fn energy_the_hit_leaves(
        &self,
        hit: Option<PopulationHit>,
    ) -> types::WholeEnergy {
        self.health.energy_after_hit(impact(hit))
    }
}

const fn impact(hit: Option<PopulationHit>) -> Impact {
    match hit {
        Some(PopulationHit { worth, .. }) => Impact::EligibleHit { worth },
        None => player::health::Impact::Absent,
    }
}
