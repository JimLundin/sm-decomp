use super::{Fault, FrameEnd, Journey, Stage, State, played};
use screens_flight::flight::{
    Keystroke, MusicRequest, RushSpeed, Scene, SceneSetup, SceneTurn, SpriteLooks, TuneDelay,
    WholePlace,
};
use screens_flight::{MusicQueue, Rules};
use types::brightness::Brightness;
use types::program::{Frames, Program, Step};
use types::{
    Pair,
    plane::{PlaneAngle, PlaneZoom},
};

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
        label: Program(vec![
            Step::Show {
                shows: Keystroke::Pause,
                hold: Frames::ONE,
            },
            Step::End,
        ]),
        vortex: Program(vec![Step::End]),
        looks: SpriteLooks {
            rushing_stars: screens_flight::flight::Look::default(),
            drifting: enum_map::EnumMap::default(),
            vortex: enum_map::EnumMap::default(),
        },
    }
}

const CLEAR: FrameEnd = FrameEnd::Finished(MusicQueue::Clear);

#[test]
fn the_setup_reports_music_requests_in_order() {
    let frame = crate::production::played::tests::state(Vec::new()).frame;
    let mut journey = Journey::start(frame);
    let scene = scene();
    let mut step = |end| journey.step(true, end, &scene, Rules::REFERENCE).unwrap();
    assert_eq!(step(FrameEnd::Lagged), None);
    let report = step(CLEAR).unwrap();
    assert_eq!(
        report.music,
        [
            MusicRequest::LoadCeresFlightTune(TuneDelay(8)),
            MusicRequest::PlayCeresFlightTune(TuneDelay(14)),
        ]
    );
    assert_eq!(step(FrameEnd::Lagged), None);
    let report = step(CLEAR).unwrap();
    assert_eq!(report.music, []);
}

#[test]
fn a_lagged_frame_changes_nothing() {
    let mut state = State::begins();
    assert_eq!(
        played(&mut state, FrameEnd::Lagged, &scene(), Rules::REFERENCE),
        None
    );
    assert_eq!(state, State::begins());
}

#[test]
fn the_flight_plays_to_its_end_and_then_hands_on() {
    let frame = crate::production::played::tests::state(Vec::new()).frame;
    let mut journey = Journey::start(frame);
    let scene = scene();
    let step = |journey: &mut Journey, end| journey.step(true, end, &scene, Rules::REFERENCE);
    let mut frames = 0;
    let brightness = loop {
        let report = step(&mut journey, CLEAR).unwrap().unwrap();
        frames += 1;
        assert!(frames < 1000, "the flight ends");
        if report.done {
            break report.brightness;
        }
    };
    assert_eq!(brightness, Brightness::DARK);
    assert_eq!(step(&mut journey, FrameEnd::Lagged), Ok(None));
    assert_eq!(
        journey.stage,
        Stage::Arrival(types::light::ScreenLight::BLACK),
        "the lagged handoff hands on the dark screen"
    );

    let waiting = journey;
    assert_eq!(step(&mut journey, CLEAR), Err(Fault::RoomBegun));
    assert_eq!(journey, waiting);
}
