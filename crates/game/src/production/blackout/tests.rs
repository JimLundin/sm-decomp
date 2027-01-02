use super::{
    BlackoutPhase, BlackoutState, Cartridge, Content, Countdown, Cut, ElevatorArrival,
    ExploredCells, Fault, Figures, Format, Machine, OrdinaryHudInputs, Owners, PassagePublication,
    ScreenLight, ShaftStage, StandingFrame, StandingStrips, State, TimerActivity,
    TimerCentiseconds, Video, Work, WorkPass, frame,
};
use crate::exact::save_files::{BatteryImage, EncodedRun};
use crate::production::played::save_snapshot::SaveLocation;
use crate::state::video::VramWord;
use scenes::blackout::{
    BlackoutPicture, BlackoutTimer, PreparedPicture, RoomName, StatusBarStock, TimerSprite,
    WaitPasses,
};
use types::supplies::{Reserve, ReserveMode, Supplies};
use types::{Area, StationId};

pub(in crate::production) fn ordinary() -> OrdinaryHudInputs {
    OrdinaryHudInputs {
        stock: StatusBarStock(0),
        facing: types::Facing::Screen,
        position: types::Pair {
            x: std::num::Wrapping(0),
            y: std::num::Wrapping(0),
        },
        room: RoomName("Shaft".to_owned()),
        map: ExploredCells::zeroed(),
        mini_map_turn: ::hud::MiniMapTurn::Runs,
        mini_map_power: ::hud::MiniMapPower::On,
    }
}

pub(in crate::production) fn supplies() -> Supplies {
    Supplies {
        energy_capacity: types::WholeEnergy::new(99).unwrap(),
        reserve: Reserve {
            energy: types::WholeEnergy::ZERO,
            capacity: types::WholeEnergy::ZERO,
            mode: ReserveMode::Manual,
        },
        ammunition: enum_map::EnumMap::default(),
    }
}

struct Pending {
    state: State,
    machine: Machine,
    content: Content,
}

fn empty_tables() -> super::Tables {
    let table = crate::exact::sprites::table::admit(
        render::budget::Rules::REFERENCE,
        &crate::state::video::Oam::default(),
    )
    .unwrap();
    super::Tables {
        prepared: table.clone(),
        published: table,
    }
}

fn pending() -> Pending {
    let format = Format::test_format();
    let mut cartridge = Cartridge::power_on(&format, &BatteryImage::zeroed());
    cartridge.state.activate(types::file_select::Slot::Second);
    Pending {
        state: State {
            owners: pending_owners(&format),
            sprites: empty_tables(),
            cursor: crate::state::video::NmiBatch::default().sprites,
            colours: crate::exact::encode::staged::Staged {
                prepared: render::Palette::BLACK,
                published: render::Palette::BLACK,
            },
            platform: None,
            hud: None,
        },
        machine: Machine {
            video: Video::default(),
            cartridge,
            clock: frame::State {
                count: ::hud::FrameCount(7),
                finished_frames: 19,
                random: shared_random::RandomSequence {
                    number: shared_random::RandomNumber(17),
                },
            },
        },
        content: Content {
            format,
            standing: None,
            hud: None,
            ordinary: Some(ordinary()),
            scoped_supplies: Some(supplies()),
            figures: Figures {
                frame: data::spritemap::Spritemap::default(),
                digits: Default::default(),
            },
        },
    }
}

const CERES_START: SaveLocation = SaveLocation {
    area: Area::Ceres,
    station: StationId(0),
};

fn pending_owners(format: &Format) -> Owners {
    Owners {
        scene: BlackoutState {
            phase: BlackoutPhase::AwaitBlank,
            light: ScreenLight::BLACK,
            published: BlackoutPicture {
                light: ScreenLight::FULL,
                timer_sprites: ::std::vec::Vec::from([TimerSprite(29)]),
            },
            pass: WorkPass::Prepared(PreparedPicture {
                timer_sprites: ::std::vec::Vec::from([TimerSprite(31)]),
            }),
            timer: BlackoutTimer {
                time: TimerCentiseconds(0),
                activity: TimerActivity::Active,
            },
            shaft: ShaftStage::Rotating,
        },
        countdown: Countdown::Begun(::hud::BegunCountdown {
            time_left: ::hud::TimeLeft::RUN_OUT,
            age: ::hud::CountdownAge::BEGUN,
            place: ::hud::CountdownPlace::new(types::Pair {
                x: 128 * 256,
                y: 128 * 256,
            })
            .unwrap(),
        }),
        run: format.decode(&EncodedRun::zeroed()),
        live_map: ExploredCells::zeroed(),
        location: CERES_START,
        health: player::health::State {
            energy: player::health::EnergyAmount::ZERO,
            pending_loss: player::health::EnergyAmount::ZERO,
            warning: player::health::Warning::Off,
            protection: player::health::ProtectionFrames::ZERO,
        },
    }
}

fn restored_save(pending_state: State) -> State {
    let owners = pending_state.owners;
    let run = owners.run;
    let profile = run.profile;
    let stock = profile.energy;
    let health = owners.health;
    let energy = health.energy;
    State {
        owners: Owners {
            run: ::save_files::RunSnapshot {
                profile: ::save_files::PlayerProfile {
                    energy: types::supplies::Stock { count: 42, ..stock },
                    ..profile
                },
                ..run
            },
            health: player::health::State {
                energy: player::health::EnergyAmount {
                    whole: types::WholeEnergy::new(24).unwrap(),
                    ..energy
                },
                ..health
            },
            ..owners
        },
        ..pending_state
    }
}

const NEW_CUT: Cut = Cut {
    work: Work::Fresh(ElevatorArrival::Continuing),
    publication: PassagePublication::Held,
    standing: None,
};

#[test]
fn a_restored_save_publishes_the_room_before_dispatching_once() {
    let Pending {
        state: pending_state,
        mut machine,
        content,
    } = pending();
    let mut state = restored_save(pending_state);
    let grey = render::Colour::from_channels([16; 3]);
    state.colours.install(
        Some(render::Palette(std::array::repeat(grey))),
        PassagePublication::Held,
    );
    state
        .sprites
        .prepared
        .horizontal(render::budget::SlotsUsed::NONE, 41)
        .unwrap();
    publish_after_hold(&mut state, &mut machine, &content, grey);
    let run = &state.owners.run;
    let saved = &machine.cartridge.state.cartridge.slots[types::file_select::Slot::Second];
    assert_eq!(run.profile.energy.count, 42);
    assert_eq!(saved.payload.run.profile.energy.count, 24);
    assert_eq!(
        state.owners.scene.published.timer_sprites,
        [TimerSprite(31)]
    );
    assert_dispatches_once(&mut state, &mut machine, &content);
}

fn publish_after_hold(
    state: &mut State,
    machine: &mut Machine,
    content: &Content,
    grey: render::Colour,
) {
    for cut in [
        Cut {
            work: Work::VerticalEnded,
            ..NEW_CUT
        },
        Cut {
            work: Work::SaveCompleted,
            ..NEW_CUT
        },
        NEW_CUT,
        Cut {
            publication: PassagePublication::Publishes,
            ..NEW_CUT
        },
    ] {
        assert_quiet_cut(state, machine, cut, content);
        let shown = if cut.publication.should_publish() {
            grey
        } else {
            render::Colour::BLACK
        };
        assert_eq!(state.colours.published.0.last(), Some(&shown));
    }
}

fn assert_quiet_cut(state: &mut State, machine: &mut Machine, cut: Cut, content: &Content) {
    let report = state.advance(machine, cut, content).unwrap();
    assert_eq!(report.dispatch, None, "report.dispatch must be None");
    assert_eq!(
        state.validate(machine.view(), content).err(),
        None,
        "the advanced state must validate"
    );
    let bytes = canonical::try_to_bytes(state).unwrap();
    assert_eq!(&canonical::from_bytes::<State>(&bytes).unwrap(), state);
}

fn with_last_colour<const COLOURS: usize>(
    cgram: &[crate::state::video::CgramWord; COLOURS],
    word: u16,
) -> [crate::state::video::CgramWord; COLOURS] {
    let (_, kept) = cgram.split_last().expect("a last colour");
    kept.iter()
        .copied()
        .chain([crate::state::video::CgramWord(word)])
        .collect::<Vec<crate::state::video::CgramWord>>()
        .try_into()
        .expect("a whole palette")
}

fn with_shown_last(machine: &Machine, word: u16) -> Machine {
    let video = &machine.video;
    let memory = &video.memory;
    Machine {
        video: crate::state::video::Video {
            memory: crate::state::video::VideoMemory {
                cgram: with_last_colour(&memory.cgram, word),
                ..memory.clone()
            },
            ..video.clone()
        },
        ..machine.clone()
    }
}

fn with_queued_last(machine: &Machine, word: u16) -> Machine {
    let video = &machine.video;
    let batch = &video.batch;
    Machine {
        video: crate::state::video::Video {
            batch: crate::state::video::NmiBatch {
                cgram: with_last_colour(&batch.cgram, word),
                ..batch.clone()
            },
            ..video.clone()
        },
        ..machine.clone()
    }
}

fn assert_interrupted(state: &mut State, machine: &mut Machine, content: &Content) {
    assert_eq!(
        state
            .advance(
                machine,
                Cut {
                    work: Work::Interrupted,
                    publication: PassagePublication::Publishes,
                    standing: None,
                },
                content
            )
            .unwrap()
            .dispatch,
        None,
        "an interrupted cut must not dispatch"
    );
}
fn assert_dispatches_once(state: &mut State, machine: &mut Machine, content: &Content) {
    assert_interrupted(state, machine, content);
    state
        .colours
        .install(Some(render::Palette::BLACK), PassagePublication::Held);
    let grey = render::Colour::from_channels([16; 3]);
    let mut greyed = with_queued_last(&with_shown_last(machine, 0x8000), 0x1234);
    state
        .sprites
        .prepared
        .horizontal(render::budget::SlotsUsed::NONE, 17)
        .unwrap();
    greyed
        .video
        .memory
        .show_oam(crate::state::video::Oam::default());
    let dispatch = state
        .advance(&mut greyed, NEW_CUT, content)
        .unwrap()
        .dispatch
        .unwrap();
    assert_eq!(dispatch.colours.0.last(), Some(&grey));
    assert_eq!(dispatch.sprites.entries().first().unwrap().column, 41);
    assert_eq!(
        state.advance(machine, NEW_CUT, content).unwrap().dispatch,
        None,
        "an unchanged picture must not dispatch again"
    );
}

fn lit_room(state: State, phase: BlackoutPhase) -> State {
    let owners = state.owners;
    let scene = owners.scene;
    State {
        owners: Owners {
            scene: BlackoutState {
                phase,
                light: ScreenLight::FULL,
                pass: WorkPass::Finished,
                ..scene
            },
            ..owners
        },
        ..state
    }
}

const RESTORED_CUTS: [Cut; 4] = [
    Cut {
        work: Work::VerticalEnded,
        publication: PassagePublication::Held,
        standing: None,
    },
    Cut {
        work: Work::SaveCompleted,
        publication: PassagePublication::Held,
        standing: None,
    },
    Cut {
        work: Work::Interrupted,
        publication: PassagePublication::Publishes,
        standing: None,
    },
    Cut {
        work: Work::Fresh(ElevatorArrival::Continuing),
        publication: PassagePublication::Held,
        standing: None,
    },
];

fn pending_blackout() -> crate::production::Production {
    use crate::production::{Production, Rules, SceneContent};
    let Pending {
        state,
        machine,
        content,
    } = pending();
    Production::admit_scene_state(
        crate::State {
            mode: Some(crate::ModeState::Blackout(Box::new(state))),
            video: Some(Box::new(machine.video).into()),
            cartridge: Some(Box::new(machine.cartridge)),
            frame_clock: Some(machine.clock),
            ..crate::State::default()
        },
        SceneContent::Blackout(Box::new(content)),
        Rules::default(),
    )
    .unwrap()
}

#[test]
fn played_refuses_blackout_state_even_with_the_room_identity() {
    use crate::production::played::tests::{
        advance_clock_turn, content, ordinary_clock_snapshot, rules,
    };
    use crate::production::{AdmissionFault, Production, RoomAdmission, SavedProduction};
    let blackout = pending_blackout();
    let entry = RoomAdmission::new(content(), rules()).unwrap();
    let mut live = entry.admit(ordinary_clock_snapshot()).unwrap();
    let before = live.save().unwrap();
    let foreign = SavedProduction {
        state: blackout.save().unwrap().state,
        ..before.clone()
    };
    assert_eq!(live.independent(), None);
    let reason = crate::production::scope::RoomState::decode(&foreign.state).unwrap_err();
    let fault = AdmissionFault::Checkpoint(reason);
    assert_eq!(entry.restore(&foreign).err().as_ref(), Some(&fault));
    let local = live.restore_from(&foreign);
    assert_eq!(local, Err(fault));
    assert_eq!(
        local,
        Production::restore(
            &foreign,
            live.checkpoint_content(),
            live.full_context().rules
        )
    );
    assert_eq!(live.save().unwrap(), before);
    let mut resumed = live.restore_from(&before).unwrap();
    let turn = advance_clock_turn(&mut live).unwrap();
    assert_eq!(advance_clock_turn(&mut resumed), Ok(turn));
    assert_eq!(live, resumed);
}

#[test]
fn a_checkpoint_restores_the_scene_and_the_carried_owners() {
    let Pending {
        mut state,
        mut machine,
        content,
    } = pending();
    for phase in [
        BlackoutPhase::Shaft,
        BlackoutPhase::Hold(WaitPasses::new(37).unwrap()),
        BlackoutPhase::Fade,
    ] {
        let lit = lit_room(state.clone(), phase);
        assert_eq!(lit.validate(machine.view(), &content), Ok(()));
        assert_restores(&lit.owners);
    }
    assert_restores(&state.owners);
    for cut in RESTORED_CUTS {
        let _ = state.advance(&mut machine, cut, &content).unwrap();
        assert_eq!(state.validate(machine.view(), &content), Ok(()));
        assert_restores(&state.owners);
    }
}

fn assert_restores(owners: &crate::production::blackout::Owners) {
    assert_eq!(
        canonical::from_bytes(&canonical::try_to_bytes(owners).unwrap()).as_ref(),
        Ok(owners)
    );
}

#[test]
fn stored_shaft_and_fade_tags_restore_distinct_room_phases() {
    let Pending {
        state: pending_state,
        ..
    } = pending();
    let state = lit_room(pending_state, BlackoutPhase::Shaft);
    let mut wire = canonical::try_to_bytes(&state.owners).unwrap().into_vec();
    for (stored_tag, phase) in [(0, BlackoutPhase::Shaft), (2, BlackoutPhase::Fade)] {
        wire.get_mut(..1).expect("a stored tag").fill(stored_tag);
        let restored =
            canonical::from_raw_bytes::<crate::production::blackout::Owners>(&wire).unwrap();
        assert_eq!(restored.scene.phase, phase);
    }
}

#[test]
fn an_unpublished_departure_cannot_be_admitted_as_finished() {
    let Pending {
        state: pending_state,
        machine,
        content,
        ..
    } = pending();
    let owners = pending_state.owners;
    let scene = owners.scene;
    let state = State {
        owners: Owners {
            scene: BlackoutState {
                pass: WorkPass::Finished,
                ..scene
            },
            ..owners
        },
        ..pending_state
    };
    assert_eq!(state.validate(machine.view(), &content), Err(Fault::State));
}

fn strip(count: usize) -> data::assets::samus::TileStrip {
    use data::assets::art::{Tile, TileSheet};
    let mut tile = Tile::default();
    for pixel in tile.0[0].iter_mut().rev().take(count) {
        *pixel = 1;
    }
    data::assets::samus::TileStrip::new(TileSheet(Vec::from([tile]))).unwrap()
}

const fn standing_piece() -> player::appearance::BodyPiece {
    use player::appearance::BodyPiece;
    use render::SpriteSet;
    use render::sprite::{SpriteLook, SpritePicture, SpritePriority, SpriteSize};
    BodyPiece {
        position: types::Pair { x: -3, y: -4 },
        style: SpriteLook {
            picture: SpritePicture::from_wrapped(7),
            colour_row: SpriteSet::of::<3>(),
            size: SpriteSize::Large,
            priority: SpritePriority::from_wrapped(2),
            flip: types::Flip::Across,
        },
    }
}

fn standing_art() -> data::assets::samus::body::Standing {
    use data::assets::samus::body::{Standing, StandingStripId};
    use player::appearance::{
        ArtDisplacement, BodyHalf, ElevatorArt, StandingPoseArt, StandingStepArt, Step,
    };
    let piece = standing_piece();
    let standing = StandingPoseArt {
        displacement: ArtDisplacement(-2),
        steps: [(
            Step(0),
            StandingStepArt {
                upper: BodyHalf {
                    pieces: Vec::from([piece]),
                    first_strip: StandingStripId(0),
                    second_strip: None,
                },
                lower: BodyHalf {
                    pieces: Vec::from([piece]),
                    first_strip: StandingStripId(1),
                    second_strip: Some(StandingStripId(2)),
                },
            },
        )]
        .into(),
    };
    Standing {
        pictures: ElevatorArt {
            left: standing.clone(),
            right: standing,
        },
        uploads: (0..3)
            .map(|id| (StandingStripId(id), strip(usize::from(id).strict_add(1))))
            .collect(),
    }
}

fn standing_frame() -> StandingFrame {
    use player::appearance::{ElevatorProjection, ShaftView, Step};
    use player::pose::Body;
    use player::pose::{Action, Aim, Gun, Legs, Pose};
    use types::{Facing, Pair};

    StandingFrame {
        pose: Pose {
            body: Body::Upright,
            action: Action::Still,
            facing: Facing::Right,
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        },
        step: Step(0),
        projection: ElevatorProjection {
            centre: Pair { x: 2, y: 28 },
            pivot: Pair { x: 0, y: 0 },
            camera_origin: Pair { x: 0, y: 0 },
            carried_view: ShaftView {
                diagonal: 256,
                cross: 0,
            },
        },
    }
}

fn pending_standing() -> Pending {
    let Pending {
        state: unlit,
        machine,
        content,
    } = pending();
    let state = lit_room(unlit, BlackoutPhase::Hold(WaitPasses::new(37).unwrap()));
    Pending {
        state,
        machine,
        content: Content {
            standing: Some(standing_art()),
            ..content
        },
    }
}

#[test]
fn standing_rows_and_oam_wait_for_publication_across_a_checkpoint() {
    use crate::state::video::{Oam, OamEntry};

    let Pending {
        mut state,
        mut machine,
        content,
    } = pending_standing();
    machine.video.memory.vram.write_word(0x6100, 0x55);
    let mut low = machine.video.batch.oam.low;
    low[2] = OamEntry {
        x: 11,
        y: 18,
        tile: 29,
        attributes: 33,
    };
    machine.video.batch.stage_oam(&Oam {
        low,
        ..machine.video.batch.oam
    });
    let live = machine.video.memory.clone();
    let prepared = state
        .advance(
            &mut machine,
            Cut {
                work: Work::Fresh(ElevatorArrival::Continuing),
                publication: PassagePublication::Held,
                standing: Some(standing_frame()),
            },
            &content,
        )
        .unwrap();
    assert_eq!(machine.video.memory, live);
    assert_eq!(prepared.standing_publication, StandingStrips::default());
    let checkpoint = Checkpoint { state, machine };
    let saved = canonical::try_to_bytes(&checkpoint).unwrap();
    let restored: Checkpoint = canonical::from_bytes(&saved).unwrap();
    assert_eq!(restored, checkpoint);
    check_standing_publication(restored, &content, &live);
}

#[derive(serde::Serialize, serde::Deserialize, Debug, PartialEq, Eq)]
struct Checkpoint {
    state: State,
    machine: Machine,
}

struct ExpectedWord {
    address: VramWord,
    expected: u16,
}

const STANDING_VRAM_WORDS: [ExpectedWord; 4] = [
    ExpectedWord {
        address: VramWord(0x6000),
        expected: 1,
    },
    ExpectedWord {
        address: VramWord(0x6100),
        expected: 0x55,
    },
    ExpectedWord {
        address: VramWord(0x6080),
        expected: 3,
    },
    ExpectedWord {
        address: VramWord(0x6180),
        expected: 7,
    },
];

fn check_standing_publication(
    restored: Checkpoint,
    content: &Content,
    live: &crate::state::video::VideoMemory,
) {
    let mut checkpoint = restored;
    let strips = checkpoint.machine.video.batch.standing_strips;
    assert_eq!(strips.upper_second, None);
    let pending_oam = checkpoint.machine.video.batch.oam;
    assert_eq!(checkpoint.machine.video.batch.sprites.used().count(), 2);
    assert_ne!(pending_oam, live.oam);

    let suspended = Cut {
        work: Work::Interrupted,
        publication: PassagePublication::Held,
        standing: None,
    };
    let held = checkpoint
        .state
        .advance(&mut checkpoint.machine, suspended, content)
        .unwrap();
    assert_eq!(&checkpoint.machine.video.memory, live);
    assert_eq!(checkpoint.machine.video.batch.oam, pending_oam);
    assert_eq!(checkpoint.machine.video.batch.sprites.used().count(), 2);
    assert_eq!(checkpoint.machine.video.batch.standing_strips, strips);
    assert_eq!(held.standing_publication, StandingStrips::default());
    let mut expected_oam = pending_oam;
    for unused in expected_oam.low.iter_mut().skip(2) {
        *unused = crate::state::video::OamEntry { y: 240, ..*unused };
    }
    check_publishing_standing(&mut checkpoint, content, strips, &expected_oam);
}

fn check_publishing_standing(
    checkpoint: &mut Checkpoint,
    content: &Content,
    strips: StandingStrips,
    expected_oam: &crate::state::video::Oam,
) {
    let publish = Cut {
        work: Work::Interrupted,
        publication: PassagePublication::Publishes,
        standing: None,
    };
    let mut incomplete = content.clone();
    incomplete.standing.as_mut().unwrap().uploads.clear();
    let encoded = canonical::try_to_bytes(checkpoint).unwrap();
    assert_eq!(
        checkpoint
            .state
            .advance(&mut checkpoint.machine, publish, &incomplete),
        Err(Fault::StandingPicture)
    );
    assert_eq!(canonical::try_to_bytes(checkpoint).unwrap(), encoded);
    let published = checkpoint
        .state
        .advance(&mut checkpoint.machine, publish, content)
        .unwrap();
    assert_eq!(&checkpoint.machine.video.memory.oam, expected_oam);
    assert_eq!(checkpoint.machine.video.batch.sprites.used().count(), 0);
    assert_eq!(published.standing_publication, strips);
    assert_standing_words(&checkpoint.machine.video.memory);
    let repeated = checkpoint
        .state
        .advance(&mut checkpoint.machine, publish, content)
        .unwrap();
    assert_eq!(repeated.standing_publication, StandingStrips::default());
}

fn assert_standing_words(memory: &crate::state::video::VideoMemory) {
    for ExpectedWord {
        address: VramWord(address),
        expected,
    } in STANDING_VRAM_WORDS
    {
        let word = usize::from(address);
        assert_eq!(memory.vram.as_slice().get(word), Some(&expected));
    }
}

struct StandingRefusal {
    standing: StandingFrame,
    expected: Fault,
}

fn standing_refusals() -> [StandingRefusal; 2] {
    use player::appearance::Step;
    use player::pose::{Aim, Pose};
    let frame = standing_frame();
    let frame_pose = frame.pose;
    let wrong_aim = StandingFrame {
        pose: Pose {
            aim: Aim::Up,
            ..frame_pose
        },
        ..frame
    };
    let missing_step = StandingFrame {
        step: Step(1),
        ..frame
    };
    [
        StandingRefusal {
            standing: wrong_aim,
            expected: Fault::StandingPose,
        },
        StandingRefusal {
            standing: missing_step,
            expected: Fault::StandingArt,
        },
    ]
}

#[test]
fn unsupported_standing_looks_leave_the_room_unchanged() {
    let Pending {
        mut state,
        mut machine,
        content,
    } = pending_standing();
    let before = state.clone();
    let prior_machine = machine.clone();
    for StandingRefusal { standing, expected } in standing_refusals() {
        let result = state.advance(
            &mut machine,
            Cut {
                work: Work::Fresh(ElevatorArrival::Continuing),
                publication: PassagePublication::Publishes,
                standing: Some(standing),
            },
            &content,
        );
        assert_eq!(result, Err(expected));
        assert_eq!(state, before);
        assert_eq!(machine, prior_machine);
    }
}

mod standing;

fn paired_blackout() -> crate::production::Production {
    use crate::production::{Production, Rules, System};
    let seed = pending_blackout();
    let mut world = seed.scene_scope().unwrap().checkpoint();
    world.keep_progress(session::progress::Progress::default());
    Production::admit_world(
        world,
        types::set_of([System::Scene, System::Progress]),
        seed.checkpoint_content(),
        Rules::default(),
    )
    .unwrap()
}

#[test]
fn a_blackout_retries_progress_and_resumes_every_publication() {
    use crate::production::{
        FrameInput, Production, ProductionFault, Rules, SceneFrame, System, Unsupported,
    };
    let mut live = paired_blackout();
    let before = live.save().unwrap();
    let reports = [session::progress::Report::ZebetiteDestroyed];
    assert_eq!(
        live.advance(reports.as_slice().into()),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Scene)
        ))
    );
    assert_eq!(live.save().unwrap(), before);
    let mut expected = pending();
    for cut in RESTORED_CUTS {
        let input = FrameInput {
            scene: Some(SceneFrame::Blackout(cut)),
            progress: Some(&reports),
            ..FrameInput::default()
        };
        let saved = live.save().unwrap();
        let mut resumed =
            Production::restore(&saved, live.checkpoint_content(), Rules::default()).unwrap();
        let turn = live.advance(input).unwrap();
        assert_eq!(resumed.advance(input).unwrap(), turn);
        assert_eq!(resumed, live);
        let _ = expected
            .state
            .advance(&mut expected.machine, cut, &expected.content)
            .unwrap();
        assert_blackout_matches(&live, &expected);
    }
    assert_eq!(live.progress().unwrap().zebetites.get(), 4);
}

fn assert_blackout_matches(live: &crate::production::Production, expected: &Pending) {
    assert_eq!(live.scoped_blackout(), Some(&expected.state));
    assert_eq!(live.video(), Some(&expected.machine.video));
    assert_eq!(live.frame_clock(), Some(expected.machine.clock));
    assert_eq!(live.cartridge(), Some(&expected.machine.cartridge));
    assert_eq!(live.blackout_supplies(), Some(supplies()));
    assert_eq!(
        live.battery(),
        expected.machine.cartridge.image(&expected.content.format)
    );
}

#[test]
fn selected_blackout_requires_the_machine_at_admission() {
    use crate::production::{AdmissionFault, Production, Rules};
    let seed = pending_blackout();
    let world = seed.scene_scope().unwrap().checkpoint();
    for (incomplete, fault) in [
        (
            crate::State {
                video: None,
                ..world.clone()
            },
            AdmissionFault::Blackout(Fault::State),
        ),
        (
            crate::State {
                cartridge: None,
                ..world.clone()
            },
            AdmissionFault::WrongScope,
        ),
        (
            crate::State {
                frame_clock: None,
                ..world
            },
            AdmissionFault::WrongScope,
        ),
    ] {
        let admitted = Production::admit_world(
            incomplete,
            seed.selection(),
            seed.checkpoint_content(),
            Rules::default(),
        );
        assert_eq!(admitted, Err(fault));
    }
}
