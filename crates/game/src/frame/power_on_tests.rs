use super::{Fault, FlightWork, Run, Stage};
use crate::exact::save_files::Format;
use crate::production::played::flight::tests::{CLEAR, scene};
use crate::production::played::flight::{self, FrameEnd, Journey};
use crate::production::played::front_end::Cartridge;
use crate::state::video::Video;
use ::save_files::BatteryImage;
use render::budget;
use scenes::flight::Rules;

fn work(end: FrameEnd, scene: &scenes::flight::state::Scene) -> FlightWork<'_> {
    FlightWork {
        begun: true,
        end,
        scene,
        rules: Rules::REFERENCE,
        sprite_budget: budget::Rules::REFERENCE,
    }
}

#[test]
fn a_run_in_flight_plays_the_journey_and_publishes_each_frame_it_draws() {
    let format = Format::test_format();
    let scene = scene();
    let frame = crate::production::played::tests::state(Vec::new()).frame;
    let mut journey = Journey::start(frame);
    let mut video = Box::<Video>::default();
    let mut run = Run::in_flight(journey, Box::default());
    let mut frames = 0;
    while matches!(journey.stage, flight::Stage::Flight(_)) {
        let end = if frames % 3 == 0 {
            FrameEnd::Lagged
        } else {
            CLEAR
        };
        let alone = journey
            .step(
                true,
                &end,
                &scene,
                Rules::REFERENCE,
                budget::Rules::REFERENCE,
            )
            .unwrap();
        if let Some(report) = &alone {
            flight::publish(&mut video, report).unwrap();
        }
        assert_eq!(run.step_flight(&format, &work(end, &scene)), Ok(alone));
        frames += 1;
        assert!(frames < 2000, "the flight ends");
    }
    assert_eq!(run, Run::in_flight(journey, video));
    assert_eq!(
        run.step_flight(&format, &work(CLEAR, &scene)),
        Err(Fault::Flight(flight::Fault::RoomBegun))
    );
}

#[test]
fn a_run_at_power_on_refuses_a_frame_of_the_flight() {
    let format = Format::test_format();
    let cartridge = Cartridge::power_on(&format, &BatteryImage::zeroed());
    let mut run = Run::at_power_on(cartridge, Box::default());
    let before = run.clone();
    assert!(matches!(run.stage, Stage::Screens { .. }));
    assert_eq!(
        run.step_flight(&format, &work(CLEAR, &scene())),
        Err(Fault::OtherStage)
    );
    assert_eq!(run, before);
}
