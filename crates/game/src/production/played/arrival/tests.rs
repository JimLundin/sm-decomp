use super::{Begun, Readiness, State};
use crate::production::played::passage::{PassageAudio, Passing};
use crate::production::played::tests::{content, hud_frame, inputs, rules, state};
use core::num::Wrapping;
use types::Parts;
use types::arrival::{ArrivalStage, ArrivalState, StatusBarWait};
use types::brightness::{Blanking, Brightness, Level};

const DARK: Brightness = Brightness {
    level: Level::BLACK,
    blanking: Blanking::Blanked,
};

/// The State as a new game's preparation begins: dark, the preparation's work not begun.
fn preparing() -> crate::production::played::State {
    let mut start = state(Vec::new());
    start.arrival = State {
        arrival: ArrivalState::new_game(DARK),
        preparation: Begun::Not,
    };
    start.frame.random.number = types::RandomNumber(0x1234);
    start
}

fn frame(
    state: &mut crate::production::played::State,
    work_begun: bool,
    work_done: bool,
    start: Readiness,
) {
    let passing = Passing {
        actor_fetch: crate::production::played::passage::ActorFetch::Place,
        enemy_tiles: crate::production::played::passage::EnemyTileTransfer::Waiting,
        shaft_background: crate::production::played::room_tiles::ShaftBackground::Pending,
        shaft_raster: crate::production::played::passage::ShaftRaster::Pending,
        room_hdma: crate::production::played::passage::RoomHdma::Hold,
        work_begun,
        work_done,
        publishes: work_done,
        audio: PassageAudio {
            shaft_reply: None,
            sounds_sent: true,
            music_ready: true,
        },
        random: None,
        start,
    };
    state
        .step(
            &inputs(types::Buttons::default()),
            &passing,
            &hud_frame(),
            &content(),
            &rules(),
        )
        .unwrap();
}

#[test]
fn the_preparation_draws_the_random_number_once_and_its_own_waits_count_as_finished_frames() {
    let mut dark = preparing();
    let before = dark.clone();
    // The intro's last frame of work, overrunning: nothing begins.
    frame(&mut dark, false, true, Readiness::NotYet);
    assert_eq!(dark.frame.random, before.frame.random);
    frame(&mut dark, true, false, Readiness::NotYet);
    let drawn = dark.frame.random;
    assert_ne!(drawn, before.frame.random);
    // Its own waits for the frame's end begin no frame of work.
    frame(&mut dark, true, true, Readiness::NotYet);
    assert_eq!(dark.frame.random, drawn);
    assert_eq!(dark.frame.finished_frames, 2);
    assert_eq!(dark.arrival.arrival, before.arrival.arrival);
    assert_eq!(dark.samus, before.samus);
    assert_eq!(dark.palette, before.palette);
}

#[test]
fn room_setup_publishes_once_and_leaves_state_when_the_hud_provider_is_missing() {
    let mut state = preparing();
    let mut content = content();
    state.progress.inventory.held.0[run_progress::Supply::Energy] = Wrapping(81);
    let rules = rules();
    let mut passing = Passing {
        actor_fetch: crate::production::played::passage::ActorFetch::Place,
        enemy_tiles: crate::production::played::passage::EnemyTileTransfer::Waiting,
        shaft_background: crate::production::played::room_tiles::ShaftBackground::Pending,
        shaft_raster: crate::production::played::passage::ShaftRaster::Pending,
        room_hdma: crate::production::played::passage::RoomHdma::Hold,
        work_begun: true,
        work_done: true,
        publishes: true,
        audio: PassageAudio {
            shaft_reply: None,
            sounds_sent: true,
            music_ready: true,
        },
        random: None,
        start: Readiness::FinalMusicWait,
    };
    assert!(
        state
            .prepare(&passing, &content, &rules)
            .unwrap()
            .opening_hud
            .is_none()
    );
    passing.start = Readiness::NotYet;
    for _ in 0..19 {
        assert!(
            state
                .prepare(&passing, &content, &rules)
                .unwrap()
                .opening_hud
                .is_none()
        );
    }
    let before = state.clone();
    assert_eq!(
        state.prepare(&passing, &content, &rules),
        Err(super::Fault::HudStartup)
    );
    assert_eq!(state, before);

    let tile = state
        .hud
        .0
        .grid
        .get(interface_hud::Place { x: 0, y: 0 })
        .unwrap();
    let opening = interface_hud::OpeningFrame {
        upper_row: [tile; 32],
        lower_rows: interface_hud::HudGrid::filled(tile),
    };
    content.opening_hud = Some((opening, [[interface_hud::PreviewCell::Empty; 5]; 3]));
    let output = state.prepare(&passing, &content, &rules).unwrap();
    assert_eq!(output.opening_hud, Some(opening.upper_row));
    assert_eq!(state.hud.0.shown.energy, 81);
    assert_eq!(state.arrival.arrival.status_bar, StatusBarWait::Up);
    assert!(
        state.palette.goal[192..208]
            .iter()
            .zip(content.start.own.0)
            .all(|(goal, own)| *goal == own),
        "her block's goal takes the start's own as the status bar goes up"
    );
    let published = state.hud.0.clone();
    assert!(
        state
            .prepare(&passing, &content, &rules)
            .unwrap()
            .opening_hud
            .is_none()
    );
    passing.start = Readiness::Ready;
    assert!(
        state
            .prepare(&passing, &content, &rules)
            .unwrap()
            .opening_hud
            .is_none()
    );
    assert_eq!(state.hud.0, published);
}

#[test]
fn as_the_start_is_ready_she_arrives_on_the_pad_with_her_suits_colours_and_the_fade_follows() {
    let mut content = content();
    content.rooms.samus.suits.power = data::assets::art::Palette(
        [data::assets::art::Colour(0x0123); data::assets::art::ROW_COLOURS],
    );
    let mut arriving = preparing();
    arriving.palette.goal = [types::Colour::new(0x7fff).unwrap(); world_doors::COLOURS];
    arriving.arrival.arrival.status_bar = StatusBarWait::Up;
    let passing = Passing {
        actor_fetch: crate::production::played::passage::ActorFetch::Place,
        enemy_tiles: crate::production::played::passage::EnemyTileTransfer::Waiting,
        shaft_background: crate::production::played::room_tiles::ShaftBackground::Pending,
        shaft_raster: crate::production::played::passage::ShaftRaster::Pending,
        room_hdma: crate::production::played::passage::RoomHdma::Hold,
        work_begun: true,
        work_done: true,
        publishes: true,
        audio: PassageAudio {
            shaft_reply: None,
            sounds_sent: true,
            music_ready: true,
        },
        random: None,
        start: Readiness::Ready,
    };
    arriving
        .step(
            &inputs(types::Buttons::default()),
            &passing,
            &hud_frame(),
            &content,
            &rules(),
        )
        .unwrap();
    let her = arriving.samus.movement.0.position;
    assert_eq!(
        (her.x.pixel(), her.y.pixel()),
        (Wrapping(0x80), Wrapping(0))
    );
    assert_eq!(arriving.samus.movement.0.pose.facing, types::Facing::Screen);
    assert!(arriving.station.pad_and_cover.holds_her());
    let screen = arriving.palette.screen;
    assert_eq!(screen[191].bits(), 0x7fff);
    assert!(
        screen[192..208]
            .iter()
            .all(|colour| colour.bits() == 0x0123)
    );
    assert_eq!(screen[223], types::Colour::BLACK);
    assert_eq!(
        arriving.palette.goal[200].bits(),
        0x7fff,
        "the goal is kept"
    );
    assert_eq!(arriving.arrival.arrival.stage, ArrivalStage::FadingIn);
    assert_eq!(arriving.arrival.arrival.brightness, DARK);
    // Each frame of the fade in is a frame of play, then the fade's step: a level every two.
    for _ in 0..29 {
        frame(&mut arriving, true, true, Readiness::NotYet);
    }
    assert_eq!(arriving.arrival.arrival.stage, ArrivalStage::FadingIn);
    assert_eq!(
        arriving.arrival.arrival.brightness.level,
        Level::new(14).unwrap()
    );
    frame(&mut arriving, true, true, Readiness::NotYet);
    assert_eq!(arriving.arrival.arrival.stage, ArrivalStage::Playing);
    assert_eq!(arriving.arrival.arrival.brightness, Brightness::FULLY_UP);
}

#[test]
fn while_the_pad_holds_her_from_her_creation_no_body_of_hers_is_read() {
    // samus-movement `NewlyCreated`: her body is 0 by 0 until a frame's start gives her pose's.
    // Every frame the pad holds her from her creation on plays with no pose's body to read, so
    // none is read before her first stepped frame.
    let mut content = content();
    content.movement = crate::production::MovementContent::unread();
    let mut arriving = preparing();
    arriving.arrival.arrival.status_bar = StatusBarWait::Up;
    let mut passing = Passing {
        actor_fetch: crate::production::played::passage::ActorFetch::Place,
        enemy_tiles: crate::production::played::passage::EnemyTileTransfer::Waiting,
        shaft_background: crate::production::played::room_tiles::ShaftBackground::Pending,
        shaft_raster: crate::production::played::passage::ShaftRaster::Pending,
        room_hdma: crate::production::played::passage::RoomHdma::Hold,
        work_begun: true,
        work_done: true,
        publishes: true,
        audio: PassageAudio {
            shaft_reply: None,
            sounds_sent: true,
            music_ready: true,
        },
        random: None,
        start: Readiness::Ready,
    };
    let step = |state: &mut crate::production::played::State, passing: &Passing| {
        state.step(
            &inputs(types::Buttons::default()),
            passing,
            &hud_frame(),
            &content,
            &rules(),
        )
    };
    step(&mut arriving, &passing).unwrap();
    assert!(arriving.station.pad_and_cover.holds_her());
    let created = arriving.samus.movement.0.pose;
    passing.start = Readiness::NotYet;
    let mut held = 1;
    while arriving.station.pad_and_cover.holds_her() {
        assert!(held < 600, "the pad lets her go");
        step(&mut arriving, &passing).unwrap();
        assert_eq!(
            arriving.samus.movement.0.pose, created,
            "her moves don't run"
        );
        held += 1;
    }
    // Her first stepped frame is the first to read a body: her pose's, at its start.
    let before = arriving.clone();
    assert_eq!(
        step(&mut arriving, &passing),
        Err(crate::production::played::Fault::Body(created))
    );
    assert_eq!(arriving, before);
}
