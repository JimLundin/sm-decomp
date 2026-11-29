//! The Ceres doors: the shake a door or Ridley starts, and the boxes her moves meet.
//!
//! The station's model gives the doors whose boxes her motion meets this frame
//! (`SolidAsTheFrameBegan`); her moves meet them after the room's other solid actors.

use super::Fault;
use crate::production::world::{Asking, MovementWorld};
use boss_ceres_ridley::{
    ActorPosition, CeresDoor, FrameStart, HerPresence, OverlayTurn, OwnTurns, RidleyTurn,
    RoomActor, ShakeLayers, ShakeMotion, ShakeStart, Stage, StationActors, StationProgress,
    VentTurn, WarningTurn,
};
use core::num::Wrapping;
use types::{Hitbox, Pair};
use world_quake::{QuakeDirection, QuakeDuration, QuakeKind, QuakeReach, QuakeSize, ShakeOrder};

/// The boxes of `doors` her motion meets, as the station's model gives them for a room of those
/// doors alone (`SolidAsTheFrameBegan`). The model answers which boxes stop her only with a
/// frame of turns, so this runs one on a copy and keeps its answer alone; the doors' runs read
/// none of the frame's values in it. The gap: the model has no public `blocking` of its own;
/// the domain's next brief asks for one, which replaces this.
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

/// A room of doors alone: the station's model asks for no other turn.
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
        VentTurn { touch: None }
    }
}

/// A shake, a door's or Ridley's, as the room's quake starts it: what it moves, its strength as
/// the size, its length as the frames and which way it moves.
///
/// # Errors
/// [`Fault::Quake`] for a strength the quake has no size for.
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

/// The room's geometry, with the boxes of the Ceres doors that block her after its other solid
/// actors.
///
/// The original meets the boxes in slot order, and the first that blocks her decides the move.
/// The geometry's boxes keep no slots, so the doors go last: the admission accepts only rooms
/// whose other solid actors sit in slots before the doors'.
pub(super) struct WithDoors<'a> {
    geometry: Asking<'a>,
    solid: Vec<Hitbox>,
}

impl<'a> WithDoors<'a> {
    pub(super) fn new(geometry: &'a MovementWorld, blocking: &[Hitbox]) -> Self {
        Self {
            geometry: geometry.asking(),
            solid: geometry.enemies().iter().chain(blocking).cloned().collect(),
        }
    }

    /// The first question her motion asked that no producer answers.
    pub(super) const fn unanswered(&self) -> Option<crate::production::world::Unanswered> {
        self.geometry.unanswered()
    }
}

impl types::World for WithDoors<'_> {
    fn block(&self, cell: types::Cell) -> types::Block {
        types::World::block(&self.geometry, cell)
    }

    fn lets_through(&self, cell: types::Cell, way: types::Way) -> bool {
        types::World::lets_through(&self.geometry, cell, way)
    }

    fn solid_enemies(&self) -> &[Hitbox] {
        &self.solid
    }
}

#[cfg(test)]
mod tests;
