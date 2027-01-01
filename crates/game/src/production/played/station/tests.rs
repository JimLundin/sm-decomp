use super::{EnemyVisit, OwnerInputs, Population, PopulationScope, Running};
use crate::production::played::State;
use crate::production::played::tests::{content, passing, play, rules, state};
use crate::production::tests::fixtures;
use actors::bosses::ridley::CeresRidley;
use actors::bosses::ridley::phase::{FlightPhase, RidleyPhase};
use actors::door::phase::Phase;
use actors::door::{CeresDoor, DoorVariant};
use actors::population::stage::Stage;
use core::num::Wrapping;
use effects::quake::{QuakeDirection, QuakeReach};
use types::{Pair, Parts};

fn flying(phase: FlightPhase, position: Pair<i16>, speed: Pair<i16>) -> CeresRidley {
    let placed = CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
        .unwrap()
        .ridley;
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
        ..placed
    }
}

fn his_room(ridley: CeresRidley, energy: u16, doors: Vec<CeresDoor>) -> State {
    let mut room = state(doors);
    crate::production::played::tests::set_station_head(
        &mut room.station.actors,
        &actors::population::roster::HeadActor::Ridley(ridley),
    );
    room.hold_whole_energy(types::WholeEnergy::new(energy).unwrap());
    room
}

fn approaching_left_wall() -> CeresRidley {
    flying(
        FlightPhase::Slowing,
        Pair { x: 41, y: 100 },
        Pair { x: -1000, y: 0 },
    )
}

fn far_door() -> CeresDoor {
    let samus = fixtures::samus().position;
    crate::production::played::tests::held_door(
        DoorVariant::DoorLeft,
        Phase::Open,
        2,
        Pair {
            x: samus.x.pixel() + Wrapping(200),
            y: samus.y.pixel(),
        },
    )
}

#[test]
fn samus_energy_as_the_frame_starts_reaches_his_hover() {
    let hovering = flying(
        FlightPhase::Hovering,
        Pair { x: 100, y: 40 },
        Pair { x: 0, y: 0 },
    );
    let mut room = his_room(hovering, 29, Vec::new());
    let _ = play(&mut room, types::Buttons::default(), Stage::Calm).unwrap();
    let retreating = room.station.actors.ridley().unwrap();
    assert_eq!(retreating.phase, RidleyPhase::Retreating);
    assert_ne!(retreating.speed, hovering.speed);

    let mut hovering_room = his_room(hovering, 30, Vec::new());
    let _ = play(&mut hovering_room, types::Buttons::default(), Stage::Calm).unwrap();
    assert_eq!(
        hovering_room
            .station
            .actors
            .ridley()
            .map(|ridley| ridley.phase),
        Some(hovering.phase)
    );
}

#[test]
fn his_sideways_shake_reaches_the_rooms_quake() {
    let mut room = his_room(approaching_left_wall(), 99, Vec::new());
    let _ = play(&mut room, types::Buttons::default(), Stage::Calm).unwrap();
    let ridley = room.station.actors.ridley().unwrap();
    assert_eq!(ridley.position.x, Wrapping(40));
    assert_eq!(ridley.speed.x, Wrapping(0));
    let shake = room.quake.shake.expect("his shake runs");
    assert_eq!(shake.kind.reach, QuakeReach::Back);
    assert_eq!(shake.kind.direction, QuakeDirection::Sideways);
    assert_eq!(shake.kind.size.pixels(), 3);
    assert_eq!(shake.remaining.get(), 11);
}

fn locked_shaft_room() -> super::super::State {
    let room = his_room(
        flying(
            FlightPhase::Hovering,
            Pair { x: 100, y: 40 },
            Pair { x: 0, y: 0 },
        ),
        99,
        Vec::from([far_door()]),
    );
    let shaft = super::shaft::EscapeShaft {
        locked: actors::shaft::picture::ElevatorAtStart::Locked,
        ..super::shaft::EscapeShaft::place(&room.passage.room.entry.view).unwrap()
    };
    let station = room.station;
    super::super::State {
        station: super::State {
            escape_shaft: Some(shaft),
            ..station
        },
        ..room
    }
}

#[test]
fn a_locked_player_has_no_movement_receipt_but_the_population_runs_once() {
    use crate::production::played::frame::RoomTurnFrame;
    use crate::production::played::room_video::RoomVideo;
    use crate::production::played::tests::{clock, hud_frame, inputs};
    use crate::production::played::{Frame, PictureSinks};
    use session::progress::Progress;

    let room = locked_shaft_room();
    let position = room.samus.movement.position;
    let data = content();
    let mut sound = ::play::RoomSound::new(room.effect_sender(&data).unwrap());
    let candidate = room
        .run_room_turn(
            &RoomTurnFrame {
                room_video: &mut RoomVideo::default(),
                clock: &mut clock(),
                progress: &mut Progress::default(),
                turn: Frame {
                    inputs: &inputs(types::button::RIGHT),
                    passing: &passing(),
                    hud: hud_frame(),
                },
                content: &data,
                rules: &rules(),
                sinks: PictureSinks::ENCODE,
            },
            &mut sound,
            None,
        )
        .unwrap();
    assert_eq!(candidate.player.report.samus.position, position);
    assert_eq!(
        candidate.player.report.outcome, None,
        "candidate.player.report.outcome must be None"
    );
    assert_eq!(candidate.enemies.ridley.unwrap().ridley.clock.count, 1);
    assert_eq!(candidate.enemies.frame.unwrap().turns.len(), 2);
}

fn still_escape_shaft(pivot: Pair<types::Px>) -> super::shaft::EscapeShaft {
    use actors::shaft::rotation::{ShaftRotation, ShaftRotationMode, TiltDirection};
    use types::ceres_shaft::ShaftView;

    super::shaft::EscapeShaft {
        rotation: ShaftRotation {
            mode: ShaftRotationMode::Still,
            next: 34,
            direction: TiltDirection::Forward,
            hold: 0,
            view: ShaftView {
                pivot,
                matrix: [256, 0, 0, 256],
            },
        },
        effects: super::shaft::ShaftEffects::default(),
        locked: actors::shaft::picture::ElevatorAtStart::Unlocked,
    }
}

#[test]
fn the_shaft_door_reads_the_overlay_bursts_draw() {
    let room = escape_room();
    let clock = super::super::tests::clock();
    let mut owners = OwnerInputs {
        random: clock.random,
        palette: room.palette.clone(),
    };
    let content = super::super::Content {
        shaft_burst_art: Some(crate::production::played::tests::plain_burst_art()),
        ..content()
    };
    let actors = Population {
        state: &room,
        timing: passing().timing,
        clock,
        progress: &session::progress::Progress::default(),
        content: &content,
        rules: &rules(),
    }
    .enemies(passage_visit(room.samus.movement.position), &mut owners)
    .unwrap()
    .owner
    .candidate;
    assert_ne!(
        actors.shaft_actors.and_then(|turn| turn.burst),
        None,
        "actors.shaft_actors.and_then(|turn| turn.burst) must not be None"
    );
    let shake = actors.quake.shake.unwrap();
    assert_eq!(shake.kind.reach, QuakeReach::Whole);
    assert_eq!(shake.kind.direction, QuakeDirection::Diagonal);
    assert_eq!(shake.kind.size.pixels(), 1);
    assert_eq!(shake.remaining.get(), 2);
}

const fn passage_visit(position: types::Position) -> EnemyVisit {
    EnemyVisit {
        running: Running {
            presence: play::PlayerPresence::Passage,
            contact: None,
        },
        position,
        scope: PopulationScope::Room,
    }
}

fn escape_room() -> State {
    let door = crate::production::played::tests::held_door(
        DoorVariant::ShaftDoor,
        Phase::Wall,
        1,
        far_door().position,
    );
    let placed = state(Vec::from([door]));
    let station = placed.station;
    let mut room = State {
        station: super::State {
            stage: Stage::Escape,
            escape_shaft: Some(still_escape_shaft(door.position)),
            ..station
        },
        ..placed
    };
    crate::production::played::tests::set_station_head(
        &mut room.station.actors,
        &rumbling_overlay(door.position),
    );
    room
}

fn rumbling_overlay(anchor: Pair<types::Px>) -> actors::population::roster::HeadActor {
    use actors::shaft::overlay::ShaftOverlay;
    use actors::shaft::overlay::{BurstPoint, BurstWait, RumbleTurns, ShaftOverlayPhase};
    use types::program::{At, Cursor, Frames, StepIndex};

    actors::population::roster::HeadActor::Overlay(ShaftOverlay {
        clock: actors::clock::ActorClock::PLACED,
        anchor,
        picture: Some(Cursor {
            at: At::On(StepIndex(0)),
            hold: Frames::ONE,
            counter: None,
        }),
        phase: ShaftOverlayPhase::Rumbling {
            remaining: RumbleTurns::MAX,
            wait: BurstWait::ZERO,
            point: BurstPoint::First,
        },
    })
}

#[test]
fn a_door_finds_his_shake_under_way_and_starts_none() {
    let mut steady = state(Vec::from([far_door()]));
    let outputs = play(&mut steady, types::Buttons::default(), Stage::Escape).unwrap();
    assert_ne!(
        outputs
            .station
            .ceres_doors
            .first()
            .and_then(|door| door.shake),
        None,
        "the first door's shake must not be None"
    );

    let mut room = his_room(approaching_left_wall(), 99, Vec::from([far_door()]));
    let hover_outputs = play(&mut room, types::Buttons::default(), Stage::Escape).unwrap();
    assert_eq!(
        hover_outputs
            .station
            .ceres_doors
            .first()
            .map(|door| door.shake),
        Some(None)
    );
    let shake = room.quake.shake.expect("his shake runs");
    assert_eq!(shake.kind.direction, QuakeDirection::Sideways);
    assert_eq!(shake.remaining.get(), 11);
}
