use super::{ControllerButton, Level, ScreenLight, State, power_on_production, set_of};
use crate::production::boot::{CutEnd, Player, Poll, Stop, Timing};

const READ: Timing = Timing {
    work: CutEnd::Finished,
    poll: Poll::Read,
};
const HOLD: Timing = Timing {
    work: CutEnd::Unfinished,
    poll: Poll::Hold,
};

#[test]
fn a_poll_latches_edges_once_and_a_hold_needs_no_sample() {
    let mut game = power_on_production();
    let mut player = Player::new(&mut game);
    let first = set_of([ControllerButton::Start, ControllerButton::A]);
    let second = set_of([ControllerButton::Start, ControllerButton::B]);
    let mut pads = [first, second].into_iter();
    let opening = player.step(HOLD, || pads.next()).unwrap();
    assert!(opening.pad.held.is_empty());
    assert_eq!(pads.len(), 2);
    let read = player.step(READ, || pads.next()).unwrap();
    let sample = read.pad;
    assert_eq!(sample.held, first);
    assert_eq!(sample.pressed, first);
    let Some(State::PowerOn(boot)) = read.game.front_end() else {
        panic!("expected the first logo step")
    };
    assert_eq!(boot.screen, ScreenLight::Lit(Level::new(1).unwrap()));
    assert_eq!(player.step(HOLD, || pads.next()).unwrap().pad, sample);
    assert_eq!(pads.len(), 1);
    let changed = player.step(READ, || pads.next()).unwrap();
    assert_eq!(changed.pad.held, second);
    assert_eq!(changed.pad.pressed, set_of([ControllerButton::B]));
    let saved = changed.game.save().unwrap();
    assert_eq!(
        player.step(READ, || pads.next()).err(),
        Some(Stop::EndOfInput)
    );
    assert_eq!(game.save().unwrap(), saved);
}

#[test]
fn collecting_every_cut_and_discarding_output_stop_on_the_same_upload_request() {
    let mut drawn = power_on_production();
    let mut silent = drawn.clone();
    let mut left = Player::new(&mut drawn);
    let mut right = Player::new(&mut silent);
    let mut events = Vec::new();
    let mut polls = 0;
    let schedule = std::iter::repeat_n(HOLD, 17).chain(std::iter::repeat_n(READ, 150));
    for (index, timing) in schedule.enumerate() {
        let cut = index + 1;
        let input = set_of([ControllerButton::Start]);
        let enabled = left
            .step(timing, || {
                polls += 1;
                Some(input)
            })
            .unwrap();
        let discarded = right.step(timing, || Some(input)).unwrap();
        assert_eq!(enabled.pad, discarded.pad, "pad at {cut}");
        assert_eq!(
            enabled.game.state(),
            discarded.game.state(),
            "state at {cut}"
        );
        assert_eq!(enabled.report, discarded.report, "events at {cut}");
        events.push((cut, enabled.report));
    }
    assert_eq!(events.len(), 167);
    assert_eq!(polls, 150);
    for player in [&mut left, &mut right] {
        let stopped = player.step(READ, || panic!("unsupported cut polled the controller"));
        assert_eq!(stopped.err(), Some(Stop::SoundDriverUpload));
    }
    assert_eq!(drawn, silent);
    let Some(State::PowerOn(boot)) = drawn.front_end() else {
        panic!("expected the sound load")
    };
    assert_eq!(boot.position, super::SOUND_LOADING);
    assert_eq!(boot.frames, super::FinishedFrames(150));
}
