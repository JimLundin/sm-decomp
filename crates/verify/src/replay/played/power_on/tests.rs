use super::{Compared, Screen, upload_ended};
use oracle_record::{ApuAccess, ApuAccessKind};
use screens_boot::{FinishedFrames, HoldFrames, PowerOnStage, PowerOnState};
use types::light::{Level, ScreenLight};

#[test]
#[ignore = "pinned record cache and player ROM"]
fn first_requested_nmi_programs_oam_dma() {
    let sources = crate::replay::played::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on").unwrap();
    let mut previous = rows.record(0).unwrap();
    let began = previous.clone();
    let mut run = super::Run::begin(&sources.rom, &previous, &rows, "any-power-on").unwrap();
    run.compare_carried_hardware(&previous, 0).unwrap();
    for cut in 1..=18 {
        let current = rows.record(cut).unwrap();
        run.step(&began, &previous, &current, cut).unwrap();
        previous = current;
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shaft_carries_completed_hdma_until_the_vblank_reload() {
    use crate::replay::landing_site::channel;
    use game::state::video::Video;
    use import::rom::Rom;

    let sources = crate::replay::played::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on").unwrap();
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let programs = import::countdown::shaft_raster(rom.lorom()).unwrap();
    let channels = [2, 3, 7];
    let mut video = Video::default();
    video.finish_shaft_hdma(&programs);
    for cut in 13_031..=13_313 {
        if cut == 13_312 {
            for (index, program) in channels.into_iter().zip(programs) {
                assert!(
                    video
                        .dma
                        .get_mut(index)
                        .unwrap()
                        .restart_indirect_hdma(program.opening),
                    "opening HDMA descriptor {index}",
                );
            }
        }
        let current = rows.record(cut).unwrap();
        for index in channels {
            let matches =
                video.dma.get(index).copied() == current.ppu.dma.get(index).copied().map(channel);
            assert!(matches, "video.dma[{index}] at movie cut {cut}");
        }
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn power_on_resumes_after_opening_and_battle_setup() {
    const DEMO_NEW_KEYS: crate::source::WramWord = crate::source::WramWord {
        name: "DEMO_NEW_KEYS",
        offset: 0x0a86,
    };
    const SHOOT: u16 = 0x0040;
    const FIRST_MISSILE: u64 = 2310;
    const LAST_HELD_CUT: u64 = 7512;
    let sources = crate::replay::played::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on").unwrap();
    let mut previous = rows.record(0).unwrap();
    let mut began = previous.clone();
    let mut uninterrupted =
        super::Run::begin(&sources.rom, &previous, &rows, "any-power-on").unwrap();
    let mut resumed = Vec::<super::Run>::new();
    let checkpoints = [569, 2219, 2320, 2325, 2350, 3517, 4323];
    for cut in 1..=LAST_HELD_CUT {
        let frame = rows.record(cut).unwrap();
        if cut == FIRST_MISSILE {
            assert!(super::super::finished(&frame));
            assert_ne!(super::word(&frame.wram, DEMO_NEW_KEYS).unwrap() & SHOOT, 0);
        }
        uninterrupted.step(&began, &previous, &frame, cut).unwrap();
        for fork in &mut resumed {
            fork.step(&began, &previous, &frame, cut).unwrap();
            assert_eq!(fork.state, uninterrupted.state, "front end at {cut}");
            assert_eq!(
                fork.cartridge, uninterrupted.cartridge,
                "cartridge at {cut}"
            );
        }
        if checkpoints.contains(&cut) {
            assert!(!super::super::finished(&frame));
            resumed.push(uninterrupted.clone());
        }
        if [2474, 2614, 2615].contains(&cut) {
            resumed.push(uninterrupted.clone());
        }
        if super::super::finished(&frame) {
            began = frame.clone();
        }
        previous = frame;
    }
    assert_eq!(resumed.len(), checkpoints.len() + 3);
}

fn discovery_seed(
    sources: &crate::replay::Sources,
    lock: &crate::lock::Lock,
    seed: &oracle_record::FrameRecord,
    fight: &crate::replay::index::Case,
) -> (super::Run, super::Scenes) {
    use crate::replay::{intro_rooms, played::frame};
    use game::production::played::{frame::Counts, intro_rooms as rooms};

    let mut power_row = super::super::open_rows(sources, lock, "any-power-on").unwrap();
    let mut previous = power_row.record(0).unwrap();
    let mut began = previous.clone();
    let mut run = super::Run::begin(&sources.rom, &previous, &power_row, "any-power-on").unwrap();

    // Take the chosen file and its loan from their ordinary entry. The local window then
    // admits the preceding scene, actor, latch and frame counts once at the page-two cut.
    let mut fight_rows = super::super::open_rows(sources, lock, &fight.row).unwrap();
    let first_turn = fight_rows
        .record(fight.end.cut_inclusive)
        .unwrap()
        .video_frame;
    for cut in 1..=u64::from(first_turn.checked_sub(previous.video_frame).unwrap()) {
        let current = power_row.record(cut).unwrap();
        run.step(&began, &previous, &current, cut).unwrap();
        if super::super::finished(&current) {
            began = current.clone();
        }
        previous = current;
    }

    let mut scenes = super::Scenes::import(&sources.rom, super::Part::Delivery).unwrap();
    let super::front_end::State::Screens(screens) = &mut run.state else {
        panic!("intro front end");
    };
    let super::front_end::Screen::Intro(intro) = &mut screens.screen else {
        panic!("intro playing");
    };
    let appearance = crate::replay::appearance::Content::load(&sources.rom).unwrap();
    intro.scene = scenes.page_two_seed(seed).unwrap();
    intro.actors.rooms = Some(rooms::State::new(
        intro_rooms::actor(&seed.wram, &appearance).unwrap(),
        None,
    ));
    intro.actors.entry.supplies.ammunition[types::save_files::Ammunition::Missiles].current =
        super::word(&seed.wram, super::source::SAMUS_MISSILES).unwrap();
    intro.actors.battle = None;
    screens.counts = Counts {
        finished_frames: super::word(&seed.wram, super::source::NMI_FRAME_COUNTER_WORD).unwrap(),
        random: frame::random(&seed.wram).unwrap(),
    };

    (run, scenes)
}

fn checked_discovery_room<'a>(
    cut: u64,
    first: u64,
    state: &'a super::front_end::State,
    scenes: &mut super::Scenes,
    previous: &oracle_record::FrameRecord,
    current: &oracle_record::FrameRecord,
) -> &'a super::front_end::DiscoveryRoom {
    use crate::replay::intro_rooms;
    use game::production::played::intro_rooms as rooms;
    use types::discovery::DiscoveryOrder;

    let super::front_end::State::Screens(screens) = state else {
        panic!("discovery front end at {cut}");
    };
    let super::front_end::Screen::Intro(intro) = &screens.screen else {
        panic!("discovery intro at {cut}");
    };
    let (expected, actual) = scenes.compared(current, &intro.scene).unwrap();
    super::differs(&expected, &actual, cut).unwrap();
    let was_shown = intro_rooms::fight_shown(&previous.wram).unwrap();
    let finished = super::super::finished(current);
    let discovery = intro.actors.discovery.as_ref().unwrap();
    let room = intro.actors.rooms.as_ref().unwrap();
    if cut == first {
        assert!(!finished);
        assert!(room.pending());
        assert_eq!(room.active(), Some(rooms::Start::Discovery));
        assert_eq!(
            intro.scene.intro.stage,
            types::intro::IntroStage::IntoDiscovery
        );
    }
    if cut == first.saturating_add(1) {
        assert!(finished);
        assert!(!room.pending());
    }
    if discovery.encounter().order != DiscoveryOrder::Hidden || was_shown {
        let (centre, pad) = intro_rooms::discovery_actor(&current.wram).unwrap();
        assert!(
            room.actor.samus.movement.position == centre,
            "discovery room position at {cut}"
        );
        assert!(
            room.actor.carry.demo == pad,
            "discovery demo controls at {cut}"
        );
    }
    discovery
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn discovery_plays_from_page_two_and_resumes_across_interruptions() {
    use crate::replay::{discovery, index::Index};
    use std::io::Write as _;

    let sources = crate::replay::played::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let index = Index::parse(include_str!(
        "../../../../../../scenarios/replay/index.toml"
    ))
    .unwrap();
    let named = |id: &str| index.cases.iter().find(|case| case.id.0 == id).unwrap();
    let case = named("discovery/egg-to-page-three");
    let window = case.cache_window().unwrap();
    let cuts = window.cuts;
    let mut rows = super::super::open_rows(&sources, &lock, window.row).unwrap();
    let mut previous = rows.record(window.origin).unwrap();
    let (mut run, mut scenes) = discovery_seed(
        &sources,
        &lock,
        &previous,
        named("intro-rooms/fight-first-turn"),
    );
    let mut began = previous.clone();
    let mut controller = super::Controller::seeded(&previous.wram).unwrap();
    let mut witness = discovery::PlayedWitness::default();
    let mut restored = Vec::new();
    let mut recorded_interruptions = 0;
    for cut in cuts.clone() {
        let current = rows.record(cut).unwrap();
        let finished = super::super::finished(&current);
        let pressed = super::screens::pressed(controller);
        let answers = super::Borrowed::read(&began, &previous, &current).unwrap();
        let end = super::FrameInput {
            work: if finished {
                types::FrameEnd::OneFinished(pressed)
            } else {
                types::FrameEnd::NoneFinished
            },
            upload: super::DriverUpload::Continuing,
        };
        let advance = |state: &mut super::front_end::State, cartridge: &mut super::Cartridge| {
            state
                .step_with_cartridge(
                    cartridge,
                    &run.format,
                    &super::CartridgeFrame {
                        end,
                        in_flight: pressed,
                        rules: &super::RULES,
                        content: &run.content,
                        platform: &answers,
                    },
                )
                .unwrap_or_else(|fault| panic!("discovery production cut {cut}: {fault:?}"))
        };
        let sound = advance(&mut run.state, &mut run.cartridge);
        for (state, cartridge) in &mut restored {
            assert!(advance(state, cartridge) == sound, "sound at {cut}");
            assert!(*state == run.state, "front end at {cut}");
            assert!(*cartridge == run.cartridge, "cartridge at {cut}");
        }
        let discovery = checked_discovery_room(
            cut,
            *cuts.start(),
            &run.state,
            &mut scenes,
            &previous,
            &current,
        );
        let publication =
            (finished || cut == *cuts.start()).then(|| discovery.publication.as_ref().unwrap());
        witness
            .check(
                &previous,
                &current,
                discovery.encounter(),
                publication,
                sound,
                cut,
            )
            .unwrap();
        recorded_interruptions += usize::from(!discovery::completed(&previous, &current));
        if !finished {
            restored.push((run.state.clone(), run.cartridge.clone()));
        }
        controller = controller.read(current.pad.0, super::polled(&current));
        if finished {
            began = current.clone();
        }
        previous = current;
    }
    assert_eq!(restored.len(), recorded_interruptions);
    writeln!(
        std::io::stdout().lock(),
        "DISCOVERY_LOCAL cuts={} interrupted_checkpoints={} end={}",
        cuts.end().saturating_sub(window.origin),
        restored.len(),
        cuts.end(),
    )
    .unwrap();
}

fn write(port: u8, value: u8) -> ApuAccess {
    ApuAccess {
        kind: ApuAccessKind::CpuWrite,
        port,
        value,
    }
}

#[test]
fn the_upload_ends_with_a_zero_size_after_the_entry() {
    let read = ApuAccess {
        kind: ApuAccessKind::CpuRead,
        ..write(0, 0)
    };
    let end = [
        write(2, 0x00),
        write(3, 0x15),
        read,
        write(1, 0),
        write(0, 0xCD),
    ];
    assert!(upload_ended(&end));
    // A data byte of 0 follows the counter on port 0; a block's start has a size above 0.
    assert!(!upload_ended(&[write(0, 7), write(1, 0)]));
    assert!(!upload_ended(&[write(2, 0), write(3, 0x15), write(1, 1)]));
    assert!(!upload_ended(&[]));
}

fn state(stage: PowerOnStage) -> PowerOnState {
    PowerOnState {
        stage,
        screen: ScreenLight::Blank(Level::FULL),
        frames: FinishedFrames::ZERO,
    }
}

#[test]
fn the_count_is_compared_from_the_third_cut_after_the_upload_ends() {
    let settling = state(PowerOnStage::Settling);
    let counted = |cut| Compared::at(settling, settling, false, Some(253), cut).finished_frames;
    assert_eq!(
        [253, 254, 255, 256].map(counted),
        [false, false, false, true]
    );
    let loading = state(PowerOnStage::SoundLoading);
    assert!(Compared::at(loading, loading, false, None, 200).finished_frames);
    let quiet = state(PowerOnStage::BeforeLogo);
    let compared = Compared::at(quiet, quiet, false, None, 3);
    assert_eq!(
        (compared.screen, compared.finished_frames, compared.hold),
        (Screen::Blank, false, false)
    );
    let held = state(PowerOnStage::Held(HoldFrames(5)));
    assert!(Compared::at(held, held, true, None, 40).hold);
    let full = state(PowerOnStage::Brightening);
    assert!(!Compared::at(full, held, true, None, 32).hold);
}
