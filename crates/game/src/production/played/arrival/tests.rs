use super::{Begun, Readiness, State};
use crate::production::played::frame::RoomTurnFrame;
use crate::production::played::passage::{Admitted, Passing, Timing};
use crate::production::played::room_video::RoomVideo;
use crate::production::played::tests::{clock, content, hud_frame, inputs, passing, rules, state};
use crate::production::played::{Content, Fault, Frame, OpeningHudArt, Outputs, RoomDisplay};
use core::num::Wrapping;
use render::light::{Level, ScreenLight};
use scenes::arrival::state::{ArrivalStage, ArrivalState, StatusBarWait};
use session::progress::Progress;
use std::array::repeat;
use types::{PadHold, Parts};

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
    fn opening_hud(
        &mut self,
        state: &mut crate::production::played::State,
        passing: &Passing,
        content: &Content,
    ) -> Option<hud::UpperRow> {
        self.prepare(state, passing, content).unwrap().opening_hud
    }

    fn new() -> Self {
        Self {
            room_video: RoomVideo::default(),
            progress: Progress::default(),
            clock: arrival_clock(),
        }
    }

    fn prepare(
        &mut self,
        state: &mut crate::production::played::State,
        passing: &Passing,
        content: &Content,
    ) -> Result<Outputs, Fault> {
        state.prepare(&mut RoomTurnFrame {
            room_video: &mut self.room_video,
            clock: &mut self.clock,
            progress: &mut self.progress,
            turn: Frame {
                inputs: &inputs(types::Buttons::default()),
                passing,
                hud: hud_frame(),
            },
            content,
            rules: &rules(),
            display: RoomDisplay::Encode,
        })
    }

    fn idle(
        &mut self,
        state: &mut crate::production::played::State,
        crossing: &Passing,
        content: &Content,
    ) -> Result<Outputs, Fault> {
        self.step(
            state,
            Frame {
                inputs: &inputs(types::Buttons::default()),
                passing: crossing,
                hud: hud_frame(),
            },
            content,
        )
    }

    fn step(
        &mut self,
        state: &mut crate::production::played::State,
        frame: Frame<'_>,
        content: &Content,
    ) -> Result<Outputs, Fault> {
        state.step(RoomTurnFrame {
            room_video: &mut self.room_video,
            clock: &mut self.clock,
            progress: &mut self.progress,
            turn: frame,
            content,
            rules: &rules(),
            display: RoomDisplay::Encode,
        })
    }

    fn frame(
        &mut self,
        state: &mut crate::production::played::State,
        work_begun: super::super::passage::WorkStart,
        work_done: rooms::doors::PassageWork,
    ) {
        let base = passing().admitted;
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
                ..base
            },
        };
        let _ = self
            .step(
                state,
                Frame {
                    inputs: &inputs(types::Buttons::default()),
                    passing: &passing,
                    hud: hud_frame(),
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

fn with_energy(
    seed: crate::production::played::State,
    whole: u16,
) -> crate::production::played::State {
    let health = seed.health;
    let energy = health.energy;
    crate::production::played::State {
        health: player::health::State {
            energy: player::health::EnergyAmount {
                whole: types::WholeEnergy::new(whole).unwrap(),
                ..energy
            },
            ..health
        },
        ..seed
    }
}

fn with_opening_hud(content: Content, tile: hud::Tile) -> Content {
    let opening = OpeningHudArt {
        frame: hud::OpeningFrame {
            upper_row: repeat(tile),
            lower_rows: hud::HudGrid::filled(tile),
        },
        preview: repeat(repeat(hud::PreviewCell::Empty)),
    };
    Content {
        opening_hud: Some(opening),
        ..content
    }
}

fn publishes_once(
    cut: &mut ArrivalCut,
    state: &mut crate::production::played::State,
    passing: &Passing,
    with_opening: &Content,
) {
    let published = state.hud.clone();
    assert_eq!(
        cut.opening_hud(state, passing, with_opening),
        None,
        "the opening HUD is published once"
    );
    let ready = with_readiness(Readiness::Ready);
    assert_eq!(
        cut.opening_hud(state, &ready, with_opening),
        None,
        "a ready start does not publish the opening HUD again"
    );
    assert_eq!(state.hud, published);
}

#[test]
fn room_setup_publishes_once_and_leaves_state_when_the_hud_provider_is_missing() {
    let mut cut = ArrivalCut::new();
    let content = content();
    let mut state = with_energy(preparing(StatusBarWait::NotBegun), 81);
    let music_wait = with_readiness(Readiness::FinalMusicWait);
    assert_eq!(
        cut.opening_hud(&mut state, &music_wait, &content),
        None,
        "the final music wait shows no opening HUD"
    );
    let passing = with_readiness(Readiness::NotYet);
    for _ in 0..19 {
        assert_eq!(
            cut.opening_hud(&mut state, &passing, &content),
            None,
            "an unready start shows no opening HUD"
        );
    }
    let before = state.clone();
    assert_eq!(
        cut.prepare(&mut state, &passing, &content),
        Err(super::Fault::HudStartup)
    );
    assert_eq!(state, before);

    let tile = state.hud.grid.get(hud::Place { x: 0, y: 0 }).unwrap();
    let with_opening = with_opening_hud(content, tile);
    let output = cut.prepare(&mut state, &passing, &with_opening).unwrap();
    assert_eq!(output.opening_hud, Some(repeat(tile)));
    assert_eq!(state.hud.shown.energy, 81);
    assert_eq!(state.arrival.arrival.status_bar, StatusBarWait::Up);
    assert_eq!(
        state.palette.target.0.get(192..208),
        Some(with_opening.start.own.0.as_slice()),
        "her block's goal takes the start's own as the status bar goes up"
    );
    publishes_once(&mut cut, &mut state, &passing, &with_opening);
}

fn power_suit_content() -> Content {
    let base_content = content();
    let base_plans = base_content.loader.into_plans();
    let mut suits = base_plans.samus.suits;
    suits[types::suit::Suit::Power] =
        render::SeenColours(repeat(render::Colour::new(0x0123).unwrap()));
    let plans = rooms::loader::LoaderPlans {
        samus: rooms::loader::SamusColours {
            suits,
            ..base_plans.samus
        },
        ..base_plans
    };
    Content {
        loader: plans.prepare(),
        ..base_content
    }
}

fn white_goal(base: crate::production::played::State) -> crate::production::played::State {
    let palette = base.palette;
    crate::production::played::State {
        palette: crate::production::played::Palettes {
            target: render::Palette(repeat(render::Colour::new(0x7fff).unwrap())),
            ..palette
        },
        ..base
    }
}

fn fades_in(cut: &mut ArrivalCut, arriving: &mut crate::production::played::State) {
    for _ in 0..29 {
        cut.frame(
            arriving,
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
        arriving,
        session::modes::WorkStart::Began,
        rooms::doors::PassageWork::Ready,
    );
    assert_eq!(arriving.arrival.arrival.stage, ArrivalStage::Playing);
    assert_eq!(arriving.arrival.arrival.brightness, ScreenLight::FULL);
}

fn slot_bits(screen: &[render::Colour], slots: std::ops::Range<usize>) -> Vec<u16> {
    Vec::from_iter(
        screen
            .get(slots)
            .expect("the slots are on the screen")
            .iter()
            .map(|colour| colour.bits()),
    )
}

fn shows_suit_colours(arriving: &crate::production::played::State) {
    let render::Palette(screen) = arriving.palette.current;
    assert_eq!(slot_bits(&screen, 191..193), [0x7fff; 2]);
    assert_eq!(slot_bits(&screen, 193..208), [0x0123; 15]);
    assert_eq!(screen[223], render::Colour::BLACK);
    assert_eq!(
        arriving.palette.target.0[200].bits(),
        0x7fff,
        "the goal is kept"
    );
}

#[test]
fn as_the_start_is_ready_she_arrives_on_the_pad_with_samus_suits_colours_and_the_fade_follows() {
    let content = power_suit_content();
    let mut cut = ArrivalCut::new();
    let mut arriving = white_goal(preparing(StatusBarWait::Up));
    let passing = with_readiness(Readiness::Ready);
    let _ = cut
        .step(
            &mut arriving,
            Frame {
                inputs: &inputs(types::Buttons::default()),
                passing: &passing,
                hud: hud_frame(),
            },
            &content,
        )
        .unwrap();
    let samus = arriving.samus.movement.position;
    assert_eq!(
        (samus.x.pixel(), samus.y.pixel()),
        (Wrapping(0x80), Wrapping(0))
    );
    assert_eq!(arriving.samus.movement.pose.facing, types::Facing::Screen);
    assert_eq!(arriving.station.pad_cover.pad_hold(), PadHold::Holding);
    shows_suit_colours(&arriving);
    assert_eq!(arriving.arrival.arrival.stage, ArrivalStage::FadingIn);
    assert_eq!(arriving.arrival.arrival.brightness, DARK);
    fades_in(&mut cut, &mut arriving);
}

#[test]
fn while_the_pad_holds_samus_from_creation_no_body_of_samus_is_read() {
    let base_content = content();
    let content = Content {
        movement: crate::production::MovementContent::unread(),
        ..base_content
    };
    let mut arriving = preparing(StatusBarWait::Up);
    let mut cut = ArrivalCut::new();
    let passing = with_readiness(Readiness::Ready);
    let _ = cut.idle(&mut arriving, &passing, &content).unwrap();
    assert_eq!(arriving.station.pad_cover.pad_hold(), PadHold::Holding);
    let created = arriving.samus.movement.pose;
    let not_yet = with_readiness(Readiness::NotYet);
    for _ in 1..133 {
        assert_eq!(arriving.station.pad_cover.pad_hold(), PadHold::Holding);
        let _ = cut.idle(&mut arriving, &not_yet, &content).unwrap();
        assert_eq!(arriving.samus.movement.pose, created, "her moves don't run");
    }
    assert_eq!(
        arriving.station.pad_cover.pad_hold(),
        PadHold::Released,
        "the pad lets her go"
    );
    let before = arriving.clone();
    assert_eq!(
        cut.idle(&mut arriving, &not_yet, &content),
        Err(crate::production::played::Fault::Player(
            player::Unplayed::Body(created)
        ))
    );
    assert_eq!(arriving, before);
}
