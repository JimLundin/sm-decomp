use super::{Fault, Journey, Stage, State, WorkStart};
use crate::production::flight_admission::Cut;
use flow::modes::{MusicLoadTiming, OpeningMusicState};
use render::budget;
use render::light::ScreenLight;
use render::plane::{PlaneAngle, PlaneZoom};
use render::sprite::{SpriteColourRow, SpriteFigure};
use scenes::flight::state::{
    Keystroke, RushSpeed, Scene, SceneSetup, SceneTurn, SpriteColourRows, SpriteLooks, WholePlace,
};
use scenes::flight::{Flight, Rules};
use scenes::menu::FrameEnd;
use sound::{MusicAdmission, MusicChange, MusicPasses, MusicRequest, MusicSet, MusicTrack};
use types::Pair;
use types::program::{Frames, Program, Step};

const AT: WholePlace = Pair { x: 0, y: 0 };

fn scene() -> Scene {
    Scene {
        origin: AT,
        setup: SceneSetup {
            angle: PlaneAngle(0x20),
            zoom: PlaneZoom::new(48).unwrap(),
            plane: AT,
            stars: AT,
            speed: RushSpeed(0),
        },
        turn: SceneTurn {
            angle: PlaneAngle(0),
            plane: AT,
            sprites: enum_map::EnumMap::default(),
            vortex: None,
        },
        label: Program(Vec::from([
            Step::Show {
                shows: Keystroke::Pause,
                hold: Frames::ONE,
            },
            Step::End,
        ])),
        vortex: Program(Vec::from([Step::End])),
        looks: SpriteLooks {
            rushing_stars: SpriteFigure::EMPTY,
            drifting: enum_map::EnumMap::from_fn(|_| SpriteFigure::EMPTY),
            vortex: enum_map::EnumMap::from_fn(|_| SpriteFigure::EMPTY),
        },
        colours: SpriteColourRows {
            rushing_stars: SpriteColourRow::FIRST,
            drifting: enum_map::EnumMap::from_fn(|_| SpriteColourRow::FIRST),
            vortex: SpriteColourRow::FIRST,
        },
    }
}

fn authored_flight() -> Flight {
    Flight {
        scene: scene(),
        rules: Rules::REFERENCE,
        sprite_budget: budget::Rules::REFERENCE,
    }
}

fn cut(end: FrameEnd) -> Cut {
    Cut {
        work: Some(WorkStart),
        end,
        load: MusicLoadTiming::MayReturn,
    }
}

fn finished() -> Cut {
    cut(FrameEnd::OneFinished(types::Set::default()))
}

#[test]
fn the_setup_reports_music_requests_in_order() {
    let mut frame = crate::production::played::tests::clock();
    let mut journey = Journey::start();
    let scene = authored_flight();
    let bank = data::assets::music::bank().unwrap();
    let mut opening = OpeningMusicState::POWER_ON;
    let mut step = |end| {
        journey
            .step((&mut frame, &mut opening), end, (&scene, &bank))
            .unwrap()
            .scene
    };
    assert_eq!(step(cut(FrameEnd::NoneFinished)), None);
    let report = step(finished()).unwrap();
    assert_eq!(
        report.music,
        [
            MusicRequest {
                change: MusicChange::Set(MusicSet::CERES),
                delay: MusicPasses::MINIMUM,
                admission: MusicAdmission::DropAtSeven,
            },
            MusicRequest {
                change: MusicChange::Track(MusicTrack::STATION_THEME),
                delay: MusicPasses::of::<14>(),
                admission: MusicAdmission::KeepAtSeven,
            },
        ]
    );
    assert_eq!(step(cut(FrameEnd::NoneFinished)), None);
    let finished_report = step(finished()).unwrap();
    assert_eq!(finished_report.music, []);
}

#[test]
fn a_lagged_frame_opens_the_pass_without_advancing_the_flight() {
    let mut frame = crate::production::played::tests::clock();
    let mut journey = Journey::start();
    let mut opening = OpeningMusicState::POWER_ON;
    let bank = data::assets::music::bank().unwrap();
    let report = journey.step(
        (&mut frame, &mut opening),
        cut(FrameEnd::NoneFinished),
        (&authored_flight(), &bank),
    );
    assert_eq!(report.unwrap().scene, None);
    assert_eq!(journey.stage, Stage::Flight(State::begins()));
    assert_eq!(opening.pass(), flow::modes::OpeningMusicPass::Open);
}

#[test]
fn the_flight_plays_to_its_end_and_then_hands_on() {
    let mut frame = crate::production::played::tests::clock();
    let mut journey = Journey::start();
    let scene = authored_flight();
    let bank = data::assets::music::bank().unwrap();
    let mut opening = OpeningMusicState::POWER_ON;
    let mut step =
        |current: &mut Journey, end| current.step((&mut frame, &mut opening), end, (&scene, &bank));
    let mut frames = 0;
    let brightness = loop {
        let report = step(&mut journey, finished()).unwrap().scene.unwrap();
        frames += 1;
        assert!(frames < 1000, "the flight ends");
        if report.arrived() {
            break report.brightness;
        }
    };
    assert_eq!(brightness, ScreenLight::BLACK);
    assert_eq!(
        step(&mut journey, cut(FrameEnd::NoneFinished))
            .unwrap()
            .scene,
        None
    );
    assert_eq!(
        journey.stage,
        Stage::Arrival(ScreenLight::BLACK),
        "the lagged handoff hands on the dark screen"
    );

    let waiting = journey;
    assert_eq!(step(&mut journey, finished()), Err(Fault::RoomBegun));
    assert_eq!(journey, waiting);
}

#[test]
fn pending_arrival_restores_and_refuses_different_admitted_inputs() -> Result<(), String> {
    use crate::exact::save_files::Format;
    use crate::production::{
        AdmissionFault, Production, ProductionContent, ProductionRules, SceneContent, SceneFrame,
        SceneOutputs, System, flight_admission,
    };

    let initial = crate::production::played::tests::state(Vec::new());
    let art = scene();
    let format = Format::test_format();
    let rules = flight_admission::Rules::REFERENCE;
    let owners = flight_admission::Continuation {
        journey: Journey::start(),
        opening: OpeningMusicState::POWER_ON,
        goal: flight_admission::RoomGoal::Fresh,
        arrival: flight_admission::ArrivalCarry {
            play_time: initial.play_time,
            language: types::options::Language::English,
            health: initial.health,
            quake: initial.quake,
            enemy_staging: Some(crate::production::played::room_video::EnemyStaging::Cleared),
        },
    };
    let clock = crate::production::played::tests::clock();
    let arrival = owners.arrival;
    let admit = |candidate_art, candidate_rules| {
        Production::seed_flight(
            owners.clone(),
            clock,
            std::sync::Arc::new(flight_admission::CheckpointContent::new(
                candidate_art,
                format.clone(),
                candidate_rules,
                data::assets::music::bank().unwrap().into(),
            )),
        )
        .unwrap()
    };
    let mut live = admit(art.clone(), rules);
    for _ in 0..1000 {
        let report = live.advance_flight(finished()).unwrap().scene.unwrap();
        if report.arrived() {
            break;
        }
    }
    assert!(live.flight().unwrap().journey.pending_arrival().is_some());
    let saved = live.save().unwrap();
    assert_eq!(live.restore_from(&saved).unwrap(), live);

    let base_art = art.clone();
    let origin = Pair {
        x: 1,
        y: base_art.origin.y,
    };
    let different_art = Scene { origin, ..base_art };
    assert_eq!(
        admit(different_art, rules).restore_from(&saved),
        Err(AdmissionFault::ContentChanged)
    );
    let rhythm = render::light::FadeCount::constant::<2>();
    let different_rules = flight_admission::Rules {
        scene: Rules { rhythm },
        ..rules
    };
    assert_eq!(
        admit(art.clone(), different_rules).restore_from(&saved),
        Err(AdmissionFault::RulesChanged)
    );
    let mut unselected = saved.clone();
    unselected.selection.remove(System::Scene);
    assert_eq!(
        live.restore_from(&unselected),
        Err(AdmissionFault::WrongScope)
    );

    let content = ProductionContent {
        scene: Some(SceneContent::CeresFlight(std::sync::Arc::new(
            flight_admission::CheckpointContent::new(
                art,
                format,
                rules,
                data::assets::music::bank().unwrap().into(),
            ),
        ))),
        ..ProductionContent::default()
    };
    let production_rules = ProductionRules {
        ceres_flight: Some(rules),
        ..ProductionRules::default()
    };
    let mut restored = Production::restore(&saved, content, production_rules).unwrap();
    let input = SceneFrame::CeresFlight(cut(FrameEnd::NoneFinished));
    assert!(matches!(
        restored.advance(input.into()).unwrap().scene,
        Some(SceneOutputs::CeresFlight(report)) if report.scene.is_none()
            && matches!(report.music.events.as_slice(), [flow::modes::OpeningEvent::Admitted(_)])
    ));
    let Some(crate::ModeState::CeresFlight(state)) = &restored.state().mode else {
        return Err("restored flight owner".into());
    };
    assert_eq!(state.arrival, arrival);
    assert_eq!(state.journey.stage, Stage::Arrival(ScreenLight::BLACK));
    Ok(())
}
