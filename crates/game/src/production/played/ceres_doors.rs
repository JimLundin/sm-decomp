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
mod tests {
    use crate::production::played::Fault;
    use crate::production::played::tests::{play, state};
    use crate::production::tests::fixtures;
    use boss_ceres_ridley::{CeresDoor, DoorKind, Phase, Quarter, Stage, Wait};
    use core::num::Wrapping;
    use types::{Pair, Parts, Side};

    /// A Ceres door touching her right side: her box reaches 5 px right of her, the door's 8 px
    /// left of its centre.
    fn door(phase: Phase) -> CeresDoor {
        let her = fixtures::samus().position;
        CeresDoor {
            kind: DoorKind::Door,
            facing: Side::Left,
            position: Pair {
                x: Wrapping(her.x.pixel().0.wrapping_add(13)),
                y: her.y.pixel(),
            },
            phase,
        }
    }

    /// A door on the last frame of its opening, which its run this frame leaves open.
    fn opening_ends() -> Phase {
        Phase::Opening {
            quarter: Quarter::Fourth,
            wait: Wait::new(1).unwrap(),
        }
    }

    #[test]
    fn a_door_that_opens_this_frame_still_blocks_her_moves() {
        let mut blocked = state(vec![door(opening_ends())]);
        play(&mut blocked, types::button::RIGHT, Stage::Calm).unwrap();
        assert!(!blocked.station.doors().next().unwrap().phase.solid());
        let mut open = state(vec![door(Phase::Open {
            wait: Wait::new(2).unwrap(),
        })]);
        play(&mut open, types::button::RIGHT, Stage::Calm).unwrap();
        let start = fixtures::samus().position.x;
        assert!(open.samus.movement.0.position.x.0 > start.0);
        assert!(blocked.samus.movement.0.position.x.0 < open.samus.movement.0.position.x.0);
    }

    /// In the escape the first door finds the room steady and starts a shake; the second finds
    /// it under way and starts none. The frame's update then spends the shake's first frame.
    #[test]
    fn in_the_escape_the_first_door_starts_a_shake_and_the_next_finds_it_under_way() {
        let mut far = door(opening_ends());
        far.position.x = Wrapping(far.position.x.0.wrapping_add(200));
        let mut escaping = state(vec![door(opening_ends()), far]);
        escaping.station.stage = Stage::Escape;
        let outputs = play(&mut escaping, types::Buttons::default(), Stage::Escape).unwrap();
        let shakes: Vec<_> = outputs.ceres_doors.iter().map(|run| run.shake).collect();
        assert!(shakes[0].is_some());
        assert_eq!(shakes[1], None);
        let length = shakes[0].unwrap().shake.length;
        assert_eq!(escaping.quake.0.remaining().0, length - 1);
        assert!(outputs.quake.unwrap().actors_asked);
    }

    #[test]
    fn a_doors_shake_moves_what_its_kind_moves_by_its_strength_diagonally_for_its_length() {
        use boss_ceres_ridley::{Shake, ShakeLayers, ShakeMotion, ShakeStart};
        use world_quake::{QuakeDirection, QuakeDuration, QuakeReach, ShakeOrder};
        let start = |strength, layers| ShakeStart {
            shake: Shake {
                strength,
                length: 4,
            },
            layers,
            motion: ShakeMotion::Diagonal,
        };
        let Ok(ShakeOrder::Start { kind, frames }) = super::order(start(3, ShakeLayers::Back))
        else {
            panic!("a 3 px shake starts");
        };
        assert_eq!(kind.reach, QuakeReach::Back);
        assert_eq!(kind.size.pixels(), 3);
        assert_eq!(kind.direction, QuakeDirection::Diagonal);
        assert_eq!(frames, QuakeDuration(4));
        for strength in [0, 4, 256] {
            assert_eq!(
                super::order(start(strength, ShakeLayers::Whole)),
                Err(Fault::Quake)
            );
        }
    }

    #[test]
    fn the_escape_refuses_the_shafts_overlay_and_leaves_state_as_it_was() {
        let mut escaping = state(vec![door(opening_ends())]);
        escaping.station.stage = Stage::Escape;
        escaping.station.actors.head = Some(boss_ceres_ridley::HeadActor::Overlay);
        let before = escaping.clone();
        assert_eq!(
            play(&mut escaping, types::Buttons::default(), Stage::Escape),
            Err(Fault::Escape)
        );
        assert_eq!(escaping, before);
    }
}
