use super::{Compared, Counter, CutEnd, ObservedCut, Screen, UploadTiming, upload_ended};
use oracle_record::{ApuAccess, ApuAccessKind};
use render::light::{Level, ScreenLight};
use scenes::boot::{FinishedFrames, LogoHoldFrames, PowerOnStage, PowerOnState};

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
        run.step(&began, ObservedCut::new(&previous, &current, cut), None)
            .unwrap();
        previous = current;
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn power_on_holds_flashback_protection() {
    const FLASHBACK_RING_NEXT_CUT: u64 = 2_388;
    let sources = super::super::tests::sources();
    let ending = super::super::play(&sources, "any-power-on", 0, FLASHBACK_RING_NEXT_CUT).unwrap();
    assert_eq!(
        (ending.held, ending.stop),
        (FLASHBACK_RING_NEXT_CUT, super::super::Stop::End)
    );
    let no_seed: &[&str] = &[];
    assert_eq!(ending.seed_held, no_seed);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn flashback_hide_finishes_room_turn_and_suppresses_live_shot() {
    use game::production::played::intro_missiles;
    use player::health::ProtectionFrames;
    use projectiles::{ScreenOrigin, ShotSlot};
    use scenes::intro::state::FightVisibility;
    use types::Pair;

    const FIRST_MISSILE: u64 = 2_310;
    const HIDE: u64 = 2_867;

    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let row = "any-power-on";
    let mut rows = super::super::open_rows(&sources, &lock, row).unwrap();
    let mut previous = rows.record(0).unwrap();
    let mut began = previous.clone();
    let mut run = super::Run::begin(&sources.rom, &previous, &rows, row).unwrap();
    let mut missile = None;
    for cut in 1..HIDE {
        let current = rows.record(cut).unwrap();
        let observed = ObservedCut::new(&previous, &current, cut);
        run.step(&began, observed, None).unwrap();
        if cut == FIRST_MISSILE {
            let actor = &intro_actors(&mut run.owners.state)
                .rooms
                .as_ref()
                .unwrap()
                .actor;
            missile = Some(actor.shots.slots[ShotSlot::Slot0].clone());
        }
        if observed.finished() {
            began = current.clone();
        }
        previous = current;
    }

    let current = rows.record(HIDE).unwrap();
    let observed = ObservedCut::new(&previous, &current, HIDE);
    assert!(observed.finished());
    let mut constructed = run.owners.clone();
    let room = intro_actors(&mut constructed.state).rooms.as_mut().unwrap();
    let shot = missile.unwrap();
    assert!(matches!(shot, projectiles::ShotState::Flying { .. }));
    let start = shot.body().unwrap().position;
    room.actor.shots.slots[ShotSlot::Slot0] = shot;
    room.actor.shots.count = projectiles::ShotCount(1);
    room.actor.health.protection = ProtectionFrames::new(2).unwrap();

    let answers = super::Borrowed::read(&began, &previous, None).unwrap();
    let pressed = super::screens::pressed(run.controller);
    let input = super::front_end::Cut {
        end: super::FrameInput {
            work: scenes::menu::FrameEnd::OneFinished(pressed),
            upload: super::DriverUpload::Continuing,
        },
        in_flight: pressed,
        platform: &answers,
    };
    assert_eq!(
        playing_intro(&mut constructed.state).scene.intro.fight,
        FightVisibility::InFront
    );
    run.admitted
        .advance(
            (
                &mut constructed,
                &mut run.video,
                &mut run.cartridge,
                &mut run.frame,
            ),
            input,
        )
        .unwrap();
    let intro = playing_intro(&mut constructed.state);
    let room = intro.actors.rooms.as_ref().unwrap();
    let battle = intro.actors.battle.as_ref().unwrap();
    assert_eq!(intro.scene.intro.fight, FightVisibility::Hidden);
    assert_eq!(
        room.actor.health.protection.get(),
        1,
        "hide room protection turn"
    );
    let shot = &room.actor.shots.slots[ShotSlot::Slot0];
    assert_ne!(
        shot.body().unwrap().position,
        start,
        "hide room weapon turn"
    );
    let missiles = &run.admitted.scenes.actors.as_ref().unwrap().missiles;
    let available = intro_missiles::draw_twice(
        &mut room.actor.shots.as_ref().clone(),
        ScreenOrigin(Pair { x: 0, y: 0 }),
        missiles,
    )
    .unwrap();
    assert!(available.iter().all(|draw| !draw.pieces.is_empty()));
    assert!(
        battle
            .weapon_draws
            .iter()
            .all(|draw| draw.pieces.is_empty()),
        "hide suppresses both weapon draws"
    );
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
    let programs = crate::replay::cartridge::from_rom(&rom)
        .unwrap()
        .ceres
        .graphics
        .shaft_raster;
    let channels = [2, 3, 7];
    let mut video = Video::default();
    video.finish_shaft_hdma(&programs);
    let mut dma = *video.dma();
    for cut in 13_031..=13_313 {
        for (index, program) in channels.into_iter().zip(programs).filter(|_| cut == 13_312) {
            assert!(
                dma.get_mut(index)
                    .unwrap()
                    .restart_indirect_hdma(program.opening),
                "opening HDMA descriptor {index}",
            );
        }
        let current = rows.record(cut).unwrap();
        for index in channels {
            let matches =
                dma.get(index).copied() == current.ppu.dma.get(index).copied().map(channel);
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
        uninterrupted
            .step(&began, ObservedCut::new(&previous, &frame, cut), None)
            .unwrap();
        for fork in &mut resumed {
            fork.step(&began, ObservedCut::new(&previous, &frame, cut), None)
                .unwrap();
            assert_eq!(fork.owners, uninterrupted.owners, "front end at {cut}");
        }
        if cut == 2219 || cut == 2220 {
            compare_live_fight_entry(&mut uninterrupted.owners.state, &frame, cut);
        }
        if checkpoints.contains(&cut) {
            assert!(!super::super::finished(&frame));
            resumed.push(uninterrupted.fork(cut).unwrap());
        }
        if [2474, 2614, 2615].contains(&cut) {
            resumed.push(uninterrupted.fork(cut).unwrap());
        }
        if super::super::finished(&frame) {
            began = frame.clone();
        }
        previous = frame;
    }
    assert_eq!(resumed.len(), checkpoints.len() + 3);
}

fn compare_live_fight_entry(
    state: &mut super::front_end::State,
    record: &oracle_record::FrameRecord,
    cut: u64,
) {
    const FLASHBACK_BG_Y: crate::source::WramWord = crate::source::WramWord {
        name: "FLASHBACK_BG_Y",
        offset: 0x1997,
    };
    let actors = intro_actors(state);
    let encounter = &actors
        .battle
        .as_ref()
        .expect("admitted live fight")
        .encounter;
    assert_eq!(
        encounter.background_y.0,
        super::word(&record.wram, FLASHBACK_BG_Y)
            .unwrap()
            .cast_signed(),
        "live fight starting background at native cut {cut}",
    );
    assert_eq!(
        actors.rooms.as_ref().unwrap().pending(),
        cut == 2219,
        "fight installation and first actor turn at native cut {cut}",
    );
}

fn discovery_seed(
    sources: &crate::replay::Sources,
    lock: &crate::lock::Lock,
    seed: &oracle_record::FrameRecord,
    fight: &crate::replay::index::Case,
) -> (super::Run, super::Scenes) {
    use crate::replay::{intro_rooms, played::frame};
    use game::production::played::intro_rooms as rooms;

    let mut power_row = super::super::open_rows(sources, lock, "any-power-on").unwrap();
    let mut previous = power_row.record(0).unwrap();
    let mut began = previous.clone();
    let mut run = super::Run::begin(&sources.rom, &previous, &power_row, "any-power-on").unwrap();

    let mut fight_rows = super::super::open_rows(sources, lock, &fight.row).unwrap();
    let first_turn = fight_rows
        .record(fight.end.cut_inclusive)
        .unwrap()
        .video_frame;
    for cut in 1..=u64::from(first_turn.checked_sub(previous.video_frame).unwrap()) {
        let current = power_row.record(cut).unwrap();
        run.step(&began, ObservedCut::new(&previous, &current, cut), None)
            .unwrap();
        if super::super::finished(&current) {
            began = current.clone();
        }
        previous = current;
    }

    let mut scenes = super::Scenes::import(&sources.rom, super::Part::Delivery).unwrap();
    let super::front_end::State::Screens(screens) = &mut run.owners.state else {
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
    intro.actors.entry.supplies.ammunition[types::supplies::Ammo::Missiles].count =
        super::word(&seed.wram, super::source::SAMUS_MISSILES).unwrap();
    intro.actors.battle = None;
    run.frame = Some(super::FrameClock::opening(
        super::word(&seed.wram, super::source::NMI_FRAME_COUNTER_WORD).unwrap(),
        frame::random(&seed.wram).unwrap(),
    ));

    (run, scenes)
}

fn checked_discovery_room<'a>(
    observed: ObservedCut<'_>,
    first: u64,
    state: &'a super::front_end::State,
    scenes: &mut super::Scenes,
) -> &'a super::front_end::DiscoveryRoom {
    use crate::replay::intro_rooms;
    use game::production::played::intro_rooms as rooms;
    use scenes::discovery::state::DiscoveryOrder;

    let ObservedCut {
        previous,
        record: current,
        cut,
        ..
    } = observed;
    let super::front_end::State::Screens(screens) = state else {
        panic!("discovery front end at {cut}");
    };
    let super::front_end::Screen::Intro(intro) = &screens.screen else {
        panic!("discovery intro at {cut}");
    };
    let (expected, actual) = scenes.compared(current, &intro.scene).unwrap();
    super::differs(&expected, &actual, cut).unwrap();
    let was_shown = intro_rooms::fight_shown(&previous.wram).unwrap();
    let finished = observed.finished();
    let discovery = intro.actors.discovery.as_ref().unwrap();
    let room = intro.actors.rooms.as_ref().unwrap();
    check_discovery_proposal(&room.actor.samus.movement, current, cut);
    match cut {
        cut if cut == first => {
            assert!(!finished);
            assert!(room.pending());
            assert_eq!(room.active(), Some(rooms::Start::Discovery));
            assert_eq!(
                intro.scene.intro.stage,
                scenes::intro::state::IntroStage::IntoDiscovery
            );
        }
        cut if cut == first.saturating_add(1) => {
            assert!(finished);
            assert!(!room.pending());
        }
        _ => {}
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

fn intro_actors(state: &mut super::front_end::State) -> &mut super::front_end::Actors {
    &mut playing_intro(state).actors
}

fn playing_intro(state: &mut super::front_end::State) -> &mut super::front_end::PlayingIntro {
    let super::front_end::State::Screens(screens) = state else {
        panic!("intro front end");
    };
    let super::front_end::Screen::Intro(intro) = &mut screens.screen else {
        panic!("playing intro");
    };
    intro
}

fn check_constructed_release(
    run: &super::Run,
    cut: u64,
    advance: impl FnOnce(
        &mut super::front_end::State,
        &mut super::Cartridge,
        &mut Option<super::FrameClock>,
    ) -> super::front_end::FrameReport,
) {
    use game::production::played::intro_rooms::DemoPad;
    use hud::Selection;
    use player::appearance::CannonDelay;
    use projectiles::FrameWord;
    use types::supplies::{Ammo, Selectable};

    let mut clock = run.frame;
    let (mut state, mut cartridge) = (run.owners.state.clone(), *run.cartridge.clone());
    let actors = intro_actors(&mut state);
    let actor = &mut actors.rooms.as_mut().unwrap().actor;
    let selected = Selection::OneShot(Selectable::Ammo(Ammo::Missiles));
    actor.carry.selection = selected;
    actor.samus.appearance.cannon = CannonDelay::new(2).unwrap();
    actor.shots.cooldown = FrameWord(2);
    let mut expected = actor.samus.clone();
    expected.appearance.cannon = CannonDelay::new(1).unwrap();
    let poses = actor.turns.poses;
    let stock = actors.entry.supplies.ammunition;

    let _ = advance(&mut state, &mut cartridge, &mut clock);

    let actors = intro_actors(&mut state);
    let actor = &actors.rooms.as_ref().unwrap().actor;
    assert_eq!(
        actor.samus.appearance.cannon.remaining(),
        1,
        "appearance cannon delay advances once at {cut}"
    );
    let mut carried = actor.samus.clone();
    let pending = carried.movement.pending_proposal.take();
    assert_eq!(
        pending
            .and_then(|held| held.proposal().unwrap())
            .map(|choice| choice.pose),
        Some(expected.movement.pose),
        "the running pose proposal stays pending at {cut}"
    );
    assert!(
        carried == expected,
        "remaining player state carries at {cut}"
    );
    assert_eq!(
        actor.shots.cooldown,
        FrameWord(1),
        "weapon spacing advances once at {cut}"
    );
    assert_eq!(actor.turns.poses, poses);
    assert_eq!(actor.carry.selection, selected);
    assert_eq!(actor.carry.demo, DemoPad::default());
    assert_eq!(actors.entry.supplies.ammunition, stock);
}

fn check_discovery_proposal(
    movement: &player::movement::Samus,
    record: &oracle_record::FrameRecord,
    cut: u64,
) {
    let proposal = movement
        .pending_proposal
        .and_then(|held| held.proposal().unwrap());
    assert_eq!(
        proposal.map(|choice| choice.pose),
        crate::replay::playback::released_pose_proposal(&record.wram).unwrap(),
        "ordinary pose proposal at {cut}"
    );
    if let Some(choice) = proposal {
        assert_eq!(choice.effects, &[player::movement::Effect::AsRunning]);
        assert_eq!(choice.aim_step, player::movement::AimStep::StepsForward);
    }
}

fn discovery_frame<'a>(
    ending: CutEnd,
    controller: super::Controller,
    content: &'a super::Content,
    answers: &'a super::Borrowed,
) -> super::front_end::CartridgeFrame<'a, super::Borrowed> {
    let pressed = super::screens::pressed(controller);
    super::front_end::CartridgeFrame {
        end: super::FrameInput {
            work: match ending {
                CutEnd::Finished => scenes::menu::FrameEnd::OneFinished(pressed),
                CutEnd::Unfinished => scenes::menu::FrameEnd::NoneFinished,
            },
            upload: super::DriverUpload::Continuing,
        },
        in_flight: pressed,
        rules: &super::RULES,
        content,
        platform: answers,
    }
}

fn discovery_caret(sources: &crate::replay::Sources) -> render::sprite::SpriteFigure {
    crate::replay::cartridge::load(&sources.rom)
        .unwrap()
        .scenes
        .intro
        .caret_figure
}

fn discovery_cases() -> crate::replay::index::Index {
    crate::replay::index::Index::parse(include_str!(
        "../../../../../../scenarios/replay/index.toml"
    ))
    .unwrap()
}

fn discovery_entry_cuts(first: u64, cut: u64) -> Option<Vec<scenes::intro::CutPermissions>> {
    use super::super::witnesses::IntroPermission;
    let offer = match cut.checked_sub(first) {
        Some(0) => IntroPermission::Begin,
        Some(1) => IntroPermission::RoomAndPublish,
        _ => return None,
    };
    Some(vec![offer.permissions()])
}

fn check_held_discovery_return(
    run: &super::Run,
    (began, previous): (&oracle_record::FrameRecord, &oracle_record::FrameRecord),
    (controller, cut): (super::Controller, u64),
) {
    use scenes::intro::state::IntroStage;
    use scenes::intro::{CutPermissions, Offer};

    let advance = |run: &mut super::Run, permissions| {
        let answers = super::Borrowed::read(began, previous, Some(vec![permissions])).unwrap();
        let frame = super::front_end::Cut {
            end: super::FrameInput {
                work: scenes::menu::FrameEnd::NoneFinished,
                upload: super::DriverUpload::Continuing,
            },
            in_flight: super::screens::pressed(controller),
            platform: &answers,
        };
        run.admitted
            .advance(
                (
                    &mut run.owners,
                    &mut run.video,
                    &mut run.cartridge,
                    &mut run.frame,
                ),
                frame,
            )
            .unwrap()
    };
    let stage = |state: &super::front_end::State| {
        let super::front_end::State::Screens(screens) = state else {
            panic!("held Discovery screens");
        };
        let super::front_end::Screen::Intro(intro) = &screens.screen else {
            panic!("held Discovery Intro");
        };
        (intro.scene.intro.stage, intro.has_pending())
    };
    let mut held = run.fork(cut.saturating_sub(1)).unwrap();
    let first = advance(
        &mut held,
        CutPermissions {
            new_work: Offer::Offered,
            ..CutPermissions::NONE
        },
    );
    assert!(first.intro_picture.is_none());
    assert!(first.discovery.is_none());
    assert_eq!(
        stage(&held.owners.state),
        (IntroStage::OutOfDiscovery, true)
    );
    let mut restored = held.fork(cut).unwrap();
    let publish = CutPermissions {
        publication: Offer::Offered,
        ..CutPermissions::NONE
    };
    let direct = advance(&mut held, publish);
    assert_eq!(advance(&mut restored, publish), direct);
    assert_eq!(restored.owners, held.owners);
    assert_eq!(stage(&restored.owners.state), (IntroStage::Text, false));
    assert!(direct.intro_picture.is_some());
    assert!(direct.discovery.is_some());
    let repeated = advance(&mut restored, publish);
    assert!(repeated.intro_picture.is_none());
    assert!(repeated.discovery.is_none());
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn discovery_plays_from_page_two_and_resumes_across_interruptions() {
    use crate::replay::discovery;

    let sources = crate::replay::played::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let index = discovery_cases();
    let named = |id: &str| index.cases.iter().find(|case| case.id.0 == id).unwrap();
    let window = named("discovery/egg-to-page-three").cache_window().unwrap();
    let caret_figure = discovery_caret(&sources);
    let cuts = window.cuts;
    let mut rows = super::super::open_rows(&sources, &lock, window.row).unwrap();
    let mut previous = rows.record(window.origin).unwrap();
    let (mut run, mut scenes) = discovery_seed(
        &sources,
        &lock,
        &previous,
        named("intro-rooms/fight-first-turn"),
    );
    let actors = run.admitted.scenes.actors.as_ref().unwrap();
    let art = actors.discovery.as_ref().unwrap();
    let mut began = previous.clone();
    let mut controller = super::Controller::seeded(&previous.wram).unwrap();
    let mut witness = discovery::PlayedWitness::default();
    let mut restored: Vec<game::production::FrontEndSnapshot> = Vec::new();
    let mut restored_release = None;
    let mut recorded_interruptions = 0;
    let mut releases = 0;
    for cut in cuts.clone() {
        let current = rows.record(cut).unwrap();
        let observed = ObservedCut::new(&previous, &current, cut);
        let finished = observed.finished();
        let answers =
            super::Borrowed::read(&began, &previous, discovery_entry_cuts(*cuts.start(), cut))
                .unwrap();
        let frame = discovery_frame(observed.ending, controller, &run.admitted.scenes, &answers);
        let advance = |state: &mut super::front_end::State,
                       cartridge: &mut super::Cartridge,
                       clock: &mut Option<super::FrameClock>| match state
            .step_with_cartridge_report((cartridge, clock), &run.admitted.format, &frame)
        {
            Ok(report) => report,
            Err(fault) => panic!("discovery production cut {cut}: {fault:?}"),
        };
        let releases_control =
            crate::replay::playback::discovery_released(&previous.wram, &current.wram).unwrap();
        if releases_control {
            check_constructed_release(&run, cut, advance);
            releases += 1;
        }
        if cut == *cuts.end() {
            check_held_discovery_return(&run, (&began, &previous), (controller, cut));
        }
        let report = advance(&mut run.owners.state, &mut run.cartridge, &mut run.frame);
        check_restored_discovery(
            &run,
            cut,
            restored.iter_mut().chain(&mut restored_release),
            (&report, advance),
        );
        let discovery =
            checked_discovery_room(observed, *cuts.start(), &run.owners.state, &mut scenes);
        witness
            .check(
                discovery::NativeCut {
                    previous: &previous,
                    current: &current,
                },
                discovery::WitnessFrame {
                    state: discovery.encounter(),
                    scene: art,
                    publication: report.discovery.as_ref(),
                    caret_figure: &caret_figure,
                    cut,
                },
                &report.sounds,
            )
            .unwrap();
        recorded_interruptions += usize::from(!discovery::completed(&previous, &current));
        if !finished {
            restored.push(run.decoded(cut).unwrap());
        }
        if releases_control {
            assert!(cut < *cuts.end(), "release checkpoint has a continuation");
            restored_release = Some(run.decoded(cut).unwrap());
        }
        controller = controller.read(&current);
        if finished {
            began = current.clone();
        }
        previous = current;
    }
    assert_eq!(restored.len(), recorded_interruptions);
    assert_eq!(releases, 1);
    crate::replay::played::tests::diagnostic(format_args!(
        "DISCOVERY_LOCAL cuts={} interrupted_checkpoints={} release_checkpoints={} end={}",
        cuts.end().saturating_sub(window.origin),
        restored.len(),
        usize::from(restored_release.is_some()),
        cuts.end(),
    ));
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
    let counted = |cut| {
        let timing = UploadTiming::at(CutEnd::Unfinished, Some(253), cut);
        Compared::at(settling, settling, timing)
            .counters
            .contains(&Some(Counter::FinishedFrames))
    };
    assert_eq!(
        [253, 254, 255, 256].map(counted),
        [false, false, false, true]
    );
    let loading = state(PowerOnStage::SoundLoading);
    let unfinished = UploadTiming::at(CutEnd::Unfinished, None, 200);
    assert!(
        Compared::at(loading, loading, unfinished)
            .counters
            .contains(&Some(Counter::FinishedFrames))
    );
    let quiet = state(PowerOnStage::BeforeLogo);
    let compared = Compared::at(quiet, quiet, unfinished);
    assert_eq!(
        (compared.screen, compared.counters),
        (Screen::Blank, [None, None])
    );
    let held = state(PowerOnStage::Held(LogoHoldFrames(5)));
    let finished = UploadTiming::at(CutEnd::Finished, None, 40);
    assert!(
        Compared::at(held, held, finished)
            .counters
            .contains(&Some(Counter::Hold))
    );
    let full = state(PowerOnStage::Brightening);
    assert!(
        !Compared::at(full, held, finished)
            .counters
            .contains(&Some(Counter::Hold))
    );
}

fn check_restored_discovery<'a>(
    run: &super::Run,
    cut: u64,
    restored: impl Iterator<Item = &'a mut game::production::FrontEndSnapshot>,
    (report, advance): (
        &super::front_end::FrameReport,
        impl Fn(
            &mut super::front_end::State,
            &mut super::Cartridge,
            &mut Option<super::FrameClock>,
        ) -> super::front_end::FrameReport,
    ),
) {
    for (owners, _, cartridge, clock) in restored {
        assert_eq!(
            &advance(&mut owners.state, cartridge, clock),
            report,
            "report at {cut}"
        );
        assert_eq!(*owners, run.owners, "front end at {cut}");
        assert_eq!(*cartridge, run.cartridge, "cartridge at {cut}");
        assert_eq!(*clock, run.frame, "frame clock at {cut}");
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn intro_required_cut_rejects_missing_and_conflicting_offers() {
    use flow::modes::UnsupportedCutCoverage;
    use scenes::intro::CutPermissions;

    let row = "any-power-on";
    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, row).unwrap();
    let mut previous = rows.record(0).unwrap();
    let mut began = previous.clone();
    let mut run = super::Run::begin(&sources.rom, &previous, &rows, row).unwrap();
    for cut in 1..569 {
        let current = rows.record(cut).unwrap();
        let observed = ObservedCut::new(&previous, &current, cut);
        run.step(&began, observed, None).unwrap();
        if observed.finished() {
            began = current.clone();
        }
        previous = current;
    }
    let current = rows.record(569).unwrap();
    for (declarations, expected) in [
        (vec![], UnsupportedCutCoverage::DeclarationMissing),
        (
            vec![CutPermissions::ALL, CutPermissions::NONE],
            UnsupportedCutCoverage::DeclarationsConflict,
        ),
    ] {
        let mut forked = run.fork(568).unwrap();
        let answers = super::Borrowed::read(&began, &previous, Some(declarations)).unwrap();
        let cut = super::front_end::Cut {
            end: super::FrameInput {
                work: scenes::menu::FrameEnd::NoneFinished,
                upload: scenes::boot::DriverUpload::Continuing,
            },
            in_flight: super::screens::pressed(forked.controller),
            platform: &answers,
        };
        let result = forked.admitted.advance(
            (
                &mut forked.owners,
                &mut forked.video,
                &mut forked.cartridge,
                &mut forked.frame,
            ),
            cut,
        );
        assert_eq!(
            result,
            Err(super::front_end::Fault::IntroCoverage(expected))
        );
        assert_eq!(forked.owners, run.owners);
        assert_eq!(forked.video, run.video);
        assert_eq!(forked.cartridge, run.cartridge);
        assert_eq!(forked.frame, run.frame);
    }
    run.step(&began, ObservedCut::new(&previous, &current, 569), None)
        .unwrap();
}
