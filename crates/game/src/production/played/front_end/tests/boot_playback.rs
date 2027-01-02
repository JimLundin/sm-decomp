use super::{
    ControllerButton, Level, OpeningMusicState, ScreenLight, Set, power_on, power_on_production,
    set_of,
};
use crate::production::boot::{CutEnd, Frame, Player, Poll, Stop, Stopped, Timing};
use crate::production::played::front_end::FrameReport;
use player::controls::ControllerSample;

const READ: Timing = Timing {
    work: CutEnd::Finished,
    poll: Poll::Read,
};
const HOLD: Timing = Timing {
    work: CutEnd::Unfinished,
    poll: Poll::Hold,
};

struct Seen {
    cut: usize,
    pad: ControllerSample,
    report: FrameReport,
    state: crate::production::front_end_admission::scope::Snapshot<OpeningMusicState>,
}

impl Seen {
    fn at(cut: usize, frame: Frame<'_>) -> Self {
        Self {
            cut,
            pad: frame.pad,
            report: frame.report,
            state: frame.game.opening().unwrap().snapshot.clone(),
        }
    }

    fn check(&self, cut: usize, frame: &Frame<'_>) {
        assert_eq!(cut, self.cut);
        assert_eq!(frame.pad, self.pad, "pad at {cut}");
        assert_eq!(
            &frame.game.opening().unwrap().snapshot,
            &self.state,
            "state at {cut}"
        );
        assert_eq!(frame.report, self.report, "events at {cut}");
    }
}

#[derive(Default)]
struct Trace {
    polls: Vec<usize>,
    frames: Vec<Seen>,
}

fn poll(
    polls: &mut Vec<usize>,
    cut: usize,
    input: Option<Set<ControllerButton>>,
) -> Result<Set<ControllerButton>, Stop> {
    polls.push(cut);
    input.ok_or(Stop::EndOfInput)
}

fn save_frame(
    frames: &mut Vec<Seen>,
    cut: usize,
    frame: Frame<'_>,
) -> crate::production::SavedProduction {
    let saved = frame.game.save().unwrap();
    frames.push(Seen::at(cut, frame));
    saved
}

#[test]
fn the_app_loop_uses_the_movie_frame_at_each_poll_and_preserves_state_on_eof() {
    let mut game = power_on_production();
    let a = set_of([ControllerButton::Start, ControllerButton::A]);
    let b = set_of([ControllerButton::Start, ControllerButton::B]);
    let mut trace = Trace::default();
    let mut last = None;
    let stopped = Player::new(&mut game).play(
        [HOLD, READ, HOLD, READ, READ].into_iter().map(Some),
        |cut| {
            poll(
                &mut trace.polls,
                cut,
                match cut {
                    2 => Some(a),
                    4 => Some(b),
                    _ => None,
                },
            )
        },
        |cut, frame| last = Some(save_frame(&mut trace.frames, cut, frame)),
    );
    assert_eq!(trace.polls, [2, 4, 5]);
    assert_eq!(trace.frames.len(), 4);
    let [first, second, third, fourth] = trace.frames.first_chunk().unwrap();
    assert_eq!(first.pad.held, set_of([]));
    assert_eq!(second.pad.pressed, a);
    assert_eq!(third.cut, 3);
    assert_eq!(third.pad, second.pad);
    assert_eq!(fourth.pad.held, b);
    assert_eq!(fourth.pad.pressed, set_of([ControllerButton::B]));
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
    let mut trace = Trace::default();
    let input = set_of([ControllerButton::Start]);
    let shown = Player::new(&mut drawn).play(
        schedule(),
        |cut| poll(&mut trace.polls, cut, Some(input)),
        |cut, frame| trace.frames.push(Seen::at(cut, frame)),
    );
    let mut expected = trace.frames.iter();
    let quiet = Player::new(&mut silent).play(
        schedule(),
        |_| Ok(input),
        |cut, frame| expected.next().unwrap().check(cut, &frame),
    );
    assert_eq!(trace.frames.len(), 167);
    assert_eq!(expected.len(), 0);
    assert_eq!(trace.polls, (18..=167).collect::<Vec<_>>());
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

#[derive(Default)]
struct Light {
    count: usize,
    eighteenth: Option<ScreenLight>,
}

impl Light {
    fn observe(&mut self, cut: usize, frame: &Frame<'_>) {
        let boot = power_on(frame.game.front_end().unwrap());
        self.count = self.count.strict_add(1);
        if self.count == 18 {
            assert_eq!(cut, 18);
            self.eighteenth = Some(boot.screen);
        }
    }
}

#[test]
fn dropping_every_picture_matches_the_collecting_run() {
    let mut drawn = power_on_production();
    let mut silent = drawn.clone();
    let mut light = Light::default();
    let shown = Player::new(&mut drawn).play(
        schedule(),
        |_| Ok(set_of([])),
        |cut, frame| light.observe(cut, &frame),
    );
    let quiet = Player::new(&mut silent).play(schedule(), |_| Ok(set_of([])), |_, _| {});
    assert_eq!(
        light.eighteenth,
        Some(ScreenLight::Lit(Level::new(1).unwrap()))
    );
    assert_eq!(light.count, 167);
    assert_eq!(quiet, shown);
    assert_eq!(drawn, silent);
}

fn resumed_input(cut: usize) -> Set<ControllerButton> {
    assert_eq!(cut, 3);
    set_of([ControllerButton::A])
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
        |cut| Ok(resumed_input(cut)),
        |cut, frame| {
            if cut == 3 {
                assert_eq!(frame.pad.pressed, set_of([]));
            }
        },
    );
    assert_eq!(resumed, Ok(3));
}

#[test]
fn opening_refuses_room_bytes_with_its_own_identity_and_resumes() {
    use crate::production::played::tests::{content, ordinary_clock_snapshot, rules};
    use crate::production::{AdmissionFault, Production, RoomAdmission, SavedProduction};
    let room = RoomAdmission::new(content(), rules())
        .unwrap()
        .admit(ordinary_clock_snapshot())
        .unwrap();
    let mut live = power_on_production();
    let before = live.save().unwrap();
    let foreign = SavedProduction {
        state: room.save().unwrap().state,
        ..before.clone()
    };
    assert_eq!(live.independent(), None);
    let refused = live.restore_from(&foreign);
    let reason = canonical::from_bytes::<
        crate::production::front_end_admission::scope::Snapshot<flow::modes::SavedOpeningMusic>,
    >(&foreign.state)
    .unwrap_err();
    assert_eq!(refused, Err(AdmissionFault::Checkpoint(reason)));
    assert_eq!(
        refused,
        Production::restore(
            &foreign,
            live.checkpoint_content(),
            live.full_context().rules
        )
    );
    assert_eq!(live.save().unwrap(), before);
    let mut resumed = live.restore_from(&before).unwrap();
    let step = |run: &mut Production| {
        Player::new(run)
            .step(Some(READ), || Ok(set_of([])))
            .unwrap()
            .report
    };
    assert_eq!(step(&mut live), step(&mut resumed));
    assert_eq!(live.save().unwrap(), resumed.save().unwrap());
}
