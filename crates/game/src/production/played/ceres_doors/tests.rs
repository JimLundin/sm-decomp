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
    let Ok(ShakeOrder::Start { kind, frames }) = super::order(start(3, ShakeLayers::Back)) else {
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
