use super::{Fault, FrameEnd, Journey, Stage, State, arrival, played};
use screens_flight::{MusicQueue, Rules};
use std::num::NonZeroU16;
use types::brightness::Brightness;
use types::flight::{
    Angle, FlightStage, Keystroke, LabelStep, MusicRequest, RushSpeed, Scene, SceneSetup,
    SceneTurn, SpriteLooks, TuneDelay, Zoom,
};
use types::{Pair, flight::WholePlace};

const AT: WholePlace = Pair { x: 0, y: 0 };

fn scene() -> Scene {
    Scene {
        setup: SceneSetup {
            angle: Angle(0x20),
            zoom: Zoom::new(48).unwrap(),
            plane: AT,
            stars: AT,
            speed: RushSpeed(0),
        },
        turn: SceneTurn {
            angle: Angle(0),
            plane: AT,
            sprites: enum_map::EnumMap::default(),
            vortex: None,
        },
        label: vec![LabelStep {
            keystroke: Keystroke::Pause,
            hold: NonZeroU16::MIN,
        }],
        looks: SpriteLooks {
            rushing_stars: types::flight::Look::default(),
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
    let Stage::Flight(flight) = &mut journey.stage else {
        panic!("the journey starts in flight");
    };
    let mut frames = 0;
    while flight.stage != FlightStage::Done {
        assert!(played(flight, CLEAR, &scene, Rules::REFERENCE).is_some());
        frames += 1;
        assert!(frames < 1000, "the flight ends");
    }
    assert_eq!(flight.brightness, Brightness::DARK);
    let step = |journey: &mut Journey, end| journey.step(true, end, &scene, Rules::REFERENCE);
    assert_eq!(step(&mut journey, FrameEnd::Lagged), Ok(None));
    let Stage::Arrival(arrival) = journey.stage else {
        panic!("the lagged handoff starts the arrival");
    };
    assert!(arrival.preparing());
    assert_eq!(arrival.preparation, arrival::Begun::Not);

    let waiting = journey;
    assert_eq!(step(&mut journey, CLEAR), Err(Fault::RoomBegun));
    assert_eq!(journey, waiting);
}
