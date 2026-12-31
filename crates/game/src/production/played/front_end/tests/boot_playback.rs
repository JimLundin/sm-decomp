use super::{ControllerButton, Level, ScreenLight, State, power_on_production, set_of};
use crate::production::boot::{CutEnd, Player, Poll, Stop, Stopped, Timing};

const READ: Timing = Timing {
    work: CutEnd::Finished,
    poll: Poll::Read,
};
const HOLD: Timing = Timing {
    work: CutEnd::Unfinished,
    poll: Poll::Hold,
};

#[test]
fn the_app_loop_uses_the_movie_frame_at_each_poll_and_preserves_state_on_eof() {
    let mut game = power_on_production();
    let a = set_of([ControllerButton::Start, ControllerButton::A]);
    let b = set_of([ControllerButton::Start, ControllerButton::B]);
    let mut polls = Vec::new();
    let mut seen = Vec::new();
    let mut last = None;
    let stopped = Player::new(&mut game).play(
        [HOLD, READ, HOLD, READ, READ].into_iter().map(Some),
        |cut| {
            polls.push(cut);
            match cut {
                2 => Ok(a),
                4 => Ok(b),
                _ => Err(Stop::EndOfInput),
            }
        },
        |cut, frame| {
            seen.push((cut, frame.pad));
            last = Some(frame.game.save().unwrap());
        },
    );
    assert_eq!(polls, [2, 4, 5]);
    assert_eq!(seen.len(), 4);
    assert_eq!(seen[0].1.held, set_of([]));
    assert_eq!(seen[1].1.pressed, a);
    assert_eq!(seen[2], (3, seen[1].1));
    assert_eq!(seen[3].1.held, b);
    assert_eq!(seen[3].1.pressed, set_of([ControllerButton::B]));
    assert_eq!(
        stopped,
        Err(Stopped {
            held: 4,
            reason: Stop::EndOfInput
        })
    );
    assert_eq!(Some(game.save().unwrap()), last);
}

fn schedule() -> impl Iterator<Item = Option<Timing>> {
    std::iter::repeat_n(HOLD, 17)
        .chain(std::iter::repeat_n(READ, 151))
        .map(Some)
}

#[test]
fn collecting_and_discarding_stop_on_the_same_upload_request() {
    let mut drawn = power_on_production();
    let mut silent = drawn.clone();
    let mut events = Vec::new();
    let mut polls = Vec::new();
    let input = set_of([ControllerButton::Start]);
    let shown = Player::new(&mut drawn).play(
        schedule(),
        |cut| {
            polls.push(cut);
            Ok(input)
        },
        |cut, frame| events.push((cut, frame.pad, frame.report, frame.game.state().clone())),
    );
    let mut expected = events.iter();
    let quiet = Player::new(&mut silent).play(
        schedule(),
        |_| Ok(input),
        |cut, frame| {
            let (when, pad, report, state) = expected.next().unwrap();
            assert_eq!(cut, *when);
            assert_eq!(frame.pad, *pad, "pad at {cut}");
            assert_eq!(frame.game.state(), state, "state at {cut}");
            assert_eq!(&frame.report, report, "events at {cut}");
        },
    );
    assert_eq!(events.len(), 167);
    assert_eq!(expected.len(), 0);
    assert_eq!(polls, (18..=167).collect::<Vec<_>>());
    assert_eq!(
        shown,
        Err(Stopped {
            held: 167,
            reason: Stop::SoundDriverUpload
        })
    );
    assert_eq!(quiet, shown);
    assert_eq!(drawn, silent);
}

#[test]
fn dropping_every_picture_matches_the_collecting_run() {
    let mut drawn = power_on_production();
    let mut silent = drawn.clone();
    let mut light = Vec::new();
    let sample = |_| Ok(set_of([]));
    let shown = Player::new(&mut drawn).play(schedule(), sample, |cut, frame| {
        let Some(State::PowerOn(boot)) = frame.game.front_end() else {
            panic!("expected power on")
        };
        light.push((cut, boot.screen));
    });
    let quiet = Player::new(&mut silent).play(schedule(), sample, |_, _| {});
    assert_eq!(light[17], (18, ScreenLight::Lit(Level::new(1).unwrap())));
    assert_eq!(light.len(), 167);
    assert_eq!(quiet, shown);
    assert_eq!(drawn, silent);
}

#[test]
fn resuming_a_schedule_keeps_the_next_poll_and_last_held_buttons() {
    let mut game = power_on_production();
    let mut player = Player::new(&mut game);
    let a = set_of([ControllerButton::A]);
    assert_eq!(
        player.play(std::iter::once(Some(READ)), |_| Ok(a), |_, _| {}),
        Ok(1)
    );
    let resumed = player.play(
        [Some(HOLD), Some(READ)].into_iter(),
        |cut| {
            assert_eq!(cut, 3);
            Ok(a)
        },
        |cut, frame| {
            if cut == 3 {
                assert_eq!(frame.pad.pressed, set_of([]));
            }
        },
    );
    assert_eq!(resumed, Ok(3));
}
