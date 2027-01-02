use crate::replay::played::ReplayStop;
use crate::replay::played::tests::flip_word;
use crate::replay::played::tests::seed_world;
use flow::modes::OpeningMusicState;
mod handoff;
mod pages;
mod receiver;

use crate::replay::played::rows::Playback;

const PROBE: usize = 0xfe;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shaft_bg2_scroll_reaches_the_station_and_flight() {
    use super::super::{Run, open_rows, ordinary, read_lock, seed_controller};

    let sources = super::super::tests::sources();
    let lock = read_lock(&sources).unwrap();
    let row = "chain-any-0010-DF8D";
    let mut rows = open_rows(&sources, &lock, row).unwrap();
    let start = rows.record(0).unwrap();
    let content = ordinary::Content::load(&sources.rom).unwrap();
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut room = Run::from_record(&start, &content, &witnesses).unwrap();
    let controller = seed_controller(&start).unwrap();
    assert_eq!(
        room.through(&mut rows, Playback::new(start, controller, 1..=518))
            .unwrap(),
        ReplayStop::expected_end(518)
    );
    assert_eq!(
        rows.place(518).unwrap(),
        crate::replay::played::rows::RowLocation::new("chain-any-0011-DF45".into(), 239)
    );
    let prepared = rows.record(518).unwrap();
    let video = &room.view().unwrap().video.video;
    super::super::room_video::compare_shaft_scroll(video, &prepared, 13_311).unwrap();

    let mut shaft = super::shaft::seed(&sources.rom, &prepared).unwrap();
    copy_bg2_scroll(&mut shaft.world, video);
    shaft_to_flight(&sources, &lock, shaft, prepared);
}

fn shaft_to_flight(
    sources: &crate::replay::Sources,
    lock: &crate::lock::Lock,
    shaft: super::shaft::ShaftSeed,
    prepared: oracle_record::FrameRecord,
) {
    let mut movie = super::super::open_rows(sources, lock, "any-power-on").unwrap();
    assert_eq!(
        super::through_shaft(
            shaft,
            &mut movie,
            super::SeededCuts {
                seed: prepared,
                cuts: 13_312..=15_196
            },
        )
        .unwrap(),
        ReplayStop::expected_end(1885)
    );
    let mut flight = super::super::open_rows(sources, lock, "chain-any-0011-DF45").unwrap();
    let flight_seed = flight.record(1004).unwrap();
    crate::replay::zebes::assert_admitted_picture(&sources.rom, &flight_seed);
}

fn platform_video(video: &mut Option<game::VideoState>) -> Option<&mut game::state::video::Video> {
    match video {
        Some(game::VideoState::Platform(platform)) => Some(platform),
        Some(game::VideoState::Room(_)) | None => None,
    }
}

fn copy_bg2_scroll(world: &mut game::State<OpeningMusicState>, room: &game::state::video::Video) {
    let shaft_video = platform_video(&mut world.video).expect("shaft uses platform video");
    shaft_video
        .committed
        .set_back_scroll(room.committed.scroll[1]);
    shaft_video
        .batch
        .registers
        .set_back_scroll(room.batch.registers.scroll[1]);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn owned_shaft_uses_the_existing_movie_coordinates() {
    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on").unwrap();
    assert_eq!(
        rows.place(13_311).unwrap(),
        crate::replay::played::rows::RowLocation::new("chain-any-0011-DF45".into(), 239)
    );
    let previous = rows.record(13_311).unwrap();
    let shaft = super::shaft::seed(&sources.rom, &previous).unwrap();
    let ReplayStop { held, stop } = super::through_shaft(
        shaft,
        &mut rows,
        super::SeededCuts {
            seed: previous,
            cuts: 13_312..=15_197,
        },
    )
    .unwrap();
    assert_eq!(held, 1885);
    assert_eq!(
        stop,
        super::Stop::At(super::Outcome::Unsupported {
            cut: Some(15_197),
            dependency: "Landing Site room entry and player placement".into(),
        })
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn leaving_the_shaft_uses_the_current_world_video() -> Result<(), super::Outcome> {
    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources)?;
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on")?;
    let previous = rows.record(13_311)?;
    let super::shaft::ShaftSeed {
        world: mut shaft,
        content,
    } = super::shaft::seed(&sources.rom, &previous)?;
    let camera = crate::replay::camera::seed(&previous.wram)?;
    let word = 0x5fff;
    let changed = flip_vram_word(&mut shaft, word)?;
    let mut live = super::shaft::admit_owned(shaft, content, 13_311)?;
    let StationEntry {
        restored,
        input,
        output,
        cut,
    } = station_entry(&mut rows, &mut live, previous)?;
    check_carried_escape(&restored, camera);
    check_carried_escape(&live, camera);
    check_dispatch_owners(&restored, &input, cut)?;
    check_replayed(restored, &live, &input, &output);
    assert_eq!(
        live.video().unwrap().memory.vram.as_slice().get(word),
        Some(&changed)
    );
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shaft_progress_commits_only_with_the_recorded_departure_cut() -> Result<(), super::Outcome> {
    use game::production::{Content, Production, Rules, SceneContent, System};

    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources)?;
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on")?;
    let previous = rows.record(13_311)?;
    let seed = super::shaft::seed(&sources.rom, &previous)?;
    let cut = shaft_input(&previous, &rows.successor(13_312, &previous)?)?;
    let content = Content {
        scene: Some(SceneContent::Escape(Box::new(seed.content))),
        ..Content::default()
    };
    let selection = types::set_of([System::Scene, System::Progress]);
    let mut live = Production::admit_world(
        seed.world.clone(),
        selection,
        content.clone(),
        Rules::default(),
    )
    .unwrap();
    assert_eq!(seed_world(&live), seed.world);
    check_progress_retry(&mut live, content, &cut);
    Ok(())
}

fn check_progress_retry(
    live: &mut game::production::Production,
    content: game::production::Content,
    cut: &game::production::played::departure::Input,
) {
    use game::production::{
        FrameInput, Production, ProductionFault, Rules, SceneFrame, System, Unsupported,
    };
    use session::progress::{Asked, Report};

    let saved = live.save().unwrap();
    let reports = [Report::ZebetiteDestroyed];
    let incomplete = FrameInput {
        progress: Some(&reports),
        ..FrameInput::default()
    };
    assert_eq!(
        live.advance(incomplete),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Scene)
        ))
    );
    assert!(
        live.save().unwrap() == saved,
        "failed cut changed the shaft or progress"
    );
    let mut restored = Production::restore(&saved, content, Rules::default()).unwrap();
    let input = FrameInput {
        scene: Some(SceneFrame::Departure(cut)),
        ..incomplete
    };
    let output = live.advance(input).unwrap();
    assert_eq!(output.progress, Some(Asked::Nothing));
    assert_eq!(live.progress().unwrap().zebetites.get(), 1);
    assert_eq!(restored.advance(input).unwrap(), output);
    assert!(
        restored.save().unwrap() == live.save().unwrap(),
        "shaft retry diverged"
    );
}

fn check_carried_escape(active: &game::production::Production, camera: camera::Camera) {
    use game::production::{Production, Rules, System};

    let world = game::State {
        camera: Some(camera),
        ..seed_world(active)
    };
    let carried = Production::admit_world(
        world,
        types::set_of([System::Progress, System::Camera]),
        active.checkpoint_content(),
        Rules::default(),
    )
    .unwrap();
    let restored = carried.restore_from(&carried.save().unwrap()).unwrap();
    for idle in [&carried, &restored] {
        assert!(
            idle.blackout() == active.blackout(),
            "lost carried blackout"
        );
        assert_eq!(idle.blackout_supplies(), active.blackout_supplies());
        assert!(idle.battery() == active.battery(), "lost carried battery");
        assert!(
            idle.departure() == active.departure(),
            "lost carried departure"
        );
    }
}

struct StationEntry {
    restored: game::production::Production,
    input: game::production::played::departure::Input,
    output: game::production::Bus,
    cut: u64,
}

fn station_entry(
    rows: &mut super::super::rows::Rows<'_>,
    live: &mut game::production::Production,
    mut previous: oracle_record::FrameRecord,
) -> Result<StationEntry, super::Outcome> {
    use game::production::{SceneFrame, escape_departure::Output};

    for cut in 13_312..=13_450 {
        let current = rows.successor(cut, &previous)?;
        let input = shaft_input(&previous, &current)?;
        let saved = live.save().unwrap();
        let restored = live.restore_from(&saved).unwrap();
        let output = live.advance(SceneFrame::Departure(&input).into()).unwrap();
        if matches!(output.escape(), Some(Output::Explosion(_))) {
            return Ok(StationEntry {
                restored,
                input,
                output,
                cut,
            });
        }
        previous = current;
    }
    Err(crate::replay::data_failure(
        None,
        "shaft never entered the Station scene",
    ))
}

fn flip_vram_word(
    seed: &mut game::State<OpeningMusicState>,
    word: usize,
) -> Result<u16, super::Outcome> {
    let game::VideoState::Platform(video) = seed.video.as_mut().unwrap() else {
        return Err(crate::replay::data_failure(
            None,
            "shaft uses platform video",
        ));
    };
    flip_word(&mut video.memory.vram, word, 1);
    Ok(video
        .memory
        .vram
        .as_slice()
        .get(word)
        .copied()
        .expect("the flipped word"))
}

fn shaft_input(
    previous: &oracle_record::FrameRecord,
    current: &oracle_record::FrameRecord,
) -> Result<game::production::played::departure::Input, super::Outcome> {
    Ok(game::production::played::departure::Input::Shaft {
        work: crate::replay::blackout::work(
            previous,
            current,
            crate::replay::blackout::Elevator::Continuing,
        )?,
        station: crate::replay::explosion::timing(previous, current)?,
    })
}

fn check_replayed(
    mut restored: game::production::Production,
    live: &game::production::Production,
    input: &game::production::played::departure::Input,
    output: &game::production::Bus,
) {
    let replayed = restored
        .advance(game::production::SceneFrame::Departure(input).into())
        .unwrap();
    assert_eq!(
        &replayed, output,
        "restored departure publishes the same output"
    );
    assert_eq!(
        &restored, live,
        "restored production follows the live departure"
    );
}

fn check_dispatch_owners(
    shaft: &game::production::Production,
    input: &game::production::played::departure::Input,
    cut: u64,
) -> Result<(), super::Outcome> {
    use game::production::SceneFrame;
    use game::production::played::departure::Scene;

    let mut world = seed_world(shaft);
    let Some(game::VideoState::Platform(video)) = &mut world.video else {
        return Err(crate::replay::data_failure(Some(cut), "shaft admission"));
    };
    let Some(content) = shaft.escape_content() else {
        return Err(crate::replay::data_failure(Some(cut), "shaft admission"));
    };
    let flipped = crate::replay::played::tests::flipped_colour(&video.memory.cgram, PROBE, 1);
    let game::state::video::CgramWord(expected) = video.memory.cgram[PROBE];
    video.memory.show_colours(flipped);
    let preserved = edit_preserved(&mut world, input);
    let mut live = super::shaft::admit_owned(world, content.clone(), cut)?;
    let mut restored = live.restore_from(&live.save().unwrap()).unwrap();
    for production in [&mut live, &mut restored] {
        let _ = production
            .advance(SceneFrame::Departure(input).into())
            .unwrap();
        let run = production
            .departure()
            .expect("Station departure is admitted");
        let Scene::Station(station) = &run.scene else {
            return Err(crate::replay::data_failure(Some(cut), "station dispatch"));
        };
        assert_eq!(station.model.carried.palette.0[PROBE].bits(), expected);
        preserved.check(&seed_world(production));
    }
    assert_eq!(
        live, restored,
        "restored station dispatch matches live production"
    );
    Ok(())
}

fn edit_preserved(
    world: &mut game::State<OpeningMusicState>,
    input: &game::production::played::departure::Input,
) -> Preserved {
    let original = world.frame_clock.unwrap();
    let shared_random::RandomNumber(number) = original.random.number;
    let admitted_clock = game::production::played::frame::State {
        finished_frames: original.finished_frames ^ 256,
        random: shared_random::RandomSequence {
            number: shared_random::RandomNumber(number ^ 1),
        },
        ..original
    };
    world.start_clock(admitted_clock);
    let clock = dispatched_clock(admitted_clock, input);
    let saved_cartridge = flip_cartridge_mark(world);
    let kept = world.progress.clone().unwrap();
    let progress = session::progress::Progress {
        inventory: session::progress::Inventory {
            supplies: types::supplies::Supplies {
                energy_capacity: types::WholeEnergy::new(399).unwrap(),
                ..kept.inventory.supplies
            },
            ..kept.inventory
        },
        ..kept
    };
    world.keep_progress(progress.clone());
    Preserved {
        clock,
        progress,
        cartridge: saved_cartridge,
    }
}

fn flip_cartridge_mark(
    world: &mut game::State<OpeningMusicState>,
) -> Box<game::production::played::front_end::Cartridge> {
    let cartridge = world.cartridge.as_mut().unwrap();
    let mark = &mut cartridge.state.cartridge.mark;
    *mark = if *mark == save_files::Completion::Completed {
        save_files::Completion::Incomplete
    } else {
        save_files::Completion::Completed
    };
    cartridge.clone()
}

struct Preserved {
    clock: game::production::played::frame::State,
    progress: session::progress::Progress,
    cartridge: Box<game::production::played::front_end::Cartridge>,
}

impl Preserved {
    fn check(&self, world: &game::State<OpeningMusicState>) {
        assert_eq!(world.frame_clock, Some(self.clock));
        assert_eq!(
            world.progress.as_ref(),
            Some(&self.progress),
            "station dispatch preserves progress"
        );
        assert_eq!(
            world.cartridge.as_deref(),
            Some(self.cartridge.as_ref()),
            "station dispatch preserves the cartridge"
        );
    }
}

fn dispatched_clock(
    admitted_clock: game::production::played::frame::State,
    input: &game::production::played::departure::Input,
) -> game::production::played::frame::State {
    use game::production::played::{departure::Input, explosion::Cut};

    let extra_frames = match input {
        &Input::Shaft {
            station: Cut::Finished { frames, .. },
            ..
        } => frames,
        Input::Shaft {
            station: Cut::Unfinished,
            ..
        }
        | Input::Scene(_)
        | Input::Loader(_) => 0,
    };
    let mut random = admitted_clock.random;
    let _ = shared_random::advance_random(&mut random);
    game::production::played::frame::State {
        finished_frames: admitted_clock
            .finished_frames
            .wrapping_add(u16::from(extra_frames)),
        random,
        ..admitted_clock
    }
}

pub(super) const BLACKOUT_PUBLICATION_CUT: u64 = 13_313;

pub(super) fn check_publication_rollback(
    live: &game::production::Production,
    input: &game::production::played::departure::Input,
    cut: u64,
) -> Result<(), super::Outcome> {
    use game::production::blackout::PassagePublication;
    use game::production::played::departure::Input;

    let Input::Shaft { work, .. } = input else {
        return Err(crate::replay::data_failure(
            Some(cut),
            "shaft publication input",
        ));
    };
    assert_eq!(work.publication, PassagePublication::Publishes);
    let assets = publication_assets(live, cut)?;
    let fail = |_| super::Outcome::CheckpointFailure { cut };
    let saved = live.save().map_err(fail)?;
    let retried = refuse_publication(live, assets, input, cut)?;
    let direct = live
        .restore_from(&saved)
        .map_err(|_| super::Outcome::CheckpointFailure { cut })?;
    let wanted = check_retried_publication(direct, retried, input, cut)?;
    let Some(game::production::escape_departure::Output::Blackout(output)) = wanted.escape() else {
        return Err(crate::replay::data_failure(
            Some(cut),
            "blackout publication output",
        ));
    };
    assert_ne!(
        output.standing_publication,
        game::state::video::StandingStrips::default()
    );
    super::super::tests::diagnostic(&format!("BLACKOUT PUBLICATION ROLLBACK {cut}"));
    Ok(())
}

fn publication_assets(
    live: &game::production::Production,
    cut: u64,
) -> Result<&game::production::escape_departure::Content, super::Outcome> {
    let Some(video) = live.video() else {
        return Err(crate::replay::data_failure(
            Some(cut),
            "shaft publication video",
        ));
    };
    assert_ne!(
        video.batch.standing_strips,
        game::state::video::StandingStrips::default()
    );
    let Some(assets) = live.escape_content() else {
        return Err(crate::replay::data_failure(
            Some(cut),
            "shaft publication content",
        ));
    };
    Ok(assets)
}

fn refuse_publication(
    live: &game::production::Production,
    assets: &game::production::escape_departure::Content,
    input: &game::production::played::departure::Input,
    cut: u64,
) -> Result<game::production::Production, super::Outcome> {
    use game::production::blackout::Fault;
    use game::production::{ProductionFault, SceneFrame, Unsupported};

    let shaft = assets.shaft.clone();
    let missing = Box::new(game::production::escape_departure::Content {
        shaft: game::production::blackout::Content {
            standing: None,
            ..shaft
        },
        departure: assets.departure.clone(),
    });
    let mut refused = admit_escape(seed_world(live), missing, cut)?;
    let before = saved_at(&refused, cut)?;
    let frame = SceneFrame::Departure(input);
    assert_eq!(
        refused.advance(frame.into()).err(),
        Some(ProductionFault::Unsupported(Unsupported::Blackout(
            Fault::StandingPicture,
        ))),
        "late publication at cut {cut}",
    );
    assert!(
        saved_at(&refused, cut)? == before,
        "refused cut {cut} changed checkpoint"
    );
    assert_eq!(
        seed_world(&refused),
        seed_world(live),
        "refused cut {cut} changed world"
    );
    let world = seed_world(&refused);
    admit_escape(world, Box::new(assets.clone()), cut)
}

fn saved_at(
    production: &game::production::Production,
    cut: u64,
) -> Result<game::production::SavedProduction, super::Outcome> {
    production
        .save()
        .map_err(|_| super::Outcome::CheckpointFailure { cut })
}

fn admit_escape(
    world: game::State<OpeningMusicState>,
    assets: Box<game::production::escape_departure::Content>,
    cut: u64,
) -> Result<game::production::Production, super::Outcome> {
    use game::production::{Production, Rules, SceneContent};

    Production::admit_scene_state(world, SceneContent::Escape(assets), Rules::default())
        .map_err(|_| super::Outcome::CheckpointFailure { cut })
}

fn check_retried_publication(
    mut direct: game::production::Production,
    mut retried: game::production::Production,
    input: &game::production::played::departure::Input,
    cut: u64,
) -> Result<game::production::Bus, super::Outcome> {
    use game::production::{Production, Rules, SceneFrame};

    let fail = |_| super::Outcome::CheckpointFailure { cut };
    let frame = SceneFrame::Departure(input);
    let wanted = direct.advance(frame.into()).unwrap();
    let retried_output = retried.advance(frame.into()).unwrap();
    assert_eq!(retried_output, wanted, "retried publication at {cut}");
    assert_eq!(
        seed_world(&retried),
        seed_world(&direct),
        "retried world at {cut}"
    );
    let checkpoint = retried.save().map_err(fail)?;
    let resumed = Production::restore(&checkpoint, direct.checkpoint_content(), Rules::default())
        .map_err(|_| super::Outcome::CheckpointFailure { cut })?;
    assert_eq!(
        seed_world(&resumed),
        seed_world(&direct),
        "retried checkpoint at {cut}"
    );
    Ok(wanted)
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn navigation_light_progress_and_look_are_checked_at_both_checkpoint_boundaries() {
    use effects::palette::Unsupported::InvalidPlace;
    use game::production::played::{departure, explosion, zebes};
    use game::production::{AdmissionFault, SceneContent};

    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut row = super::super::open_rows(&sources, &lock, "chain-any-0011-DF45").unwrap();
    let super::DepartureSeed {
        world: station,
        content: departure,
    } = super::seed(&sources.rom, &row.record(241).unwrap()).unwrap();
    let crate::replay::zebes::FlightSeed {
        world: flight,
        content: zebes,
    } = crate::replay::zebes::seed_state(&sources.rom, &row.record(1004).unwrap()).unwrap();
    let navigation = zebes.art.navigation_light;
    assert_eq!(departure.station.scene.navigation_light, navigation);
    for case in [
        LightCase {
            state: station,
            content: SceneContent::Departure(Box::new(departure)),
            refused: AdmissionFault::Departure(departure::Fault::Station(
                explosion::Fault::ColourEffect(InvalidPlace(1)),
            )),
        },
        LightCase {
            state: flight,
            content: SceneContent::Zebes(Box::new(zebes)),
            refused: AdmissionFault::Zebes(zebes::Fault::ColourEffect(InvalidPlace(1))),
        },
    ] {
        check_light_case(case, navigation);
    }
}

struct LightCase {
    state: game::State<OpeningMusicState>,
    content: game::production::SceneContent,
    refused: game::production::AdmissionFault,
}

fn running_light(
    effect: render::colour_effects::ColourEffectRef,
    cursor: types::program::Cursor,
) -> render::colour_effects::Place {
    render::colour_effects::Place::Running(render::colour_effects::RunningEffect { effect, cursor })
}

fn check_light_case(
    LightCase {
        mut state,
        content,
        refused,
    }: LightCase,
    navigation: render::colour_effects::ColourEffectRef,
) {
    use game::production::{Production, Rules};
    use types::program::{Cursor, Frames};

    let last = LAST_LIGHT;
    let slot = light_slot(&mut state).expect("a departure light slot");
    *slot = running_light(navigation, last);
    let live =
        Production::admit_scene_state(state.clone(), content.clone(), Rules::default()).unwrap();
    let saved = live.save().unwrap();
    assert_eq!(live.restore_from(&saved).unwrap(), live);
    let refused_slot = light_slot(&mut state).expect("a departure light slot");
    *refused_slot = running_light(
        navigation,
        Cursor {
            hold: Frames::of::<5>(),
            ..last
        },
    );
    assert_eq!(
        Production::admit_scene_state(state, content.clone(), Rules::default()),
        Err(refused)
    );
    check_changed_light(&saved, content, navigation);
}

const LIGHT_SHOWN: types::program::StepIndex = types::program::StepIndex(13);
const LAST_LIGHT: types::program::Cursor = types::program::Cursor {
    at: types::program::At::On(LIGHT_SHOWN),
    hold: types::program::Frames::of::<4>(),
    counter: None,
};

fn check_changed_light(
    saved: &game::production::SavedProduction,
    mut content: game::production::SceneContent,
    navigation: render::colour_effects::ColourEffectRef,
) {
    use game::production::{AdmissionFault, Production, Rules};

    let lights = light_content(&mut content).expect("expected the Zebes flight");
    let effect = lights.get(&navigation).unwrap();
    let mut colours = effect.program().showing(LAST_LIGHT).unwrap().clone();
    let first = colours.first_mut().expect("a lit colour");
    first.clone_from(&render::Colour::new(first.bits() ^ 1).unwrap());
    let lit = effect.with_colours(LIGHT_SHOWN, &colours).unwrap();
    let _ = lights.insert(navigation, lit);
    let changed = game::production::Content {
        scene: Some(content),
        ..Default::default()
    };
    assert_eq!(
        Production::restore(saved, changed, Rules::default()),
        Err(AdmissionFault::ContentChanged)
    );
}

#[derive(Debug)]
enum MissingLight {
    Departure,
    Station,
    Elsewhere,
}

fn light_slot(
    state: &mut game::State<OpeningMusicState>,
) -> Result<&mut render::colour_effects::Place, MissingLight> {
    match &mut state.mode {
        Some(game::ModeState::Escape(escape)) => escape_light_slot(escape),
        _ => Err(MissingLight::Departure),
    }
}

fn escape_light_slot(
    escape: &mut game::production::escape_departure::State,
) -> Result<&mut render::colour_effects::Place, MissingLight> {
    use game::production::escape_departure;
    use game::production::played::departure::Scene;

    match escape {
        escape_departure::State::Departure(run) => match &mut run.scene {
            Scene::Station(station) => Ok(station
                .model
                .places
                .places
                .first_mut()
                .expect("a light place")),
            Scene::Flight(_) => Err(MissingLight::Station),
        },
        escape_departure::State::Zebes(flight) => Ok(flight
            .colours
            .effects
            .places
            .first_mut()
            .expect("a light place")),
        escape_departure::State::Shaft(_)
        | escape_departure::State::Cinematics(_)
        | escape_departure::State::LandingSite(_) => Err(MissingLight::Elsewhere),
    }
}

fn light_content(
    content: &mut game::production::SceneContent,
) -> Option<&mut render::colour_effects::EffectContent> {
    use game::production::SceneContent;
    match content {
        SceneContent::Departure(departure) => Some(&mut departure.station.art.effects),
        SceneContent::Zebes(flight) => Some(&mut flight.art.effects),
        SceneContent::IntroRooms(_)
        | SceneContent::Playback(_)
        | SceneContent::Flashback(_)
        | SceneContent::Discovery(_)
        | SceneContent::Intro(..)
        | SceneContent::Escape(_)
        | SceneContent::LandingSite(_)
        | SceneContent::Played(_)
        | SceneContent::FrontEnd(_)
        | SceneContent::Blackout(_)
        | SceneContent::CeresFlight(_) => None,
    }
}

pub(in crate::replay::played) fn check_escape_receivers(
    receiver: &game::production::Production,
    different_rules: &game::production::Production,
    shaft: &game::production::SavedProduction,
) -> Result<(), super::Outcome> {
    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources)?;
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on")?;
    let previous = rows.record(13_311)?;
    let mut direct = receiver.restore_from(shaft).unwrap();
    let first = station_entry(&mut rows, &mut direct, previous)?;
    let sender = first.restored;
    let before = sender.save().unwrap();
    drop(sender);
    let receivers = Receivers {
        receiver,
        different_rules,
    };
    let restored = receivers.resume(&before);
    assert_ne!(restored.blackout(), None);
    check_replayed(restored, &direct, &first.input, &first.output);

    receivers.check_station(direct, &mut rows, first.cut)
}

struct Receivers<'a> {
    receiver: &'a game::production::Production,
    different_rules: &'a game::production::Production,
}

impl Receivers<'_> {
    fn check_station(
        &self,
        mut direct: game::production::Production,
        rows: &mut super::Rows<'_>,
        entry: u64,
    ) -> Result<(), super::Outcome> {
        use game::production::SceneFrame;
        let saved = direct.save().unwrap();
        let current = rows.record(entry)?;
        let cut = entry.saturating_add(1);
        let next = rows.successor(cut, &current)?;
        let observed = crate::replay::departure::ReceivingCut {
            previous: &current,
            current: &next,
            cut,
        };
        let input = super::departure_input(&direct, observed, &rows.extra_finished()?)?;
        let output = direct
            .advance(SceneFrame::Departure(&input).into())
            .unwrap();
        let expected = direct.save().unwrap();
        drop(direct);
        let mut restored = self.resume(&saved);
        assert_ne!(restored.departure(), None);
        let replayed = restored
            .advance(SceneFrame::Departure(&input).into())
            .unwrap();
        assert!(replayed == output, "post-blackout output at {cut}");
        assert!(
            restored.save().unwrap() == expected,
            "post-blackout state at {cut}"
        );
        Ok(())
    }

    fn resume(&self, saved: &game::production::SavedProduction) -> game::production::Production {
        let before = self.different_rules.save().unwrap();
        assert_eq!(
            self.different_rules.restore_from(saved).err(),
            Some(game::production::AdmissionFault::RulesChanged)
        );
        assert!(
            self.different_rules.save().unwrap() == before,
            "refusal preserves the receiver"
        );
        let restored = self.receiver.restore_from(saved).unwrap();
        assert!(
            &restored.save().unwrap() == saved,
            "fresh receiver preserves the checkpoint"
        );
        restored
    }
}
