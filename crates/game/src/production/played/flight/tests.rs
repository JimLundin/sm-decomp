use super::{Fault, FlightWork, Journey, Stage, State, WorkStart};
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
            drifting: enum_map::EnumMap::from_array(std::array::repeat(SpriteFigure::EMPTY)),
            vortex: enum_map::EnumMap::from_array(std::array::repeat(SpriteFigure::EMPTY)),
        },
        colours: SpriteColourRows {
            rushing_stars: SpriteColourRow::FIRST,
            drifting: enum_map::EnumMap::from_array(std::array::repeat(SpriteColourRow::FIRST)),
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

fn setup_requests() -> [MusicRequest; 2] {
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
            .step(
                FlightWork {
                    clock: &mut frame,
                    opening: &mut opening,
                    scene: &scene,
                    bank: &bank,
                },
                end,
            )
            .unwrap()
            .scene
    };
    assert_eq!(step(cut(FrameEnd::NoneFinished)), None);
    let report = step(finished()).unwrap();
    assert_eq!(report.music, setup_requests());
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
        FlightWork {
            clock: &mut frame,
            opening: &mut opening,
            scene: &authored_flight(),
            bank: &bank,
        },
        cut(FrameEnd::NoneFinished),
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
    let mut step = |current: &mut Journey, end| {
        current.step(
            FlightWork {
                clock: &mut frame,
                opening: &mut opening,
                scene: &scene,
                bank: &bank,
            },
            end,
        )
    };
    let brightness = (1..1000)
        .map(|_| step(&mut journey, finished()).unwrap().scene.unwrap())
        .find(scenes::flight::FlightReport::has_arrived)
        .expect("the flight ends")
        .brightness;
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

fn waiting_owners() -> crate::production::flight_admission::Continuation<OpeningMusicState> {
    use crate::production::flight_admission;
    let initial = crate::production::played::tests::state(Vec::new());
    flight_admission::Continuation {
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
    }
}

fn checkpoint_content(
    art: Scene,
    rules: crate::production::flight_admission::Rules,
) -> std::sync::Arc<crate::production::flight_admission::CheckpointContent> {
    std::sync::Arc::new(crate::production::flight_admission::CheckpointContent::new(
        art,
        crate::exact::save_files::Format::test_format(),
        rules,
        data::assets::music::bank().unwrap().into(),
    ))
}

fn admit(
    art: Scene,
    rules: crate::production::flight_admission::Rules,
) -> crate::production::Production {
    crate::production::Production::seed_flight(
        waiting_owners(),
        crate::production::played::tests::clock(),
        checkpoint_content(art, rules),
    )
    .unwrap()
}

fn restored_production(
    saved: &crate::production::SavedProduction,
    art: Scene,
    rules: crate::production::flight_admission::Rules,
) -> crate::production::Production {
    use crate::production::{ProductionContent, ProductionRules, SceneContent};
    let content = ProductionContent {
        scene: Some(SceneContent::CeresFlight(checkpoint_content(art, rules))),
        ..ProductionContent::default()
    };
    let production_rules = ProductionRules {
        ceres_flight: Some(rules),
        ..ProductionRules::default()
    };
    crate::production::Production::restore(saved, content, production_rules).unwrap()
}

fn refuses_changed_inputs(
    saved: &crate::production::SavedProduction,
    art: &Scene,
    rules: crate::production::flight_admission::Rules,
) {
    use crate::production::AdmissionFault;
    let base_art = art.clone();
    let origin = Pair {
        x: 1,
        y: base_art.origin.y,
    };
    let different_art = Scene { origin, ..base_art };
    assert_eq!(
        admit(different_art, rules).restore_from(saved),
        Err(AdmissionFault::ContentChanged)
    );
    let rhythm = render::light::FadeCount::constant::<2>();
    let different_rules = crate::production::flight_admission::Rules {
        scene: Rules { rhythm },
        ..rules
    };
    assert_eq!(
        admit(art.clone(), different_rules).restore_from(saved),
        Err(AdmissionFault::RulesChanged)
    );
}

#[test]
fn pending_arrival_restores_and_refuses_different_admitted_inputs() {
    use crate::production::{AdmissionFault, SceneFrame, SceneOutputs, System, flight_admission};
    let art = scene();
    let rules = flight_admission::Rules::REFERENCE;
    let arrival = waiting_owners().arrival;
    let mut live = admit(art.clone(), rules);
    let _ = (0..1000)
        .map(|_| live.advance_flight(finished()).unwrap().scene.unwrap())
        .find(scenes::flight::FlightReport::has_arrived);
    assert_ne!(live.flight().unwrap().journey.pending_arrival(), None);
    let saved = live.save().unwrap();
    assert_eq!(live.restore_from(&saved).unwrap(), live);

    refuses_changed_inputs(&saved, &art, rules);
    let mut unselected = saved.clone();
    unselected.selection.remove(System::Scene);
    assert_eq!(
        live.restore_from(&unselected),
        Err(AdmissionFault::WrongScope)
    );

    let mut restored = restored_production(&saved, art, rules);
    let input = SceneFrame::CeresFlight(cut(FrameEnd::NoneFinished));
    assert!(matches!(
        restored.advance(input.into()).unwrap().scene,
        Some(SceneOutputs::CeresFlight(report)) if report.scene.is_none()
            && matches!(report.music.events.as_slice(), [flow::modes::OpeningEvent::Admitted(_)])
    ));
    let state = restored.flight().expect("restored flight owner");
    assert_eq!(state.arrival, arrival);
    assert_eq!(state.journey.stage, Stage::Arrival(ScreenLight::BLACK));
}
