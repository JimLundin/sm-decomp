#![cfg(test)]
use crate::replay::played::tests::seed_world;
use flow::modes::OpeningMusicState;

use super::{Compared, Counter, CutEnd, ObservedCut, Screen, upload_end};
use game::production::{Production, Rules, SceneContent};
use oracle_record::{ApuAccess, ApuAccessKind};
use std::ops::BitXorAssign;

struct OpeningReplay<'a> {
    previous: oracle_record::FrameRecord,
    run: super::Run<'a>,
}

fn start_opening<'a>(
    content: &'a super::super::ordinary::Content,
    intro: import::intro::Places,
    rows: &mut super::Rows,
) -> OpeningReplay<'a> {
    let previous = rows.record(0).unwrap();
    let run = super::Run::begin(content, intro, rows, "any-power-on").unwrap();
    OpeningReplay { previous, run }
}

impl OpeningReplay<'_> {
    fn played_through(
        mut self,
        rows: &mut super::Rows,
        cuts: core::ops::RangeInclusive<u64>,
    ) -> Self {
        self.play_cuts(rows, cuts);
        self
    }

    fn play_cuts(&mut self, rows: &mut super::Rows, cuts: core::ops::RangeInclusive<u64>) {
        for cut in cuts {
            let current = rows.record(cut).unwrap();
            let _ = self.advance(current, cut);
        }
    }

    fn advance(&mut self, current: oracle_record::FrameRecord, cut: u64) -> super::front_end::Cut {
        let observed = ObservedCut::new(&self.previous, &current, cut);
        let input = self.run.step(observed, None).unwrap().input;
        self.settle(current);
        input
    }

    fn settle(&mut self, current: oracle_record::FrameRecord) {
        self.previous = current;
    }
}

fn check_native_files(native: &Production, run: &super::Run, cut: u64) {
    let files = native.world().cartridge.as_deref().unwrap();
    assert_eq!(
        files.state,
        run.cartridge().unwrap().state,
        "files at {cut}"
    );
    assert_eq!(files.image(&run.admitted.format), None);
    assert_eq!(
        native.front_end(),
        run.current().front_end(),
        "screen at {cut}"
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn native_files_follow_the_same_opening_and_selection_after_restore() {
    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on").unwrap();
    let opened = super::super::ordinary::Content::with_intro(&sources.rom).unwrap();
    let mut opening = start_opening(&opened.content, opened.intro, &mut rows);
    let supplied = opening.run.cartridge().unwrap().state.cartridge.clone();
    let receiver =
        Production::start_native(&opened.content.assets, super::RULES, supplied).unwrap();
    let mut native = receiver.clone();
    let mut exact = opening.run.production.clone();
    for cut in 1..=434 {
        let input = opening.advance(rows.record(cut).unwrap(), cut);
        let expected = exact.advance_front_end(input).unwrap();
        assert_eq!(
            native.advance_front_end(input).unwrap(),
            expected,
            "report at {cut}"
        );
        check_native_files(&native, &opening.run, cut);
        if matches!(cut, 271 | 431 | 432 | 433) {
            native = receiver.restore_from(&native.save().unwrap()).unwrap();
        }
    }
    let chosen = native
        .world()
        .cartridge
        .as_deref()
        .unwrap()
        .started()
        .unwrap();
    assert_eq!(chosen.profile.energy.count, 99);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_title_begins_with_a_black_picture() {
    use game::state::render::{Frame, Picture};
    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on").unwrap();
    let opened = super::super::ordinary::Content::with_intro(&sources.rom).unwrap();
    let cut = 271;
    let opening =
        start_opening(&opened.content, opened.intro, &mut rows).played_through(&mut rows, 1..=cut);
    let registers = crate::ppu::registers(&opening.previous.ppu);
    assert_eq!(crate::replay::light::visible_brightness(&registers), 0);
    let clock = super::super::frame::seed(&opening.previous.wram).unwrap();
    let expected = Frame {
        frame_count: clock.count.count(),
        finished_frames: clock.finished_frames,
        picture: Picture::Black,
    };
    assert!(
        opening.run.current().picture() == Ok(expected),
        "title at {cut}"
    );
}

fn with_opening(
    run: &super::Run,
    state: super::front_end::State<OpeningMusicState>,
    frame_clock: Option<super::frame::State>,
) -> Production {
    let world = game::State {
        mode: Some(game::ModeState::FrontEnd(Box::new(
            super::front_end::Continuation { state },
        ))),
        frame_clock,
        ..seed_world(run.current())
    };
    Production::admit_scene_state(
        world,
        SceneContent::FrontEnd(run.admitted.clone()),
        Rules {
            front_end: Some(super::RULES.screens),
            ..Rules::default()
        },
    )
    .unwrap()
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn fresh_cartridge_is_independent_of_the_recording() {
    let sources = crate::replay::played::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on").unwrap();
    let opened = super::super::ordinary::Content::with_intro(&sources.rom).unwrap();
    let mut opening = start_opening(&opened.content, opened.intro, &mut rows);
    let OpeningReplay { run, previous } = &opening;
    check_scoped_restoration(run);
    let mut edited = previous.clone();
    edited
        .sram
        .first_mut()
        .expect("a battery byte")
        .bitxor_assign(1);
    assert_eq!(
        super::compare_battery(run.cartridge().unwrap(), &run.admitted.format, &edited, 0),
        Err(super::Outcome::Difference {
            cut: 0,
            field: "save-files.battery".into()
        })
    );
    super::compare_battery(run.cartridge().unwrap(), &run.admitted.format, previous, 0).unwrap();
    opening.play_cuts(&mut rows, 1..=271);
    super::compare_battery(
        opening.run.cartridge().unwrap(),
        &opening.run.admitted.format,
        &opening.previous,
        271,
    )
    .unwrap();
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn first_requested_nmi_begins_the_logo_fade() {
    const FIRST_REQUESTED: u64 = 18;
    let sources = crate::replay::played::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on").unwrap();
    let opened = super::super::ordinary::Content::with_intro(&sources.rom).unwrap();
    let mut opening = start_opening(&opened.content, opened.intro, &mut rows);
    for cut in 1..=FIRST_REQUESTED {
        let current = rows.record(cut).unwrap();
        let observed = ObservedCut::new(&opening.previous, &current, cut);
        assert_eq!(observed.is_finished(), cut == FIRST_REQUESTED);
        let _ = opening.advance(current, cut);
        let found = power_on(opening.run.state().unwrap());
        assert_ne!(found, None, "boot at cut {cut}");
        let boot = found.unwrap();
        if cut == FIRST_REQUESTED {
            assert_eq!(
                boot.screen,
                super::ScreenLight::Lit(render::light::Level::new(1).unwrap())
            );
            assert_eq!(boot.frames.0, 1);
        } else {
            assert_eq!(boot.screen, super::ScreenLight::Blank(boot.screen.level()));
        }
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn power_on_holds_flashback_protection() {
    const AFTER_FLASHBACK_RING: u64 = 2_388;
    let sources = super::super::tests::sources();
    let ending = super::super::play(&sources, "any-power-on", 0, AFTER_FLASHBACK_RING).unwrap();
    assert_eq!(
        (ending.held, ending.stop),
        (AFTER_FLASHBACK_RING, super::super::Stop::End)
    );
    assert_eq!(ending.seed_held.first(), None);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn flashback_hide_finishes_room_turn_and_suppresses_live_shot() {
    use projectiles::ShotSlot;

    const FIRST_MISSILE: u64 = 2_310;
    const HIDE: u64 = 2_867;

    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on").unwrap();
    let opened = super::super::ordinary::Content::with_intro(&sources.rom).unwrap();
    let mut opening = start_opening(&opened.content, opened.intro, &mut rows);
    opening.play_cuts(&mut rows, 1..=FIRST_MISSILE);
    let mut armed = opening.run.state().unwrap().clone();
    let actor = &intro_actors(&mut armed).rooms.as_ref().unwrap().actor;
    let shot = actor.shots.slots[ShotSlot::Slot0].clone();
    opening.play_cuts(&mut rows, FIRST_MISSILE + 1..=HIDE.saturating_sub(1));
    let OpeningReplay { run, previous } = opening;

    let current = rows.record(HIDE).unwrap();
    let observed = ObservedCut::new(&previous, &current, HIDE);
    assert_eq!(observed.ending, CutEnd::Finished);
    assert_ne!(flying_body(&shot), None);
    let start = shot.body().unwrap().position;
    let mut front_end = hidden_front_end(&run, with_live_shot(&run, shot));
    check_hidden_turn(&run, playing_intro(&mut front_end), start);
}

fn hidden_front_end(
    run: &super::Run,
    mut constructed: super::front_end::State<OpeningMusicState>,
) -> super::front_end::State<OpeningMusicState> {
    use scenes::intro::state::FightVisibility;
    let pressed = super::screens::pressed(run.controller);
    let input = super::front_end::Cut {
        end: super::FrameInput {
            load: flow::modes::MusicLoadTiming::MayReturn,
            work_end: flow::modes::OpeningWorkTiming::AtFrameEnd,
            work: scenes::menu::FrameEnd::OneFinished(pressed),
            upload: super::DriverUpload::Continuing,
        },
        in_flight: pressed,
        intro: super::intro_timing(None),
    };
    assert_eq!(
        playing_intro(&mut constructed).scene.intro.fight,
        FightVisibility::InFront
    );
    let mut world = with_opening(run, constructed, run.production.frame_clock());
    let _ = world.advance_front_end(input).unwrap();
    world.front_end().unwrap().clone()
}

fn with_live_shot(
    run: &super::Run,
    shot: projectiles::ShotState,
) -> super::front_end::State<OpeningMusicState> {
    let mut constructed = run.state().unwrap().clone();
    let room = intro_actors(&mut constructed).rooms.as_mut().unwrap();
    room.actor.shots.hold_shot(
        projectiles::ShotSlot::Slot0,
        shot,
        projectiles::ShotCount(1),
    );
    room.actor
        .health
        .ring_protect(player::health::ProtectionFrames::new(2).unwrap());
    constructed
}

fn check_hidden_turn(
    run: &super::Run,
    intro: &super::front_end::PlayingIntro,
    start: types::Pair<projectiles::FixedPosition>,
) {
    use projectiles::ShotSlot;
    use scenes::intro::state::FightVisibility;

    let active_room = intro.actors.rooms.as_ref().unwrap();
    assert_eq!(intro.scene.intro.fight, FightVisibility::Hidden);
    assert_eq!(
        active_room.actor.health.protection.get(),
        1,
        "hide room protection turn"
    );
    let projectile = &active_room.actor.shots.slots[ShotSlot::Slot0];
    assert_ne!(
        projectile.body().unwrap().position,
        start,
        "hide room weapon turn"
    );
    check_hidden_draws(run, intro);
}

fn check_hidden_draws(run: &super::Run, intro: &super::front_end::PlayingIntro) {
    use game::production::played::intro_missiles;
    use projectiles::ScreenOrigin;
    use types::Pair;

    let active_room = intro.actors.rooms.as_ref().unwrap();
    let battle = intro.actors.battle.as_ref().unwrap();
    let missiles = &run.admitted.scenes.actors.as_ref().unwrap().missiles;
    let available = intro_missiles::draw_twice(
        &mut active_room.actor.shots.as_ref().clone(),
        ScreenOrigin(Pair { x: 0, y: 0 }),
        missiles,
    )
    .unwrap();
    assert_eq!(available.iter().position(Vec::is_empty), None);
    assert_eq!(
        battle.weapon_draws.iter().position(|draw| !draw.is_empty()),
        None,
        "hide suppresses both weapon draws"
    );
}

const UNFINISHED_RESUMES: [u64; 7] = [569, 2219, 2320, 2325, 2350, 3517, 4323];
const RESUME_CHECKPOINTS: [u64; 17] = [
    0, 17, 32, 33, 152, 167, 168, 252, 253, 270, 271, 307, 308, 309, 2474, 2614, 2615,
];

fn is_resume_point(cut: u64) -> bool {
    RESUME_CHECKPOINTS.contains(&cut) || UNFINISHED_RESUMES.contains(&cut)
}

fn resume_checkpoint_before(cut: u64) -> Option<u64> {
    Some(cut.saturating_sub(1)).filter(|&earlier| is_resume_point(earlier))
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn power_on_resumes_after_opening_and_battle_setup() {
    const LAST_HELD_CUT: u64 = 7512;
    let sources = crate::replay::played::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on").unwrap();
    let opened = super::super::ordinary::Content::with_intro(&sources.rom).unwrap();
    let mut opening = start_opening(&opened.content, opened.intro, &mut rows);
    for cut in 1..=LAST_HELD_CUT {
        let frame = rows.record(cut).unwrap();
        let observed = ObservedCut::new(&opening.previous, &frame, cut);
        check_first_missile(observed.record, cut);
        let checkpoint = resume_checkpoint_before(cut);
        let super::TurnResult { journey, .. } = opening.run.step(observed, checkpoint).unwrap();
        if cut == LAST_HELD_CUT {
            check_flight_entry(&opening.run.fork(cut).unwrap(), &journey.unwrap(), observed);
        }
        check_opening_cut(&opening.run, observed.record, cut);
        if UNFINISHED_RESUMES.contains(&cut) {
            assert_eq!(super::cut_end(observed.record), CutEnd::Unfinished);
        }
        opening.settle(frame);
    }
    assert_eq!(
        (1..=LAST_HELD_CUT)
            .filter_map(resume_checkpoint_before)
            .count(),
        RESUME_CHECKPOINTS.len() + UNFINISHED_RESUMES.len()
    );
}

fn check_first_missile(frame: &oracle_record::FrameRecord, cut: u64) {
    const DEMO_NEW_KEYS: crate::source::WramWord = crate::source::WramWord {
        name: "DEMO_NEW_KEYS",
        offset: 0x0a86,
    };
    const SHOOT: u16 = 0x0040;
    const FIRST_MISSILE: u64 = 2310;
    if cut == FIRST_MISSILE {
        assert_eq!(super::cut_end(frame), CutEnd::Finished);
        assert_ne!(super::word(&frame.wram, DEMO_NEW_KEYS).unwrap() & SHOOT, 0);
    }
}

fn check_opening_cut(run: &super::Run, frame: &oracle_record::FrameRecord, cut: u64) {
    if cut == 2219 || cut == 2220 {
        check_fight_entry(&mut run.state().unwrap().clone(), frame, cut);
    }
    if cut == 2320 {
        check_battle_restore(run);
    }
    check_title_sequence(&run.production, cut);
}

fn check_scoped_restoration(run: &super::Run) {
    use game::production::AdmissionFault::{ContentChanged, RulesChanged, WrongScope};
    let live = &run.production;
    let saved = live.save().unwrap();
    let scoped = with_opening(run, run.state().unwrap().clone(), live.frame_clock());
    let rules = Rules {
        front_end: Some(super::RULES.screens),
        ..Rules::default()
    };
    assert_eq!(scoped.restore_from(&saved), Err(WrongScope));
    assert_eq!(live.restore_from(&scoped.save().unwrap()), Err(WrongScope));
    assert_eq!(
        Production::restore(&saved, live.content().clone(), rules.clone()),
        Err(WrongScope)
    );
    assert_eq!(
        Production::restore(&saved, game::production::Content::default(), rules),
        Err(ContentChanged)
    );
    assert_eq!(
        Production::restore(&saved, live.content().clone(), Rules::default()),
        Err(RulesChanged)
    );
    let mut assets = run.content.assets.clone();
    let removed = assets.samus_poses.pop().expect("a Samus pose");
    let missing = data::cache::Fault::Content(data::assets::InvalidContent::SamusPose(
        data::assets::samus::PoseContentFault::Missing(removed.pose),
    ));
    assert!(
        Production::start(&assets, super::RULES).err()
            == Some(game::content::LoadFault::Base(missing)),
        "a missing Samus pose refuses the base content"
    );
}

fn check_battle_restore(run: &super::Run) {
    use game::production::AdmissionFault;
    let saved = run.production.save().unwrap();
    let mut world = seed_world(&run.production);
    let entry = front_end_mode(&mut world).expect("expected the opening");
    let battle = intro_actors(&mut entry.state).battle.as_mut().unwrap();
    let brain = battle.encounter.brain.as_mut().unwrap();
    brain.hold_breath(types::program::clip::START);
    let invalid = Production::admit_scene_state(
        world,
        SceneContent::FrontEnd(run.admitted.clone()),
        Rules {
            front_end: Some(super::RULES.screens),
            ..Rules::default()
        },
    );
    assert_eq!(
        invalid,
        Err(AdmissionFault::FrontEnd(
            super::front_end::Fault::CheckpointContent
        ))
    );
    assert_eq!(
        run.production.restore_from(&saved).unwrap().save().unwrap(),
        saved
    );
}

fn check_title_sequence(production: &Production, cut: u64) {
    if let Some(expected) = title_random(cut) {
        let clock = production.frame_clock().unwrap();
        assert_eq!(clock.random.number.0, expected, "title cut {cut}");
        if cut == 271 {
            assert_eq!(clock.finished_frames, 1);
        }
    }
}

const fn title_random(cut: u64) -> Option<u16> {
    match cut {
        271 => Some(758),
        308 => Some(20588),
        309 => Some(37677),
        _ => None,
    }
}

fn check_flight_entry(
    run: &super::Run,
    handoff: &flow::modes::HandOn<()>,
    observed: ObservedCut<'_>,
) {
    use types::ControllerButton::{L, R};
    use types::save_files::{Binding, Control};
    let mut state = run.state().unwrap().clone();
    let actors = intro_actors(&mut state);
    actors.entry.rebind(Control::ItemSelect, Binding::Button(L));
    actors.entry.rebind(Control::ItemCancel, Binding::Button(R));
    let health = &mut actors.rooms.as_mut().unwrap().actor.health;
    health.hold_energy(player::health::EnergyAmount {
        whole: types::WholeEnergy::new(37).unwrap(),
        fraction: 17,
    });
    let expected = *health;
    let exited = run.outgoing.as_ref().unwrap();
    check_flying_run(&run.production);
    let opening = with_opening(run, state, exited.frame_clock());
    refuse_retired_intro(&opening);
    let assets = flight_content(&run.production).expect("missing admitted flight");
    let mut flight = opening.clone();
    flight.enter_flight(handoff, assets).unwrap();
    let controls = flight
        .cartridge()
        .unwrap()
        .started()
        .unwrap()
        .profile
        .controls;
    check_transfers(&opening, handoff, &flight);
    check_flight_owners(&flight, expected, observed);
    assert_eq!(controls[Control::ItemSelect], Binding::Button(L));
    assert_eq!(controls[Control::ItemCancel], Binding::Button(R));
    assert_eq!(flight.station(), None, "flight.station() must be None");
}

fn check_flying_run(production: &Production) {
    assert_ne!(
        production.flight(),
        None,
        "run.production.flight() must not be None"
    );
    assert_ne!(
        production.station(),
        None,
        "run.production.station() must not be None"
    );
}

fn check_flight_owners(
    flight: &Production,
    expected: player::health::State,
    observed: ObservedCut<'_>,
) {
    let owners = flight.flight().unwrap();
    assert_eq!(owners.arrival.health, expected);
    let carried = owners.opening.music();
    crate::replay::music_request::compare(observed.record, observed.cut, carried, &carried.reply())
        .unwrap();
}

fn refuse_retired_intro(opening: &Production) {
    let saved = opening.save().unwrap();
    let mut restored = opening.restore_from(&saved).unwrap();
    let frame = super::front_end::Cut {
        end: super::front_end::FrameInput {
            work: scenes::menu::FrameEnd::OneFinished(types::Set::default()),
            upload: scenes::boot::DriverUpload::Continuing,
            load: flow::modes::MusicLoadTiming::NoReturn,
            work_end: flow::modes::OpeningWorkTiming::AtFrameEnd,
        },
        in_flight: types::Set::default(),
        intro: super::intro_timing(None),
    };
    assert_eq!(
        restored
            .advance(game::production::SceneFrame::FrontEnd(frame).into())
            .ok(),
        None,
        "restored .advance(game::production::SceneFrame::FrontEnd(frame).into()) must be refused"
    );
    assert_eq!(restored.save().unwrap(), saved);
}

fn check_transfers(opening: &Production, handoff: &flow::modes::HandOn<()>, flight: &Production) {
    use game::production::System;
    let assets = flight_content(flight).expect("missing flight assets");
    let super::super::tests::QueuedAudio { world, content } =
        super::super::tests::queued_audio(opening);
    let rules = super::super::tests::one_hit_opening();
    let mut trial =
        Production::admit_world(world, types::set_of([System::Scene]), content, rules).unwrap();
    check_transfer_refusals(&mut trial, handoff, assets);
    let queue = trial.transport().cloned().unwrap();
    trial.enter_flight(handoff, assets).unwrap();
    let active = Rules {
        ceres_flight: Some(assets.rules()),
        ..Rules::default()
    };
    super::super::tests::check_active_rules(&trial, active);
    assert_eq!(trial.transport(), Some(&queue));
    assert_ne!(
        trial.content().audio,
        None,
        "trial.content().audio must not be None"
    );
    assert_eq!(trial.flight(), flight.flight());
    check_room_entry(trial, assets.rules());
}

fn check_transfer_refusals(
    trial: &mut Production,
    handoff: &flow::modes::HandOn<()>,
    assets: &game::production::flight_admission::CheckpointContent,
) {
    use game::production::{AdmissionFault, flight_admission::CheckpointContent};
    let before = trial.save().unwrap();
    let early = flow::modes::HandOn {
        owner: flow::modes::Mode::Intro,
        ..handoff.clone()
    };
    assert_eq!(
        trial.enter_flight(&early, assets),
        Err(AdmissionFault::WrongScope)
    );
    assert_eq!(trial.save().unwrap(), before);
    let game::exact::save_files::Format(layout) = assets.format().clone();
    let format = game::exact::save_files::Format(data::save_files::Layout {
        completed: layout.incomplete,
        ..layout
    });
    assert_ne!(&format, assets.format());
    let changed = CheckpointContent::new(
        game::production::flight_admission::Assets {
            flight: data::assets::flight::CeresFlight {
                scene: assets.scene().clone(),
                art: assets.art().clone(),
            },
            gunship: assets.gunship().clone(),
        },
        format,
        assets.rules(),
        data::assets::music::bank().unwrap(),
    );
    assert_eq!(
        trial.enter_flight(handoff, &changed),
        Err(AdmissionFault::WrongScope)
    );
    assert_eq!(trial.save().unwrap(), before);
}

fn check_room_entry(mut trial: Production, rules: game::production::flight_admission::Rules) {
    use crate::replay::played;
    use game::production::{AdmissionFault, System};
    let sources = played::tests::sources();
    let lock = played::read_lock(&sources).unwrap();
    let mut rows = played::open_rows(&sources, &lock, "any-ceres-arrival").unwrap();
    let seed = rows.record(0).unwrap();
    let content = played::ordinary::Content::load(&sources.rom).unwrap();
    let witnesses = rows.witnesses().unwrap();
    let rooms = played::Run::from_record(&seed, &content, &witnesses)
        .unwrap()
        .played;
    let before = trial.save().unwrap();
    assert_eq!(
        rooms.after_flight(&mut trial),
        Err(AdmissionFault::WrongScope)
    );
    assert_eq!(trial.save().unwrap(), before);
    let mut ready = Production::admit_world(
        arrived_world(&trial, &seed),
        types::set_of([System::Scene]),
        trial.content().clone(),
        Rules {
            ceres_flight: Some(rules),
            ..Rules::default()
        },
    )
    .unwrap();
    rooms.after_flight(&mut ready).unwrap();
    let restored = ready.restore_from(&ready.save().unwrap()).unwrap();
    check_restored_room(&restored, &trial);
}

fn arrived_world(
    trial: &Production,
    seed: &oracle_record::FrameRecord,
) -> game::State<OpeningMusicState> {
    let mut world = seed_world(trial);
    let state = flight_mode(&mut world).expect("flight state");
    assert_eq!(
        state.goal,
        game::production::flight_admission::RoomGoal::Fresh
    );
    state.journey.arrive_in(
        crate::replay::played::arrival::seed(&seed.wram)
            .unwrap()
            .arrival
            .brightness,
    );
    world
}

fn check_restored_room(restored: &Production, trial: &Production) {
    use crate::replay::played;
    assert_eq!(restored.transport(), trial.transport());
    assert_eq!(restored.content().audio, trial.content().audio);
    assert_eq!(restored.cartridge(), trial.cartridge());
    assert_eq!(restored.video(), trial.video());
    let target = &played::room(restored).unwrap().state.palette.target;
    assert_eq!([target.0[145], target.0[177]], [render::Colour::BLACK; 2]);
    assert_eq!(
        played::room(restored)
            .unwrap()
            .state
            .health
            .energy
            .whole
            .get(),
        37
    );
}

fn check_fight_entry(
    state: &mut super::front_end::State<OpeningMusicState>,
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
        actors.rooms.as_ref().unwrap().is_pending(),
        cut == 2219,
        "fight installation and first actor turn at native cut {cut}",
    );
}

struct DiscoverySeed<'a> {
    run: super::Run<'a>,
    scenes: super::Scenes,
}

fn discovery_seed<'a>(
    run: super::Run<'a>,
    sources: &crate::replay::Sources,
    seed: &oracle_record::FrameRecord,
) -> DiscoverySeed<'a> {
    let mut scenes = super::Scenes::import(&sources.rom, super::Part::Delivery).unwrap();
    let mut state = run.state().unwrap().clone();
    seed_page_two(sources, &mut scenes, &mut state, seed);
    let clock = Some(super::frame::State::opening(
        super::word(&seed.wram, super::source::NMI_FRAME_COUNTER).unwrap(),
        crate::replay::played::frame::random(&seed.wram).unwrap(),
    ));

    DiscoverySeed {
        run: super::Run {
            production: with_opening(&run, state, clock),
            ..run
        },
        scenes,
    }
}

struct OpeningSource<'a> {
    content: &'a super::super::ordinary::Content,
    intro: import::intro::Places,
}

fn opening_before_fight<'a>(
    OpeningSource { content, intro }: OpeningSource<'a>,
    sources: &crate::replay::Sources,
    lock: &crate::lock::Lock,
    fight: &crate::replay::index::Case<crate::replay::index::Borrowed>,
) -> super::Run<'a> {
    let mut power_row = super::super::open_rows(sources, lock, "any-power-on").unwrap();
    let mut opening = start_opening(content, intro, &mut power_row);

    let mut fight_rows = super::super::open_rows(sources, lock, &fight.row).unwrap();
    let first_turn = fight_rows
        .record(fight.end.cut_inclusive)
        .unwrap()
        .video_frame;
    let last = u64::from(
        first_turn
            .checked_sub(opening.previous.video_frame)
            .unwrap(),
    );
    opening.play_cuts(&mut power_row, 1..=last);
    opening.run
}

fn seed_page_two(
    sources: &crate::replay::Sources,
    scenes: &mut super::Scenes,
    state: &mut super::front_end::State<OpeningMusicState>,
    seed: &oracle_record::FrameRecord,
) {
    use crate::replay::intro_rooms;

    let screens = screens_mut(state).expect("intro front end");
    let intro = intro_mut(screens).expect("intro playing");
    let appearance = crate::replay::appearance::Content::load(&sources.rom).unwrap();
    intro.resume_at(
        scenes.page_two_seed(seed).unwrap(),
        game::production::played::intro_rooms::State::new(
            intro_rooms::actor(&seed.wram, &appearance).unwrap(),
            None,
        ),
        super::word(&seed.wram, super::source::SAMUS_MISSILES).unwrap(),
    );
}

fn checked_discovery_room(
    observed: ObservedCut<'_>,
    first: u64,
    state: &super::front_end::State<OpeningMusicState>,
    scenes: &mut super::Scenes,
) -> game::production::played::discovery::DiscoveryState {
    use crate::replay::intro_rooms;
    use scenes::discovery::state::DiscoveryOrder;

    let previous = observed.previous;
    let current = observed.record;
    let cut = observed.cut;
    let shown = screens(state);
    assert_ne!(shown, None, "discovery front end at {cut}");
    let playing = intro(shown.unwrap());
    assert_ne!(playing, None, "discovery intro at {cut}");
    let intro = playing.unwrap();
    let crate::replay::compare::ObservationLanes { expected, actual } =
        scenes.compared(current, &intro.scene).unwrap();
    super::differs(&expected, &actual, cut).unwrap();
    let previous_visibility = intro_rooms::fight_visibility(&previous.wram).unwrap();
    let discovery = intro.actors.discovery.as_ref().unwrap();
    let room = intro.actors.rooms.as_ref().unwrap();
    check_discovery_proposal(&room.actor.samus.movement, current, cut);
    check_discovery_start(observed, first, intro);
    if discovery.encounter().order != DiscoveryOrder::Hidden
        || previous_visibility == scenes::intro::state::FightVisibility::InFront
    {
        check_discovery_actor(room, current, cut);
    }
    discovery.encounter().clone()
}

fn check_discovery_start(
    observed: ObservedCut<'_>,
    first: u64,
    intro: &super::front_end::PlayingIntro,
) {
    use game::production::played::intro_rooms::{Phase, RoomStart};

    let room = intro.actors.rooms.as_ref().unwrap();
    match observed.cut {
        first_cut if first_cut == first => {
            assert_eq!(observed.ending, CutEnd::Unfinished);
            assert_eq!(room.phase(), Some(Phase::Pending(RoomStart::Discovery)));
            assert_eq!(
                intro.scene.intro.stage,
                scenes::intro::state::IntroStage::IntoDiscovery
            );
        }
        following if following == first.saturating_add(1) => {
            assert_eq!(observed.ending, CutEnd::Finished);
            assert_eq!(room.phase(), Some(Phase::Played(RoomStart::Discovery)));
        }
        _ => {}
    }
}

fn check_discovery_actor(
    room: &game::production::played::intro_rooms::State,
    current: &oracle_record::FrameRecord,
    cut: u64,
) {
    let crate::replay::intro_rooms::DiscoveryActor { centre, pad } =
        crate::replay::intro_rooms::discovery_actor(&current.wram).unwrap();
    assert_eq!(
        room.actor.samus.movement.position, centre,
        "discovery room position at {cut}"
    );
    assert_eq!(
        room.actor.carry.demo, pad,
        "discovery demo controls at {cut}"
    );
}

fn intro_actors(
    state: &mut super::front_end::State<OpeningMusicState>,
) -> &mut super::front_end::Actors {
    &mut playing_intro(state).actors
}

fn playing_intro(
    state: &mut super::front_end::State<OpeningMusicState>,
) -> &mut super::front_end::PlayingIntro {
    let screens = screens_mut(state).expect("intro front end");
    intro_mut(screens).expect("playing intro")
}

fn flying_body(shot: &projectiles::ShotState) -> Option<&projectiles::ShotBody> {
    let projectiles::ShotState::Flying { body, .. } = shot else {
        return None;
    };
    Some(body)
}

fn power_on(
    state: &super::front_end::State<OpeningMusicState>,
) -> Option<&scenes::boot::PowerOnState> {
    match state {
        super::front_end::State::PowerOn(boot) => Some(boot),
        super::front_end::State::Screens(_) => None,
    }
}

fn screens(
    state: &super::front_end::State<OpeningMusicState>,
) -> Option<&super::front_end::Screens<OpeningMusicState>> {
    match state {
        super::front_end::State::Screens(screens) => Some(screens),
        super::front_end::State::PowerOn(_) => None,
    }
}

fn screens_mut(
    state: &mut super::front_end::State<OpeningMusicState>,
) -> Option<&mut super::front_end::Screens<OpeningMusicState>> {
    match state {
        super::front_end::State::Screens(screens) => Some(screens),
        super::front_end::State::PowerOn(_) => None,
    }
}

fn intro(
    screens: &super::front_end::Screens<OpeningMusicState>,
) -> Option<&super::front_end::PlayingIntro> {
    let super::front_end::Screen::Intro(intro) = &screens.screen else {
        return None;
    };
    Some(intro)
}

fn intro_mut(
    screens: &mut super::front_end::Screens<OpeningMusicState>,
) -> Option<&mut super::front_end::PlayingIntro> {
    let super::front_end::Screen::Intro(intro) = &mut screens.screen else {
        return None;
    };
    Some(intro)
}

fn front_end_mode(
    world: &mut game::State<OpeningMusicState>,
) -> Option<&mut super::front_end::Continuation<OpeningMusicState>> {
    let Some(game::ModeState::FrontEnd(entry)) = &mut world.mode else {
        return None;
    };
    Some(entry)
}

fn flight_mode(
    world: &mut game::State<OpeningMusicState>,
) -> Option<&mut game::production::flight_admission::Continuation<OpeningMusicState>> {
    let Some(game::ModeState::CeresFlight(state)) = &mut world.mode else {
        return None;
    };
    Some(state)
}

fn flight_content(
    production: &Production,
) -> Option<&game::production::flight_admission::CheckpointContent> {
    let Some(SceneContent::CeresFlight(assets)) = &production.content().scene else {
        return None;
    };
    Some(assets)
}

fn check_constructed_release(run: &super::Run, cut: u64, input: super::front_end::Cut) {
    use game::production::played::intro_rooms::DemoPad;
    use hud::Selection;
    use player::appearance::CannonDelay;
    use projectiles::ShotCooldown;
    use types::supplies::{Ammo, Selectable};

    let mut state = run.state().unwrap().clone();
    let actors = intro_actors(&mut state);
    let actor = &mut actors.rooms.as_mut().unwrap().actor;
    let selected = Selection::OneShot(Selectable::Ammo(Ammo::Missiles));
    actor.carry.select(selected);
    let delay = CannonDelay::new(2).unwrap();
    actor.samus.appearance.hold_cannon(delay);
    actor.shots.restore_cooldown(ShotCooldown(2));
    let base = actor.samus;
    let appearance = base.appearance;
    let expected = player::State {
        appearance: player::appearance::Appearance {
            cannon: CannonDelay::new(1).unwrap(),
            ..appearance
        },
        ..base
    };
    let poses = actor.turns.poses;
    let stock = actors.entry.supplies.ammunition;

    let mut world = with_opening(run, state, run.production.frame_clock());
    let _ = world.advance_front_end(input).unwrap();
    let mut front_end = world.front_end().unwrap().clone();

    let active_actors = intro_actors(&mut front_end);
    let active_actor = &active_actors.rooms.as_ref().unwrap().actor;
    check_released_samus(active_actor, &expected, cut);
    assert_eq!(active_actor.turns.poses, poses);
    assert_eq!(active_actor.carry.selection, selected);
    assert_eq!(active_actor.carry.demo, DemoPad::default());
    assert_eq!(active_actors.entry.supplies.ammunition, stock);
}

fn check_released_samus(
    active_actor: &game::production::played::intro_rooms::Actor,
    expected: &player::State,
    cut: u64,
) {
    assert_eq!(
        active_actor.samus.appearance.cannon.remaining(),
        1,
        "appearance cannon delay advances once at {cut}"
    );
    let mut carried = active_actor.samus;
    let pending = carried.movement.pending_proposal.take();
    assert_eq!(
        pending
            .and_then(|held| held.proposal().unwrap())
            .map(|choice| choice.pose),
        Some(expected.movement.pose),
        "the running pose proposal stays pending at {cut}"
    );
    assert_eq!(
        &carried, expected,
        "remaining player state carries at {cut}"
    );
    assert_eq!(
        active_actor.shots.cooldown,
        projectiles::ShotCooldown(1),
        "weapon spacing advances once at {cut}"
    );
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

fn discovery_frame(
    ending: CutEnd,
    controller: super::Controller,
    intro: flow::modes::IntroCutTiming,
) -> super::front_end::Cut {
    let pressed = super::screens::pressed(controller);
    super::front_end::Cut {
        end: super::FrameInput {
            load: flow::modes::MusicLoadTiming::MayReturn,
            work_end: flow::modes::OpeningWorkTiming::AtFrameEnd,
            work: match ending {
                CutEnd::Finished => scenes::menu::FrameEnd::OneFinished(pressed),
                CutEnd::Unfinished => scenes::menu::FrameEnd::NoneFinished,
            },
            upload: super::DriverUpload::Continuing,
        },
        in_flight: pressed,
        intro,
    }
}

fn discovery_caret(sources: &crate::replay::Sources) -> render::sprite::SpriteFigure {
    crate::replay::cartridge::load(&sources.rom)
        .unwrap()
        .scenes
        .intro
        .art
}

fn discovery_cases() -> crate::replay::index::Index {
    crate::replay::index::Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap()
}

fn discovery_entry_cuts(first: u64, cut: u64) -> Option<Vec<scenes::intro::CutPermissions>> {
    use super::super::witnesses::IntroPermission;
    let offer = match cut.checked_sub(first) {
        Some(0) => Some(IntroPermission::Begin),
        Some(1) => Some(IntroPermission::RoomPublish),
        _ => None,
    };
    offer.map(|permission| Vec::from([permission.permissions()]))
}

fn advance_held(
    current: &mut super::Run,
    controller: super::Controller,
    permission: super::super::witnesses::IntroPermission,
    work_end: flow::modes::OpeningWorkTiming,
) -> super::front_end::FrameReport {
    let timing = [permission.permissions()];
    let frame = super::front_end::Cut {
        end: super::FrameInput {
            load: flow::modes::MusicLoadTiming::MayReturn,
            work_end,
            work: scenes::menu::FrameEnd::NoneFinished,
            upload: super::DriverUpload::Continuing,
        },
        in_flight: super::screens::pressed(controller),
        intro: super::intro_timing(Some(&timing)),
    };
    current.production.advance_front_end(frame).unwrap()
}

#[derive(Debug, PartialEq, Eq)]
struct HeldStage {
    stage: scenes::intro::state::IntroStage,
    work: super::IntroWork,
}

fn held_stage(state: &super::front_end::State<OpeningMusicState>) -> HeldStage {
    let screens = screens(state).expect("held Discovery screens");
    let intro = intro(screens).expect("held Discovery Intro");
    HeldStage {
        stage: intro.scene.intro.stage,
        work: super::IntroWork::at(intro),
    }
}

fn check_discovery_resume(run: &super::Run, controller: super::Controller, cut: u64) {
    use super::super::witnesses::IntroPermission;
    use flow::modes::OpeningWorkTiming::{AtFrameEnd, MayEnd};
    use scenes::intro::state::IntroStage;

    let advance = |current: &mut super::Run, permission: IntroPermission, work_end| {
        advance_held(current, controller, permission, work_end)
    };
    let mut held = run.fork(cut.saturating_sub(1)).unwrap();
    let first = advance(&mut held, IntroPermission::Begin, AtFrameEnd);
    assert_eq!(first.intro_picture, None);
    assert_eq!(first.discovery.as_ref().map(|shown| shown.reply), None);
    assert_eq!(
        held_stage(held.state().unwrap()),
        HeldStage {
            stage: IntroStage::OutOfDiscovery,
            work: super::IntroWork::Pending
        }
    );
    let publish = IntroPermission::Publish;
    let early = advance(&mut held, publish, AtFrameEnd);
    assert_eq!(early.intro_picture, None);
    assert_eq!(early.discovery.as_ref().map(|shown| shown.reply), None);
    let prepared = advance(&mut held, IntroPermission::Hold, MayEnd);
    assert_eq!(prepared.intro_picture, None);
    assert_eq!(prepared.discovery.as_ref().map(|shown| shown.reply), None);
    check_resumed_publication(&mut held, controller, cut);
}

fn check_resumed_publication(held: &mut super::Run, controller: super::Controller, cut: u64) {
    use super::super::witnesses::IntroPermission;
    use flow::modes::OpeningWorkTiming::AtFrameEnd;
    use scenes::intro::state::IntroStage;

    let publish = IntroPermission::Publish;
    let mut restored = held.fork(cut).unwrap();
    let direct = advance_held(held, controller, publish, AtFrameEnd);
    assert_eq!(
        advance_held(&mut restored, controller, publish, AtFrameEnd),
        direct
    );
    assert_eq!(restored.production, held.production);
    assert_eq!(
        held_stage(restored.state().unwrap()),
        HeldStage {
            stage: IntroStage::Text,
            work: super::IntroWork::Ready
        }
    );
    assert_eq!(
        direct.intro_picture,
        Some(super::front_end::IntroPicture::Published)
    );
    assert_ne!(direct.discovery, None, "direct.discovery must not be None");
    let repeated = advance_held(&mut restored, controller, publish, AtFrameEnd);
    assert_eq!(repeated.intro_picture, None);
    assert_eq!(repeated.discovery.as_ref().map(|shown| shown.reply), None);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn discovery_plays_from_page_two_and_resumes_across_interruptions() {
    let sources = crate::replay::played::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let index = discovery_cases();
    let window = named(&index, "discovery/egg-to-page-three")
        .cache_window()
        .unwrap();
    let caret_figure = discovery_caret(&sources);
    let cuts = window.cuts;
    let mut rows = super::super::open_rows(&sources, &lock, &window.row).unwrap();
    let previous = rows.record(window.origin).unwrap();
    let loaded = super::super::ordinary::Content::with_intro(&sources.rom).unwrap();
    let fight_opening = OpeningSource {
        content: &loaded.content,
        intro: loaded.intro,
    };
    let fight = &named(&index, "intro-rooms/fight-first-turn");
    let opened = opening_before_fight(fight_opening, &sources, &lock, fight);
    let mut play = discovery_play(
        discovery_seed(opened, &sources, &previous),
        &loaded.content.assets.sound.content.effect_bank,
        caret_figure,
        &cuts,
    );
    let controller = super::Controller::seeded(&previous.wram).unwrap();
    let last_cut = play.last_cut;
    let tally = cuts.fold(
        DiscoveryTally::starting(previous, controller),
        |tally, cut| play.turn(tally, rows.record(cut).unwrap(), cut),
    );
    assert_eq!(tally.restored.len(), tally.interruptions);
    assert_eq!(tally.releases, 1);
    tally.report(last_cut, window.origin);
}

fn named(
    index: &crate::replay::index::Index,
    id: &str,
) -> crate::replay::index::Case<crate::replay::index::Borrowed> {
    index
        .cases
        .iter()
        .find(|case| case.id.as_str() == id)
        .unwrap()
        .clone()
}

fn discovery_play<'a>(
    DiscoverySeed { run, scenes }: DiscoverySeed<'a>,
    bank: &'a sound::EffectBank,
    caret_figure: render::sprite::SpriteFigure,
    cuts: &std::ops::RangeInclusive<u64>,
) -> DiscoveryPlay<'a> {
    let actors = run.admitted.scenes.actors.as_ref().unwrap();
    let art = actors.discovery.as_ref().unwrap();
    let witness = crate::replay::discovery::PlayedWitness::new(art.clone(), bank, caret_figure);
    DiscoveryPlay {
        run,
        scenes,
        witness,
        first_cut: *cuts.start(),
        last_cut: *cuts.end(),
    }
}

struct DiscoveryPlay<'a> {
    run: super::Run<'a>,
    scenes: super::Scenes,
    witness: crate::replay::discovery::PlayedWitness<'a>,
    first_cut: u64,
    last_cut: u64,
}

struct DiscoveryTally {
    previous: oracle_record::FrameRecord,
    controller: super::Controller,
    restored: Vec<Production>,
    restored_release: Option<Production>,
    interruptions: usize,
    releases: usize,
}

impl DiscoveryTally {
    const fn starting(previous: oracle_record::FrameRecord, controller: super::Controller) -> Self {
        Self {
            previous,
            controller,
            restored: Vec::new(),
            restored_release: None,
            interruptions: 0,
            releases: 0,
        }
    }

    fn report(&self, end: u64, origin: u64) {
        crate::replay::played::tests::diagnostic(&format!(
            "DISCOVERY_LOCAL cuts={} interrupted_checkpoints={} release_checkpoints={} end={}",
            end.saturating_sub(origin),
            self.restored.len(),
            usize::from(self.restored_release.is_some()),
            end,
        ));
    }
}

impl DiscoveryPlay<'_> {
    fn turn(
        &mut self,
        mut tally: DiscoveryTally,
        current: oracle_record::FrameRecord,
        cut: u64,
    ) -> DiscoveryTally {
        let previous = tally.previous;
        let observed = ObservedCut::new(&previous, &current, cut);
        let timing = discovery_entry_cuts(self.first_cut, cut);
        let frame = discovery_frame(
            observed.ending,
            tally.controller,
            super::intro_timing(timing.as_deref()),
        );
        let exit = crate::replay::playback::discovery_exit(&previous.wram, &current.wram).unwrap();
        let releases = tally
            .releases
            .saturating_add(self.released(exit, frame, cut));
        if cut == self.last_cut {
            check_discovery_resume(&self.run, tally.controller, cut);
        }
        let report = self.run.production.advance_front_end(frame).unwrap();
        for fork in tally.restored.iter_mut().chain(&mut tally.restored_release) {
            assert_eq!(
                fork.advance_front_end(frame).unwrap(),
                report,
                "report at {cut}"
            );
            assert_eq!(fork, &self.run.production, "restored Discovery at {cut}");
        }
        let interrupted = self.observe(observed, report);
        DiscoveryTally {
            restored: self.unfinished_checkpoint(observed.ending, cut, tally.restored),
            restored_release: self.release_checkpoint(exit, cut, tally.restored_release),
            controller: tally.controller.read(&current),
            previous: current,
            interruptions: tally.interruptions.saturating_add(interrupted),
            releases,
        }
    }

    fn released(
        &self,
        exit: crate::replay::playback::DiscoveryExit,
        frame: super::front_end::Cut,
        cut: u64,
    ) -> usize {
        if exit == crate::replay::playback::DiscoveryExit::Released {
            check_constructed_release(&self.run, cut, frame);
            1
        } else {
            0
        }
    }

    fn observe(
        &mut self,
        observed: ObservedCut<'_>,
        report: super::front_end::FrameReport,
    ) -> usize {
        use crate::replay::discovery;

        let previous = observed.previous;
        let current = observed.record;
        let cut = observed.cut;
        let state = checked_discovery_room(
            observed,
            self.first_cut,
            self.run.state().unwrap(),
            &mut self.scenes,
        );
        self.witness
            .check(
                previous,
                current,
                &discovery::WitnessFrame { state, report, cut },
            )
            .unwrap();
        usize::from(!discovery::has_completed_cut(previous, current))
    }

    fn unfinished_checkpoint(
        &self,
        ending: CutEnd,
        cut: u64,
        mut restored: Vec<Production>,
    ) -> Vec<Production> {
        if ending == CutEnd::Unfinished {
            restored.push(super::super::restored_production(&self.run.production, cut).unwrap());
        }
        restored
    }

    fn release_checkpoint(
        &self,
        exit: crate::replay::playback::DiscoveryExit,
        cut: u64,
        earlier: Option<Production>,
    ) -> Option<Production> {
        if exit == crate::replay::playback::DiscoveryExit::Released {
            assert_eq!(
                cut.cmp(&self.last_cut),
                std::cmp::Ordering::Less,
                "release checkpoint has a continuation"
            );
            Some(super::super::restored_production(&self.run.production, cut).unwrap())
        } else {
            earlier
        }
    }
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
    assert_eq!(upload_end(&end), Some(1));
    assert_eq!(upload_end(&[write(0, 7), write(1, 0)]), None);
    assert_eq!(
        upload_end(&[write(2, 0), write(3, 0x15), write(1, 1)]),
        None
    );
    assert_eq!(upload_end(&[]), None);
}

fn counted_after_logo(cut: u64) -> [Option<Counter>; 2] {
    Compared::at(CutEnd::Unfinished, Some(253), cut).counters
}

fn finished_counters(cut: u64) -> [Option<Counter>; 2] {
    Compared::at(CutEnd::Finished, None, cut).counters
}

#[test]
fn the_record_selects_the_visible_logo_timer_and_count() {
    assert_eq!(
        [253, 254, 255, 256].map(counted_after_logo),
        [
            [None, None],
            [None, None],
            [None, None],
            [Some(Counter::FinishedFrames), None],
        ]
    );
    let before = |cut| Compared::at(CutEnd::Unfinished, None, cut);
    assert_eq!(before(17).screen, Screen::Blank);
    assert_eq!(before(18).screen, Screen::Whole);
    assert_eq!(before(166).counters, [None, None]);
    assert_eq!(before(167).counters, [Some(Counter::FinishedFrames), None]);
    assert_eq!(
        [32, 33, 152, 153].map(finished_counters),
        [
            [Some(Counter::FinishedFrames), None],
            [Some(Counter::FinishedFrames), Some(Counter::Hold)],
            [Some(Counter::FinishedFrames), Some(Counter::Hold)],
            [Some(Counter::FinishedFrames), None],
        ]
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn intro_required_cut_rejects_missing_and_conflicting_offers() {
    use flow::modes::UnsupportedCutCoverage;
    use scenes::intro::CutPermissions;

    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on").unwrap();
    let opened = super::super::ordinary::Content::with_intro(&sources.rom).unwrap();
    let OpeningReplay { mut run, previous } =
        start_opening(&opened.content, opened.intro, &mut rows).played_through(&mut rows, 1..=568);
    let current = rows.record(569).unwrap();
    for (declarations, expected) in [
        (Vec::new(), UnsupportedCutCoverage::DeclarationMissing),
        (
            Vec::from([CutPermissions::ALL, CutPermissions::NONE]),
            UnsupportedCutCoverage::DeclarationsConflict,
        ),
    ] {
        let mut forked = run.fork(568).unwrap();
        let cut = super::front_end::Cut {
            end: super::FrameInput {
                load: flow::modes::MusicLoadTiming::MayReturn,
                work_end: flow::modes::OpeningWorkTiming::AtFrameEnd,
                work: scenes::menu::FrameEnd::NoneFinished,
                upload: scenes::boot::DriverUpload::Continuing,
            },
            in_flight: super::screens::pressed(forked.controller),
            intro: super::intro_timing(Some(&declarations)),
        };
        let result = forked.production.advance_front_end(cut);
        assert_eq!(
            result,
            Err(super::front_end::Fault::IntroCoverage(expected))
        );
        assert_eq!(forked.production, run.production);
    }
    let _ = run
        .step(ObservedCut::new(&previous, &current, 569), None)
        .unwrap();
}

#[test]
fn a_missing_logo_hold_names_the_expected_field() {
    let at_hold = Compared::at(CutEnd::Finished, None, 33);
    let fields = super::Fields {
        screen: super::ObservedLight::Lit(15),
        finished_frames: 16,
        hold: Some(119),
    };
    let expected = at_hold.observations(&fields).unwrap();
    let without_hold = super::Fields {
        hold: None,
        ..fields
    };
    assert_eq!(
        super::differs(&expected, &at_hold.observations(&without_hold).unwrap(), 33),
        Err(super::data_failure(
            Some(33),
            "played comparison missing power-on.hold"
        ))
    );
}

fn check_unsampled_colour(run: &super::Run, observed: ObservedCut<'_>) {
    const VISIBLE_ENCOUNTER_COLOUR: usize = 241;

    let previous = observed.previous;
    let current = observed.record;
    let cut = observed.cut;
    let unsampled = unsampled_encounter(current);
    let restored = cut.checked_sub(1);
    let _ = run
        .fork(cut)
        .unwrap()
        .step(ObservedCut::new(previous, &unsampled, cut), restored)
        .unwrap();

    let changed = flipped_colour(&unsampled, VISIBLE_ENCOUNTER_COLOUR);
    let outcome = run
        .fork(cut)
        .unwrap()
        .step(ObservedCut::new(previous, &changed, cut), restored);
    assert_eq!(
        outcome.err(),
        Some(crate::replay::Outcome::Difference {
            cut,
            field: "intro.flashback-sprite7".into(),
        })
    );
}

fn check_moved_encounter(run: &super::Run, observed: ObservedCut<'_>) {
    let previous = observed.previous;
    let current = observed.record;
    let cut = observed.cut;
    let mut changed = current.clone();
    move_encounter_piece(&run.encounter_picture, &mut changed.oam);
    let outcome = run.fork(cut).unwrap().step(
        ObservedCut::new(previous, &changed, cut),
        cut.checked_sub(1),
    );
    assert_eq!(
        outcome.err(),
        Some(crate::replay::Outcome::Difference {
            cut,
            field: "front-end.intro-encounter-draw".into(),
        })
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn flashback_picture_exposes_encounter_draw_and_colours_when_work_resumes() {
    const RECOVERY: u64 = 2_427;

    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on").unwrap();
    let opened = super::super::ordinary::Content::with_intro(&sources.rom).unwrap();
    let mut opening = start_opening(&opened.content, opened.intro, &mut rows);
    for cut in 1..=RECOVERY {
        let current = rows.record(cut).unwrap();
        let OpeningReplay { run, previous } = &opening;
        if super::intro_picture_boundary(cut).is_some() {
            check_unsampled_colour(run, ObservedCut::new(previous, &current, cut));
        }
        if super::intro_picture_boundary(cut) == Some(super::IntroPicture::Published) {
            check_moved_encounter(run, ObservedCut::new(previous, &current, cut));
        }
        if matches!(cut, 2_388 | 2_389 | 2_394 | 2_426) {
            check_suit_tint(run, previous, &current, cut);
        }
        let _ = opening.advance(current, cut);
    }
}

fn unsampled_encounter(current: &oracle_record::FrameRecord) -> oracle_record::FrameRecord {
    const TRANSPARENT_ENCOUNTER_COLOUR: usize = 240;
    const UNFETCHED_ENCOUNTER_COLOUR: usize = 254;
    const DORMANT_OBJ_COLOUR: usize = 129;

    let mut changed = [
        TRANSPARENT_ENCOUNTER_COLOUR,
        UNFETCHED_ENCOUNTER_COLOUR,
        DORMANT_OBJ_COLOUR,
    ]
    .into_iter()
    .fold(current.clone(), |record, slot| {
        flipped_colour(&record, slot)
    });
    let (chunks, _) = changed
        .oam
        .get_mut(..512)
        .expect("low OAM")
        .as_chunks_mut::<4>();
    let hidden_tile = chunks
        .iter_mut()
        .find(|piece| piece[1] == game::exact::sprites::HIDDEN_Y)
        .and_then(|piece| piece.get_mut(2))
        .unwrap();
    *hidden_tile ^= 1;
    changed
}

fn check_suit_tint(
    run: &super::Run,
    previous: &oracle_record::FrameRecord,
    current: &oracle_record::FrameRecord,
    cut: u64,
) {
    let restored = cut.checked_sub(1);
    let tinted = flipped_colour(current, 192);
    let _ = run
        .fork(cut)
        .unwrap()
        .step(ObservedCut::new(previous, &tinted, cut), restored)
        .unwrap();
    let changed = flipped_colours(&tinted, 193..208);
    assert_eq!(
        run.fork(cut)
            .unwrap()
            .step(ObservedCut::new(previous, &changed, cut), restored)
            .err(),
        Some(crate::replay::Outcome::Difference {
            cut,
            field: "intro.suit-tint".into()
        })
    );
}

fn flipped_colours(
    record: &oracle_record::FrameRecord,
    slots: std::ops::Range<usize>,
) -> oracle_record::FrameRecord {
    let (before, rest) = record
        .cgram
        .split_at_checked(slots.start)
        .expect("flipped colours");
    let (flipped, after) = rest.split_at_checked(slots.len()).expect("flipped colours");
    oracle_record::FrameRecord {
        cgram: before
            .iter()
            .copied()
            .chain(flipped.iter().map(|rgb| rgb ^ 1))
            .chain(after.iter().copied())
            .collect(),
        ..record.clone()
    }
}

fn flipped_colour(record: &oracle_record::FrameRecord, slot: usize) -> oracle_record::FrameRecord {
    flipped_colours(record, slot..slot.strict_add(1))
}

fn move_encounter_piece(encounter: &super::expected::Expectations, oam: &mut [u8]) {
    let draw = encounter.oam(oam).unwrap();
    let &[x, y, tile, attributes, ..] = draw.first_chunk::<5>().unwrap();
    let (chunks, _) = oam.get_mut(..512).expect("low OAM").as_chunks_mut::<4>();
    let first_x = chunks
        .iter_mut()
        .find(|piece| piece.as_slice() == [x, y, tile, attributes])
        .and_then(|piece| piece.first_mut())
        .unwrap();
    *first_x = first_x.wrapping_add(1);
}

#[test]
fn the_logo_compares_the_light_only_when_shown() {
    let observe = |raw| {
        let fields = super::Fields {
            screen: super::ObservedLight::recorded(raw),
            finished_frames: 1,
            hold: None,
        };
        Compared::at(CutEnd::Finished, None, 18)
            .observations(&fields)
            .unwrap()
    };
    assert_eq!(observe(0x80), observe(0x8f));
    assert_ne!(observe(0x80), observe(0x0f));
    assert_ne!(observe(1), observe(2));
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn headless_boot_matches_each_recorded_cut_until_the_upload_reply() {
    use game::production::boot::{Player, Stop};

    let sources = crate::replay::played::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on").unwrap();
    let opened = super::super::ordinary::Content::with_intro(&sources.rom).unwrap();
    let mut opening = start_opening(&opened.content, opened.intro, &mut rows);
    let mut game = opening.run.current().clone();
    let mut player = Player::new(&mut game);
    let mut controller = super::Controller::default();
    let mut polls = BootPolls::default();
    for cut in 1..=167 {
        let current = rows.record(cut).unwrap();
        let frame = player
            .step(Some(boot_timing(&current)), || polls.read(&current))
            .unwrap();
        controller = controller.read(&current);
        assert!(frame.pad == controller.pad(), "controller at {cut}");
        let _ = opening.advance(current, cut);
        assert!(
            seed_world(frame.game) == seed_world(opening.run.current()),
            "boot state at {cut}"
        );
    }
    assert_eq!(polls.count, 150);
    let next = rows.record(168).unwrap();
    let stopped = player.step(Some(boot_timing(&next)), || Err(Stop::EndOfInput));
    assert_eq!(stopped.err(), Some(Stop::SoundDriverUpload));
    assert!(
        seed_world(&game) == seed_world(opening.run.current()),
        "refused boot cut advanced"
    );
}

fn boot_timing(record: &oracle_record::FrameRecord) -> game::production::boot::Timing {
    use game::production::boot::{Poll, Timing};
    Timing {
        work: super::cut_end(record),
        poll: if super::is_polled(record) {
            Poll::Read
        } else {
            Poll::Hold
        },
    }
}

#[derive(Default)]
struct BootPolls {
    count: usize,
}

impl BootPolls {
    fn read(
        &mut self,
        current: &oracle_record::FrameRecord,
    ) -> Result<types::Set<types::ControllerButton>, game::production::boot::Stop> {
        self.count = self.count.strict_add(1);
        game::exact::pad::decode(current.pad.0)
            .ok_or(game::production::boot::Stop::InvalidController)
    }
}

mod encounter;
