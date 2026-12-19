pub mod contact;
pub mod exchange;
pub mod inputs;
pub mod placing;
pub mod roster;
pub mod rules;
pub mod stage;
pub mod supplementary;

use sound::Offer;
use supplementary::SupplementaryActors;
use types::Hitbox;

use crate::population::roster::{ActorsFrame, FrameStart, OwnTurns, StationActors};
use crate::population::rules::Rules;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopulationScope {
    Room,
    RidleyFlyby,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulationFrame {
    pub station: ActorsFrame,
    pub supplementary: Option<SupplementaryActors>,
    pub blocking: Vec<Hitbox>,
    pub sounds: Vec<Offer>,
}

pub fn take_population_turn(
    (station, supplementary): (&mut StationActors, &SupplementaryActors),
    (start, scope): (&FrameStart, PopulationScope),
    own: &mut impl OwnTurns,
    (next_random, rules): (impl FnOnce(u16) -> u16, &Rules),
) -> PopulationFrame {
    let station = station.take_turns(start, own, (next_random, rules));
    let mut blocking = station.blocking.clone();
    let (supplementary, sounds) = match scope {
        PopulationScope::Room => {
            let turn = supplementary.turn(start.presence);
            blocking.extend(turn.blocking);
            (Some(turn.candidate), turn.deferred)
        }
        PopulationScope::RidleyFlyby => (None, Vec::new()),
    };
    PopulationFrame {
        station,
        supplementary,
        blocking,
        sounds,
    }
}
