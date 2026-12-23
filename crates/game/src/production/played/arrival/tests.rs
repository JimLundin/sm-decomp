use super::{Begun, Readiness, State};
use crate::production::played::passage::{Admitted, Passing, Timing};
use crate::production::played::room_video::RoomVideo;
use crate::production::played::tests::{clock, content, hud_frame, inputs, passing, rules, state};
use crate::production::played::{Content, Fault, Frame, Outputs};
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

fn preparing(status_bar: StatusBarWait) -> crate::production::played::State {
    let start = state(Vec::new());
    crate::production::played::State {
        arrival: State {
            arrival: ArrivalState {
                status_bar,
                ..ArrivalState::new_game(DARK)
            },
            preparation: Begun::Not,
        },
        ..start
    }
}

fn with_readiness(start: Readiness) -> Passing {
    let usual = passing();
    let admitted = usual.admitted;
    Passing {
        admitted: Admitted { start, ..admitted },
        ..usual
    }
}

struct ArrivalCut {
    clock: super::super::frame::State,
    progress: Progress,
    room_video: RoomVideo,
}

impl ArrivalCut {
    fn new() -> Self {
        Self {
            room_video: RoomVideo::default(),
            progress: Progress::default(),
            clock: arrival_clock(),
        }
    }

    fn step(
        &mut self,
        state: &mut crate::production::played::State,
        frame: Frame<'_>,
        content: &Content,
    ) -> Result<Outputs, Fault> {
        state.step(
            (&mut self.room_video, &mut self.clock, &mut self.progress),
            frame,
            (content, &rules()),
        )
    }

    fn frame(
        &mut self,
        state: &mut crate::production::played::State,
        work_begun: super::super::passage::WorkStart,
        work_done: rooms::doors::PassageWork,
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
                start: Readiness::NotYet,
                ..passing().admitted
            },
        };
        let _ = self
            .step(
                state,
                Frame {
                    inputs: &inputs(types::Buttons::default()),
                    passing: &passing,
                    hud: &hud_frame(),
                },
                &content(),
            )
            .unwrap();
    }
}

#[test]
fn the_preparation_draws_the_random_number_once_and_its_own_waits_count_as_finished_frames() {
    let mut dark = preparing(StatusBarWait::NotBegun);
    let mut cut = ArrivalCut::new();
    let before = dark.clone();
    let initial_random = cut.clock.random;
    cut.frame(
        &mut dark,
        session::modes::WorkStart::Continues,
        rooms::doors::PassageWork::Ready,
    );
    assert_eq!(cut.clock.random, initial_random);
    cut.frame(
        &mut dark,
        session::modes::WorkStart::Began,
        rooms::doors::PassageWork::Pending,
    );
    let drawn = cut.clock.random;
    assert_ne!(drawn, initial_random);
    cut.frame(
        &mut dark,
        session::modes::WorkStart::Began,
        rooms::doors::PassageWork::Ready,
    );
    assert_eq!(cut.clock.random, drawn);
    assert_eq!(cut.clock.finished_frames, 2);
    assert_eq!(dark.arrival.arrival, before.arrival.arrival);
    assert_eq!(dark.samus, before.samus);
    assert_eq!(dark.palette, before.palette);
}

#[test]
fn room_setup_publishes_once_and_leaves_state_when_the_hud_provider_is_missing() {
    let mut state = preparing(StatusBarWait::NotBegun);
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
    let base_content = content();
    let mut plans = base_content.loader.into_plans();
    plans.her.suits[types::suit::Suit::Power] =
        render::SeenColours([render::Colour::new(0x0123).unwrap(); render::SEEN_COLOURS]);
    let content = Content {
        loader: plans.prepare(),
        ..base_content
    };
    let base = preparing(StatusBarWait::Up);
    let mut cut = ArrivalCut::new();
    let palette = base.palette;
    let mut arriving = crate::production::played::State {
        palette: crate::production::played::Palettes {
            target: render::Palette([render::Colour::new(0x7fff).unwrap(); render::PALETTE_SLOTS]),
            ..palette
        },
        ..base
    };
    let passing = with_readiness(Readiness::Ready);
    let _ = cut
        .step(
            &mut arriving,
            Frame {
                inputs: &inputs(types::Buttons::default()),
                passing: &passing,
                hud: &hud_frame(),
            },
            &content,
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
        cut.frame(
            &mut arriving,
            session::modes::WorkStart::Began,
            rooms::doors::PassageWork::Ready,
        );
    }
    assert_eq!(arriving.arrival.arrival.stage, ArrivalStage::FadingIn);
    assert_eq!(
        arriving.arrival.arrival.brightness.level(),
        Level::new(14).unwrap()
    );
    cut.frame(
        &mut arriving,
        session::modes::WorkStart::Began,
        rooms::doors::PassageWork::Ready,
    );
    assert_eq!(arriving.arrival.arrival.stage, ArrivalStage::Playing);
    assert_eq!(arriving.arrival.arrival.brightness, ScreenLight::FULL);
}

#[test]
fn while_the_pad_holds_her_from_her_creation_no_body_of_hers_is_read() {
    let base_content = content();
    let content = Content {
        movement: crate::production::MovementContent::unread(),
        ..base_content
    };
    let mut arriving = preparing(StatusBarWait::Up);
    let mut cut = ArrivalCut::new();
    let mut passing = with_readiness(Readiness::Ready);
    let mut step = |state: &mut crate::production::played::State, crossing: &Passing| {
        cut.step(
            state,
            Frame {
                inputs: &inputs(types::Buttons::default()),
                passing: crossing,
                hud: &hud_frame(),
            },
            &content,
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
