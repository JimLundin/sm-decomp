use super::super::tests::{play, rules, state};
use actors::population::stage::Stage;
use actors::shaft::pad::PadAndCover;
use camera::{Ascent, Camera, LeadSetting, Reading, RememberedPosition, Travel, ViewPosition};
use types::{Pair, Parts};

fn restored(camera: Camera, lead: LeadSetting, last_read: Reading) -> Camera {
    Camera::restore(
        ViewPosition(camera.position()),
        RememberedPosition(camera.seen()),
        camera.vertical_fraction(),
        lead,
    )
    .with_reading(last_read)
}

#[test]
fn a_held_frame_reads_her_as_her_motion_last_left_her() {
    let initial = state(Vec::new());
    let last_read = Reading {
        travel: Travel::Backwards,
        ascent: Ascent::Rising,
    };
    let samus = initial.samus.movement.position;
    let station = initial.station;
    let mut state = super::super::State {
        camera: restored(initial.camera, LeadSetting::Ahead, last_read),
        station: crate::production::played::station::State {
            pad_and_cover: PadAndCover::arrival(
                Pair {
                    x: samus.x.pixel(),
                    y: samus.y.pixel(),
                },
                &rules().ceres,
            )
            .pad_and_cover,
            ..station
        },
        ..initial
    };

    let output = play(&mut state, types::button::RIGHT, Stage::Calm).unwrap();
    assert_eq!(output.movement, None, "output.movement must be None");
    assert_eq!(state.camera.last_read(), last_read);
}
