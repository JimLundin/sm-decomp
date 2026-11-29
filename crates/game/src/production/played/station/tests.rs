use super::Running;
use crate::production::played::State;
use crate::production::played::tests::{content, passing, play, rules, state};
use crate::production::tests::fixtures;
use boss_ceres_ridley::{
    CeresDoor, CeresRidley, DoorKind, FlightPhase, Phase, RidleyPhase, Stage, Wait,
};
use core::num::Wrapping;
use types::{Pair, Parts as _, Side};
use world_quake::{QuakeDirection, QuakeReach};

/// Ceres Ridley in flight, `phase`, at `position`, moving by `speed`.
fn flying(phase: FlightPhase, position: Pair<i16>, speed: Pair<i16>) -> CeresRidley {
    CeresRidley {
        phase: RidleyPhase::InFlight(phase),
        position: Pair {
            x: Wrapping(position.x.cast_unsigned()),
            y: Wrapping(position.y.cast_unsigned()),
        },
        fraction: Pair { x: 0, y: 0 },
        speed: Pair {
            x: Wrapping(speed.x),
            y: Wrapping(speed.y),
        },
        ..CeresRidley::place(false).unwrap().ridley
    }
}

/// Her room with Ridley in it, her energy `energy` as the frame starts.
fn his_room(ridley: CeresRidley, energy: u16, doors: Vec<CeresDoor>) -> State {
    let mut room = state(doors);
    room.station.ridley = Some(ridley);
    room.station.actors.head = Some(boss_ceres_ridley::HeadActor::Ridley);
    room.health.0.energy.whole = samus_health::WholeEnergy::new(energy).unwrap();
    room
}

/// Slowing at x 41 with 1,000/256 px a run leftward: his move meets the room's left side
/// fast.
fn into_the_left_side() -> CeresRidley {
    flying(
        FlightPhase::Slowing,
        Pair { x: 41, y: 100 },
        Pair { x: -1000, y: 0 },
    )
}

/// A Ceres door open, far right of her.
fn far_door() -> CeresDoor {
    let her = fixtures::samus().position;
    CeresDoor {
        kind: DoorKind::Door,
        facing: Side::Left,
        position: Pair {
            x: Wrapping(her.x.pixel().0.wrapping_add(200)),
            y: her.y.pixel(),
        },
        phase: Phase::Open {
            wait: Wait::new(2).unwrap(),
        },
    }
}

/// Hovering far from his point, he reads her energy as the frame starts it: at 29 he gives
/// up and starts retreating, at 30 he hovers on.
#[test]
fn her_energy_as_the_frame_starts_reaches_his_hover() {
    let hovering = flying(
        FlightPhase::Hovering,
        Pair { x: 100, y: 40 },
        Pair { x: 0, y: 0 },
    );
    let mut room = his_room(hovering, 29, Vec::new());
    play(&mut room, types::Buttons::default(), Stage::Calm).unwrap();
    let retreating = room.station.ridley.unwrap();
    assert_eq!(retreating.phase, RidleyPhase::Retreating);
    assert_ne!(retreating.speed, hovering.speed);

    let mut room = his_room(hovering, 30, Vec::new());
    play(&mut room, types::Buttons::default(), Stage::Calm).unwrap();
    assert_eq!(
        room.station.ridley.map(|ridley| ridley.phase),
        Some(hovering.phase)
    );
}

/// Meeting the room's left side fast, his shake reaches the room's quake: the back layers,
/// sideways, 3 px, for 12 frames, of which the frame's update spends the first.
#[test]
fn his_sideways_shake_reaches_the_rooms_quake() {
    let mut room = his_room(into_the_left_side(), 99, Vec::new());
    play(&mut room, types::Buttons::default(), Stage::Calm).unwrap();
    let ridley = room.station.ridley.unwrap();
    assert_eq!(ridley.position.x, Wrapping(40));
    assert_eq!(ridley.speed.x, Wrapping(0));
    let shake = room.quake.0.shake.expect("his shake runs");
    assert_eq!(shake.kind.reach, QuakeReach::Back);
    assert_eq!(shake.kind.direction, QuakeDirection::Sideways);
    assert_eq!(shake.kind.size.pixels(), 3);
    assert_eq!(shake.remaining.get(), 11);
}

#[test]
fn the_shaft_door_reads_the_overlay_bursts_draw() {
    use boss_ceres_ridley::{BurstPoint, BurstWait, RumbleTurns, ShaftOverlayPhase};
    use types::ceres_shaft::{ShaftOverlay, ShaftRotation, ShaftView, TiltDirection};

    let door = CeresDoor {
        kind: DoorKind::ShaftDoor,
        phase: Phase::Wall {
            wait: Wait::new(1).unwrap(),
        },
        ..far_door()
    };
    let mut room = state(vec![door]);
    room.station.stage = Stage::Escape;
    room.station.actors.head = Some(boss_ceres_ridley::HeadActor::Overlay);
    room.station.escape_shaft = Some(super::shaft::EscapeShaft {
        overlay: ShaftOverlay {
            anchor: door.position,
            phase: ShaftOverlayPhase::Rumbling {
                remaining: RumbleTurns::MAX,
                wait: BurstWait::ZERO,
                point: BurstPoint::First,
            },
        },
        rotation: ShaftRotation {
            active: false,
            next: 34,
            direction: TiltDirection::Forward,
            hold: 0,
            view: ShaftView {
                pivot: door.position,
                matrix: [256, 0, 0, 256],
            },
        },
        vents: Vec::new(),
        actor_clocks: super::shaft::actor_picture::Clocks::placed(&[]).unwrap(),
        effects: super::shaft::ShaftEffects::default(),
        locked: false,
    });
    // Zero would start a strong shake. The burst's shared draw crosses the door's threshold.
    let mut random = room.frame.random;
    let mut palette = room.palette;
    let mut content = content();
    let picture = || data::assets::room_effects::Picture {
        hold: core::num::NonZeroU16::MIN,
        sprites: data::spritemap::Spritemap::default(),
    };
    content.shaft_burst_art = Some(super::shaft::BurstArt::new(
        data::assets::room_effects::ShaftBurst {
            smoke: core::array::from_fn(|_| picture()),
            small_explosion: core::array::from_fn(|_| picture()),
        },
    ));
    let actors = room
        .enemies(
            Running::Passage,
            &mut random,
            &passing(),
            &content,
            &rules(),
            &mut palette,
        )
        .unwrap();
    assert!(actors.shaft_actors.and_then(|turn| turn.burst).is_some());
    let shake = actors.quake.shake.unwrap();
    assert_eq!(shake.kind.reach, QuakeReach::Whole);
    assert_eq!(shake.kind.direction, QuakeDirection::Diagonal);
    assert_eq!(shake.kind.size.pixels(), 1);
    assert_eq!(shake.remaining.get(), 2);
}

/// Ridley runs before the doors: a door that would start the escape's shake on a steady
/// room finds his under way and starts none, so his shake is the one that runs. The game
/// never has both on one run (a door shakes only in the escape, he only in the fight), so
/// this is the order of the room's enemies, unproved by any record.
#[test]
fn a_door_finds_his_shake_under_way_and_starts_none() {
    let mut steady = state(vec![far_door()]);
    let outputs = play(&mut steady, types::Buttons::default(), Stage::Escape).unwrap();
    assert!(outputs.ceres_doors[0].shake.is_some());

    let mut room = his_room(into_the_left_side(), 99, vec![far_door()]);
    let outputs = play(&mut room, types::Buttons::default(), Stage::Escape).unwrap();
    assert_eq!(outputs.ceres_doors[0].shake, None);
    let shake = room.quake.0.shake.expect("his shake runs");
    assert_eq!(shake.kind.direction, QuakeDirection::Sideways);
    assert_eq!(shake.remaining.get(), 11);
}
