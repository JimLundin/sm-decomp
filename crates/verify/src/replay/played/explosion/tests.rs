use crate::replay::played::ReplayStop;
mod pages;

use crate::replay::played::rows::Playback;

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
    super::super::room_video::compare_shaft_bg2_scroll(video, &prepared, 13_311).unwrap();

    let mut shaft = super::shaft::seed(&sources.rom, &prepared).unwrap();
    let shaft_video = match shaft.world.video.as_mut().unwrap() {
        game::VideoState::Platform(platform) => platform,
        game::VideoState::Room(_) => panic!("shaft uses platform video"),
    };
    shaft_video.committed.scroll[1] = video.committed.scroll[1];
    shaft_video.batch.registers.scroll[1] = video.batch.registers.scroll[1];
    let mut movie = open_rows(&sources, &lock, "any-power-on").unwrap();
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
    let mut flight = open_rows(&sources, &lock, "chain-any-0011-DF45").unwrap();
    let flight_seed = flight.record(1004).unwrap();
    crate::replay::zebes::assert_checkpoint_holds_the_admitted_picture(&sources.rom, &flight_seed);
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
    use game::production::played::departure::Input;
    use game::production::{SceneFrame, escape_departure::Output};

    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources)?;
    let mut rows = super::super::open_rows(&sources, &lock, "any-power-on")?;
    let mut previous = rows.record(13_311)?;
    let super::shaft::ShaftSeed {
        world: mut shaft,
        content,
    } = super::shaft::seed(&sources.rom, &previous)?;
    let game::VideoState::Platform(video) = shaft.video.as_mut().unwrap() else {
        return Err(crate::replay::data_failure(
            None,
            "shaft uses platform video",
        ));
    };
    let word = 0x5fff;
    let changed = video.memory.vram.as_slice()[word] ^ 1;
    video.memory.vram.as_mut_slice()[word] = changed;
    let mut live = super::shaft::admit_owned(shaft, content, 13_311)?;

    for cut in 13_312..=13_450 {
        let current = rows.successor(cut, &previous)?;
        let input = Input::Shaft {
            work: crate::replay::blackout::work(
                &previous,
                &current,
                crate::replay::blackout::Elevator::Continuing,
            )?,
            station: crate::replay::explosion::timing(&previous, &current)?,
        };
        let saved = live.save().unwrap();
        let mut restored = live.restore_from(&saved).unwrap();
        let output = live.advance(SceneFrame::Departure(&input).into()).unwrap();
        if matches!(output.escape(), Some(Output::Explosion(_))) {
            check_dispatch_owners(&restored, &input, cut)?;
            let replayed = restored
                .advance(SceneFrame::Departure(&input).into())
                .unwrap();
            assert_eq!(
                replayed, output,
                "restored departure publishes the same output"
            );
            assert_eq!(
                restored, live,
                "restored production follows the live departure"
            );
            assert_eq!(live.video().unwrap().memory.vram.as_slice()[word], changed);
            return Ok(());
        }
        previous = current;
    }
    Err(crate::replay::data_failure(
        None,
        "shaft never entered the Station scene",
    ))
}

fn check_dispatch_owners(
    shaft: &game::production::Production,
    input: &game::production::played::departure::Input,
    cut: u64,
) -> Result<(), super::Outcome> {
    use game::production::played::{
        departure::{Input, Scene},
        explosion::Cut,
    };
    use game::production::{SceneContent, SceneFrame};

    let mut world = shaft.world().clone();
    let (Some(game::VideoState::Platform(video)), Some(SceneContent::Escape(content))) =
        (&mut world.video, &shaft.content().scene)
    else {
        return Err(crate::replay::data_failure(Some(cut), "shaft admission"));
    };
    let slot = 0xfe;
    let colour = &mut video.memory.cgram[slot].0;
    *colour ^= 1;
    let expected = *colour;
    let original = world.frame_clock.unwrap();
    let admitted_clock = game::production::played::frame::State {
        finished_frames: original.finished_frames ^ 256,
        random: shared_random::RandomSequence {
            number: shared_random::RandomNumber(original.random.number.0 ^ 1),
        },
        ..original
    };
    world.frame_clock = Some(admitted_clock);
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
    let clock = game::production::played::frame::State {
        finished_frames: admitted_clock
            .finished_frames
            .wrapping_add(u16::from(extra_frames)),
        random,
        ..admitted_clock
    };
    let cartridge = world.cartridge.as_mut().unwrap();
    cartridge.state.cartridge.mark.0[0] ^= 1;
    let saved_cartridge = cartridge.clone();
    let progress = world.progress.as_mut().unwrap();
    progress.inventory.supplies.energy_capacity = types::WholeEnergy::new(399).unwrap();
    let saved_progress = progress.clone();
    let mut live = super::shaft::admit_owned(world, (**content).clone(), cut)?;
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
        assert_eq!(station.model.carried.palette.0[slot].bits(), expected);
        assert_eq!(production.world().frame_clock, Some(clock));
        assert_eq!(
            production.world().progress.as_ref(),
            Some(&saved_progress),
            "station dispatch preserves progress"
        );
        assert_eq!(
            production.world().cartridge.as_deref(),
            Some(saved_cartridge.as_ref()),
            "station dispatch preserves the cartridge"
        );
    }
    assert_eq!(
        live, restored,
        "restored station dispatch matches live production"
    );
    Ok(())
}

pub(super) const BLACKOUT_PUBLICATION_CUT: u64 = 13_313;

pub(super) fn check_native_publication_rollback(
    live: &game::production::Production,
    input: &game::production::played::departure::Input,
    cut: u64,
) -> Result<(), super::Outcome> {
    use game::production::blackout::{Fault, Publication};
    use game::production::played::departure::Input;
    use game::production::{
        Production, ProductionFault, Rules, SceneContent, SceneFrame, Unsupported,
    };

    let Input::Shaft { work, .. } = input else {
        return Err(crate::replay::data_failure(
            Some(cut),
            "shaft publication input",
        ));
    };
    assert_eq!(work.publication, Publication::Publishes);
    let Some(game::VideoState::Platform(video)) = &live.world().video else {
        return Err(crate::replay::data_failure(
            Some(cut),
            "shaft publication video",
        ));
    };
    assert_ne!(
        video.batch.standing_strips,
        game::state::video::StandingStrips::default()
    );
    let Some(SceneContent::Escape(assets)) = &live.content().scene else {
        return Err(crate::replay::data_failure(
            Some(cut),
            "shaft publication content",
        ));
    };
    let mut missing = assets.clone();
    missing.shaft.standing = None;
    let fail = |_| super::Outcome::CheckpointFailure { cut };
    let saved = live.save().map_err(fail)?;
    let mut refused = Production::admit_scene_state(
        live.world().clone(),
        SceneContent::Escape(missing),
        Rules::default(),
    )
    .map_err(|_| super::Outcome::CheckpointFailure { cut })?;
    let before = refused.save().map_err(fail)?;
    let frame = SceneFrame::Departure(input);
    assert_eq!(
        refused.advance(frame.into()).err(),
        Some(ProductionFault::Unsupported(Unsupported::Blackout(
            Fault::StandingPicture,
        ))),
        "late publication at cut {cut}",
    );
    assert!(
        refused.save().map_err(fail)? == before,
        "refused cut {cut} changed checkpoint"
    );
    assert_eq!(
        refused.world(),
        live.world(),
        "refused cut {cut} changed world"
    );

    let mut retried = Production::admit_scene_state(
        refused.world().clone(),
        SceneContent::Escape(assets.clone()),
        Rules::default(),
    )
    .map_err(|_| super::Outcome::CheckpointFailure { cut })?;
    let mut direct = live
        .restore_from(&saved)
        .map_err(|_| super::Outcome::CheckpointFailure { cut })?;
    let wanted = direct.advance(frame.into()).unwrap();
    let retried_output = retried.advance(frame.into()).unwrap();
    assert_eq!(retried_output, wanted, "retried publication at {cut}");
    assert_eq!(retried.world(), direct.world(), "retried world at {cut}");
    let checkpoint = retried.save().map_err(fail)?;
    let resumed = Production::restore(&checkpoint, direct.content().clone(), Rules::default())
        .map_err(|_| super::Outcome::CheckpointFailure { cut })?;
    assert_eq!(
        resumed.world(),
        direct.world(),
        "retried checkpoint at {cut}"
    );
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

#[test]
#[ignore = "pinned record cache and player ROM"]
fn navigation_light_progress_and_look_are_checked_at_both_checkpoint_boundaries() {
    use effects::palette::Unsupported::InvalidPlace;
    use game::production::played::{departure, explosion, zebes};
    use game::production::{AdmissionFault, Production, Rules, SceneContent};
    use types::program::{At, Cursor, Frames, StepIndex};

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
    let show = StepIndex(13);
    let last = Cursor {
        at: At::On(show),
        hold: Frames::of::<4>(),
        counter: None,
    };
    for (mut state, mut content, refused) in [
        (
            station,
            SceneContent::Departure(Box::new(departure)),
            AdmissionFault::Departure(departure::Fault::Station(explosion::Fault::ColourEffect(
                InvalidPlace(1),
            ))),
        ),
        (
            flight,
            SceneContent::Zebes(Box::new(zebes)),
            AdmissionFault::Zebes(zebes::Fault::ColourEffect(InvalidPlace(1))),
        ),
    ] {
        let running = |cursor| {
            render::colour_effects::Place::Running(render::colour_effects::RunningEffect {
                effect: navigation,
                cursor,
            })
        };
        *light_slot(&mut state) = running(last);
        let live = Production::admit_scene_state(state.clone(), content.clone(), Rules::default())
            .unwrap();
        let saved = live.save().unwrap();
        assert_eq!(live.restore_from(&saved).unwrap(), live);
        *light_slot(&mut state) = running(Cursor {
            hold: Frames::of::<5>(),
            ..last
        });
        assert_eq!(
            Production::admit_scene_state(state, content.clone(), Rules::default()),
            Err(refused)
        );

        let effect = light_content(&mut content).get_mut(&navigation).unwrap();
        let mut colours = effect.program().showing(last).unwrap().clone();
        colours[0] = render::Colour::new(colours[0].bits() ^ 1).unwrap();
        effect.replace_colours(show, &colours).unwrap();
        let changed = game::production::Content {
            scene: Some(content),
            ..Default::default()
        };
        assert_eq!(
            Production::restore(&saved, changed, Rules::default()),
            Err(AdmissionFault::ContentChanged)
        );
    }
}

fn light_slot(state: &mut game::State) -> &mut render::colour_effects::Place {
    match &mut state.mode {
        Some(game::ModeState::Escape(escape)) => escape_light_slot(escape),
        _ => panic!("expected departure"),
    }
}

fn escape_light_slot(
    escape: &mut game::production::escape_departure::State,
) -> &mut render::colour_effects::Place {
    use game::production::escape_departure;
    use game::production::played::departure::Scene;

    match escape {
        escape_departure::State::Departure(run) => match &mut run.scene {
            Scene::Station(station) => &mut station.model.places.places[0],
            Scene::Flight(_) => panic!("expected station"),
        },
        escape_departure::State::Zebes(flight) => &mut flight.colours.effects.places[0],
        escape_departure::State::Shaft(_)
        | escape_departure::State::Cinematics(_)
        | escape_departure::State::LandingSite(_) => {
            panic!("expected station or flight")
        }
    }
}

fn light_content(
    content: &mut game::production::SceneContent,
) -> &mut render::colour_effects::EffectContent {
    use game::production::SceneContent;
    if let SceneContent::Departure(departure) = content {
        return &mut departure.station.art.effects;
    }
    let SceneContent::Zebes(flight) = content else {
        panic!("expected the Zebes flight");
    };
    &mut flight.art.effects
}
