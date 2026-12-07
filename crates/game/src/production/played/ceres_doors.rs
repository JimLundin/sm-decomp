use super::Fault;
use crate::production::world::{MovementWorld, Refusal};
use boss_ceres_ridley::{
    ActorPosition, CeresDoor, FrameStart, HerPresence, OverlayTurn, OwnTurns, RidleyTurn,
    RoomActor, ShakeLayers, ShakeMotion, ShakeStart, Stage, StationActors, StationProgress,
    VentTurn, WarningTurn,
};
use core::num::Wrapping;
use effects::quake::{QuakeDirection, QuakeDuration, QuakeKind, QuakeReach, QuakeSize, ShakeOrder};
use types::{Hitbox, Pair};

pub(super) fn blocking(doors: &[CeresDoor], rules: &boss_ceres_ridley::Rules) -> Vec<Hitbox> {
    let mut actors = StationActors {
        head: None,
        rest: doors.iter().copied().map(RoomActor::Door).collect(),
    };
    let start = FrameStart {
        her: Pair {
            x: Wrapping(0),
            y: Wrapping(0),
        },
        presence: HerPresence::InPassage,
        progress: StationProgress {
            stage: Stage::Calm,
            ridley_beaten: false,
        },
        shake_frames_left: 0,
        random: 0,
        warning_ready: false,
    };
    actors
        .take_turns(&start, &mut NoOtherTurns, |number| number, rules)
        .blocking
        .iter()
        .filter_map(|at| doors.get(at.0).map(|door| door.hitbox()))
        .collect()
}

struct NoOtherTurns;

impl OwnTurns for NoOtherTurns {
    fn ridley(&mut self) -> RidleyTurn {
        RidleyTurn {
            shake: None,
            touch: None,
            stage: None,
            walls: None,
            colours: Vec::new(),
            flyby: None,
        }
    }

    fn warning(&mut self) -> WarningTurn {
        WarningTurn {
            starts_escape: false,
            glow: false,
        }
    }

    fn overlay(&mut self) -> OverlayTurn {
        OverlayTurn {
            figure: None,
            lights: None,
            burst: None,
            start_rotation: None,
        }
    }

    fn vent(&mut self, _: ActorPosition) -> VentTurn {
        VentTurn::Unmounted { touch: None }
    }
}

pub(super) fn order(start: ShakeStart) -> Result<ShakeOrder, Fault> {
    let size = u8::try_from(start.shake.strength)
        .ok()
        .and_then(QuakeSize::new)
        .ok_or(Fault::Quake)?;
    let reach = match start.layers {
        ShakeLayers::Whole => QuakeReach::Whole,
        ShakeLayers::Back => QuakeReach::Back,
    };
    Ok(ShakeOrder::Start {
        kind: QuakeKind {
            reach,
            size,
            direction: match start.motion {
                ShakeMotion::Diagonal => QuakeDirection::Diagonal,
                ShakeMotion::Sideways => QuakeDirection::Sideways,
            },
        },
        frames: QuakeDuration(start.shake.length),
    })
}

pub(super) struct WithDoors<'a> {
    geometry: &'a MovementWorld,
    solid: Vec<Hitbox>,
}

impl<'a> WithDoors<'a> {
    pub(super) fn new(geometry: &'a MovementWorld, blocking: &[Hitbox]) -> Self {
        Self {
            geometry,
            solid: geometry.enemies().iter().chain(blocking).cloned().collect(),
        }
    }
}

impl types::World for WithDoors<'_> {
    type Reason = Refusal;

    fn span(&self, span: types::Span) -> impl FnMut() -> Result<types::Block, Refusal> {
        types::World::span(self.geometry, span)
    }

    fn lets_through(&self, cell: types::Cell, way: types::Way) -> Result<bool, Refusal> {
        types::World::lets_through(self.geometry, cell, way)
    }

    fn solid_enemies(&self) -> &[Hitbox] {
        &self.solid
    }
}

#[cfg(test)]
mod tests;
