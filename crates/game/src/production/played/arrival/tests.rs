use super::{Begun, Readiness, State};
use crate::production::played::passage::{Admitted, Passing, Timing};
use crate::production::played::room_video::RoomVideo;
use crate::production::played::tests::{clock, content, hud_frame, inputs, passing, rules, state};
use core::num::Wrapping;
use render::light::{Level, ScreenLight};
use scenes::arrival::state::{ArrivalStage, ArrivalState, StatusBarWait};
use session::progress::Progress;
use types::Parts;

const DARK: ScreenLight = ScreenLight::BLACK;

fn arrival_clock() -> super::super::frame::State {
    let start = clock();
    super::super::frame::State {
        random: shared_random::RandomSequence {
            number: shared_random::RandomNumber(0x1234),
        },
        ..start
    }
}

fn preparing() -> crate::production::played::State {
    let mut start = state(Vec::new());
    start.arrival = State {
        arrival: ArrivalState::new_game(DARK),
        preparation: Begun::Not,
    };
    start
}

fn with_readiness(start: Readiness) -> Passing {
    let usual = passing();
    let admitted = usual.admitted;
    Passing {
        admitted: Admitted { start, ..admitted },
        ..usual
    }
}

fn frame(
    state: &mut crate::production::played::State,
    owners: (
        &mut RoomVideo,
        &mut super::super::frame::State,
        &mut Progress,
    ),
    (work_begun, work_done): (super::super::passage::WorkStart, rooms::doors::PassageWork),
    start: Readiness,
) {
    let passing = Passing {
        timing: Timing {
            work_begun,
            work_done,
            publishes: if work_done == rooms::doors::PassageWork::Ready {
                rooms::doors::PassagePublication::Publishes
            } else {
                rooms::doors::PassagePublication::Held
            },
            shaft_slide_latch: rooms::doors::PassagePublication::Held,
        },
        admitted: Admitted {
            blocks: tilemap::Run::Runs,
            start,
            ..passing().admitted
        },
    };
    let _ = state
        .step(
            owners,
            crate::production::played::Frame {
                inputs: &inputs(types::Buttons::default()),
                passing: &passing,
                hud: &hud_frame(),
            },
            (&content(), &rules()),
        )
        .unwrap();
}

#[test]
fn the_preparation_draws_the_random_number_once_and_its_own_waits_count_as_finished_frames() {
    let mut dark = preparing();
    let mut room_video = RoomVideo::default();
    let mut progress = Progress::default();
    let mut clock = arrival_clock();
    let before = dark.clone();
    let initial_random = clock.random;
    frame(
        &mut dark,
        (&mut room_video, &mut clock, &mut progress),
        (
            session::modes::WorkStart::Continues,
            rooms::doors::PassageWork::Ready,
        ),
        Readiness::NotYet,
    );
    assert_eq!(clock.random, initial_random);
    frame(
        &mut dark,
        (&mut room_video, &mut clock, &mut progress),
        (
            session::modes::WorkStart::Began,
            rooms::doors::PassageWork::Pending,
        ),
        Readiness::NotYet,
    );
    let drawn = clock.random;
    assert_ne!(drawn, initial_random);
    frame(
        &mut dark,
        (&mut room_video, &mut clock, &mut progress),
        (
            session::modes::WorkStart::Began,
            rooms::doors::PassageWork::Ready,
        ),
        Readiness::NotYet,
    );
    assert_eq!(clock.random, drawn);
    assert_eq!(clock.finished_frames, 2);
    assert_eq!(dark.arrival.arrival, before.arrival.arrival);
    assert_eq!(dark.samus, before.samus);
    assert_eq!(dark.palette, before.palette);
}

#[test]
fn room_setup_publishes_once_and_leaves_state_when_the_hud_provider_is_missing() {
    let mut state = preparing();
    let mut room_video = RoomVideo::default();
    let progress = Progress::default();
    let mut clock = arrival_clock();
    let mut content = content();
    state.health.energy.whole = types::WholeEnergy::new(81).unwrap();
    let rules = rules();
    let mut passing = with_readiness(Readiness::FinalMusicWait);
    assert!(
        state
            .prepare(
                (&mut room_video, &mut clock, &progress),
                &passing,
                (&content, &rules, super::super::RoomDisplay::Encode)
            )
            .unwrap()
            .opening_hud
            .is_none()
    );
    passing.admitted.start = Readiness::NotYet;
    for _ in 0..19 {
        assert!(
            state
                .prepare(
                    (&mut room_video, &mut clock, &progress),
                    &passing,
                    (&content, &rules, super::super::RoomDisplay::Encode)
                )
                .unwrap()
                .opening_hud
                .is_none()
        );
    }
    let before = state.clone();
    assert_eq!(
        state.prepare(
            (&mut room_video, &mut clock, &progress),
            &passing,
            (&content, &rules, super::super::RoomDisplay::Encode)
        ),
        Err(super::Fault::HudStartup)
    );
    assert_eq!(state, before);

    let tile = state.hud.grid.get(hud::Place { x: 0, y: 0 }).unwrap();
    let opening = hud::OpeningFrame {
        upper_row: [tile; 32],
        lower_rows: hud::HudGrid::filled(tile),
    };
    content.opening_hud = Some((opening, [[hud::PreviewCell::Empty; 5]; 3]));
    let output = state
        .prepare(
            (&mut room_video, &mut clock, &progress),
            &passing,
            (&content, &rules, super::super::RoomDisplay::Encode),
        )
        .unwrap();
    assert_eq!(output.opening_hud, Some(opening.upper_row));
    assert_eq!(state.hud.shown.energy, 81);
    assert_eq!(state.arrival.arrival.status_bar, StatusBarWait::Up);
    assert!(
        state.palette.target.0[192..208]
            .iter()
            .zip(content.start.own.0)
            .all(|(goal, own)| *goal == own),
        "her block's goal takes the start's own as the status bar goes up"
    );
    let published = state.hud.clone();
    assert!(
        state
            .prepare(
                (&mut room_video, &mut clock, &progress),
                &passing,
                (&content, &rules, super::super::RoomDisplay::Encode)
            )
            .unwrap()
            .opening_hud
            .is_none()
    );
    passing.admitted.start = Readiness::Ready;
    assert!(
        state
            .prepare(
                (&mut room_video, &mut clock, &progress),
                &passing,
                (&content, &rules, super::super::RoomDisplay::Encode)
            )
            .unwrap()
            .opening_hud
            .is_none()
    );
    assert_eq!(state.hud, published);
}

#[test]
fn as_the_start_is_ready_she_arrives_on_the_pad_with_her_suits_colours_and_the_fade_follows() {
    let mut content = content();
    let mut plans = content.loader.into_plans();
    plans.her.suits[types::suit::Suit::Power] =
        render::SeenColours([render::Colour::new(0x0123).unwrap(); render::SEEN_COLOURS]);
    content.loader = plans.prepare();
    let mut arriving = preparing();
    let mut room_video = RoomVideo::default();
    let mut progress = Progress::default();
    let mut clock = arrival_clock();
    arriving.palette.target.0 = [render::Colour::new(0x7fff).unwrap(); render::PALETTE_SLOTS];
    arriving.arrival.arrival.status_bar = StatusBarWait::Up;
    let passing = with_readiness(Readiness::Ready);
    let _ = arriving
        .step(
            (&mut room_video, &mut clock, &mut progress),
            crate::production::played::Frame {
                inputs: &inputs(types::Buttons::default()),
                passing: &passing,
                hud: &hud_frame(),
            },
            (&content, &rules()),
        )
        .unwrap();
    let her = arriving.samus.movement.position;
    assert_eq!(
        (her.x.pixel(), her.y.pixel()),
        (Wrapping(0x80), Wrapping(0))
    );
    assert_eq!(arriving.samus.movement.pose.facing, types::Facing::Screen);
    assert!(arriving.station.pad_and_cover.holds_her());
    let screen = arriving.palette.current.0;
    assert!(
        screen[191..193]
            .iter()
            .all(|colour| colour.bits() == 0x7fff)
    );
    assert!(
        screen[193..208]
            .iter()
            .all(|colour| colour.bits() == 0x0123)
    );
    assert_eq!(screen[223], render::Colour::BLACK);
    assert_eq!(
        arriving.palette.target.0[200].bits(),
        0x7fff,
        "the goal is kept"
    );
    assert_eq!(arriving.arrival.arrival.stage, ArrivalStage::FadingIn);
    assert_eq!(arriving.arrival.arrival.brightness, DARK);
    for _ in 0..29 {
        frame(
            &mut arriving,
            (&mut room_video, &mut clock, &mut progress),
            (
                session::modes::WorkStart::Began,
                rooms::doors::PassageWork::Ready,
            ),
            Readiness::NotYet,
        );
    }
    assert_eq!(arriving.arrival.arrival.stage, ArrivalStage::FadingIn);
    assert_eq!(
        arriving.arrival.arrival.brightness.level(),
        Level::new(14).unwrap()
    );
    frame(
        &mut arriving,
        (&mut room_video, &mut clock, &mut progress),
        (
            session::modes::WorkStart::Began,
            rooms::doors::PassageWork::Ready,
        ),
        Readiness::NotYet,
    );
    assert_eq!(arriving.arrival.arrival.stage, ArrivalStage::Playing);
    assert_eq!(arriving.arrival.arrival.brightness, ScreenLight::FULL);
}

#[test]
fn while_the_pad_holds_her_from_her_creation_no_body_of_hers_is_read() {
    let mut content = content();
    content.movement = crate::production::MovementContent::unread();
    let mut arriving = preparing();
    let mut room_video = RoomVideo::default();
    let mut progress = Progress::default();
    let mut clock = arrival_clock();
    arriving.arrival.arrival.status_bar = StatusBarWait::Up;
    let mut passing = with_readiness(Readiness::Ready);
    let mut step = |state: &mut crate::production::played::State, crossing: &Passing| {
        state.step(
            (&mut room_video, &mut clock, &mut progress),
            crate::production::played::Frame {
                inputs: &inputs(types::Buttons::default()),
                passing: crossing,
                hud: &hud_frame(),
            },
            (&content, &rules()),
        )
    };
    let _ = step(&mut arriving, &passing).unwrap();
    assert!(arriving.station.pad_and_cover.holds_her());
    let created = arriving.samus.movement.pose;
    passing.admitted.start = Readiness::NotYet;
    let mut held = 1;
    while arriving.station.pad_and_cover.holds_her() {
        assert!(held < 600, "the pad lets her go");
        let _ = step(&mut arriving, &passing).unwrap();
        assert_eq!(arriving.samus.movement.pose, created, "her moves don't run");
        held += 1;
    }
    let before = arriving.clone();
    assert_eq!(
        step(&mut arriving, &passing),
        Err(crate::production::played::Fault::Player(
            player::Unplayed::Body(created)
        ))
    );
    assert_eq!(arriving, before);
}
