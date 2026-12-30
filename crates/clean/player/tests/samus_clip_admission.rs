#![cfg(test)]

use enum_map::EnumMap;
use player::State;
use player::appearance::{
    Appearance, AppearanceProgram, BoostStage, Branch, Clip, ClipMarks, ClipProgress, ClipRefusal,
    Control, Figure, Frames, Hold, MountedFrame, Pace, Paces, Step,
};
use player::pose::{Action, Aim, Body, Gun, LandedFrom, Legs, Pose, Sprite};
use types::program::{self, Program, StepIndex, Times};
use types::{Facing, Position, WholeEnergy};

const BASE_POSE: Pose = Pose {
    body: Body::Upright,
    action: Action::Falling,
    facing: Facing::Left,
    aim: Aim::Forward,
    gun: Gun::Stowed,
    legs: Legs::Together,
};

const BASE: Figure = Figure {
    pose: BASE_POSE,
    sprite: Sprite::Plain,
};

fn figure(body: Body, action: Action, aim: Aim) -> Figure {
    Figure {
        pose: Pose {
            body,
            action,
            aim,
            ..BASE_POSE
        },
        ..BASE
    }
}

fn hold() -> Hold {
    Hold::new(4).unwrap()
}

fn show() -> program::Step<AppearanceProgram> {
    AppearanceProgram::show(hold(), None)
}

const AGAIN: program::Step<AppearanceProgram> = program::Step::Family(Control::Again(Step::FIRST));

fn clip(rows: &[program::Step<AppearanceProgram>]) -> Clip {
    Clip::new(Program(rows.to_vec()), ClipMarks::default())
}

fn paces(rows: usize) -> Paces {
    let pace = Pace(std::iter::repeat_n(hold(), rows).collect());
    Paces {
        plain: pace.clone(),
        boosted: EnumMap::from_array(BoostStage::ALL.map(|_| pace.clone())),
    }
}

#[test]
fn row_count_and_starting_positions_follow_the_figure() {
    let paces = paces(0);
    let short = clip(&[show(), AGAIN]);
    let two_shows = clip(&[show(), show(), AGAIN]);
    assert_eq!(short.admission(BASE, &paces), Ok(()));
    for (body, action, aim) in [
        (Body::Upright, Action::Spinning, Aim::Forward),
        (Body::Upright, Action::Still, Aim::Up),
        (Body::Upright, Action::Landing(LandedFrom::Spin), Aim::Up),
        (Body::Upright, Action::Jumping, Aim::Up),
        (Body::Crouched, Action::Still, Aim::Up),
    ] {
        let figure = figure(body, action, aim);
        assert_eq!(
            short.admission(figure, &paces),
            Err(ClipRefusal::Start(Step::SECOND)),
            "{figure:?}"
        );
        assert_eq!(two_shows.admission(figure, &paces), Ok(()), "{figure:?}");
    }
}

#[test]
fn a_clip_opens_with_a_show_closes_with_a_control_and_keeps_to_256_rows() {
    let paces = paces(0);
    assert_eq!(
        [
            clip(&[show()]),
            clip(&[AGAIN, AGAIN]),
            clip(&[show(), show()])
        ]
        .map(|refused| refused.admission(BASE, &paces)),
        [
            Err(ClipRefusal::Length),
            Err(ClipRefusal::FirstRow),
            Err(ClipRefusal::LastRow)
        ],
        "expected a clip without a show and a closing jump refused"
    );
    let with_shows = |shown| {
        clip(
            &std::iter::repeat_n(show(), shown)
                .chain([AGAIN])
                .collect::<Vec<program::Step<AppearanceProgram>>>(),
        )
    };
    assert_eq!(with_shows(255).admission(BASE, &paces), Ok(()));
    assert_eq!(
        with_shows(256).admission(BASE, &paces),
        Err(ClipRefusal::Length)
    );
}

#[test]
fn run_paces_cover_each_show_in_all_stages() {
    let running = figure(Body::Upright, Action::Running, Aim::Forward);
    let clip = clip(&[show(), program::Step::Family(Control::Rest), show(), AGAIN]);
    let full = paces(3);
    assert_eq!(clip.admission(running, &full), Ok(()));
    assert_eq!(clip.admission(BASE, &paces(0)), Ok(()));
    let mut short = full.clone();
    let Pace(plain) = &mut short.plain;
    plain.truncate(2);
    assert_eq!(
        clip.admission(running, &short),
        Err(ClipRefusal::Pace(Step(2)))
    );
    for stage in BoostStage::ALL {
        let mut truncated = full.clone();
        let Pace(boosted) = &mut truncated.boosted[stage];
        boosted.truncate(2);
        assert_eq!(
            clip.admission(running, &truncated),
            Err(ClipRefusal::Pace(Step(2))),
            "{stage:?}"
        );
    }
}

#[test]
fn redirects_and_marks_name_rows_with_the_required_shape() {
    let paces = paces(0);
    let branch = Branch {
        spin: Step::FIRST,
        space_jump: Step(2),
        screw_attack: Step(2),
    };
    assert_eq!(
        [Control::Branch(branch), Control::Rest, Control::Breathe].map(|control| clip(&[
            show(),
            program::Step::Family(control),
            show(),
            AGAIN
        ])
        .admission(BASE, &paces)),
        [Ok(()), Ok(()), Ok(())]
    );
    assert_eq!(
        [
            Control::Branch(Branch {
                screw_attack: Step::SECOND,
                ..branch
            }),
            Control::Again(Step(3)),
            Control::Rest,
            Control::Breathe,
        ]
        .map(|control| clip(&[show(), program::Step::Family(control)]).admission(BASE, &paces)),
        [Err(ClipRefusal::Row(Step::SECOND)); 4]
    );
}

fn marks() -> ClipMarks {
    ClipMarks {
        kick: Some(Step(2)),
        fast_fall: Some(Step::SECOND),
        rising: Some(Step::FIRST),
        contacts: [Step::FIRST, Step::SECOND].into_iter().collect(),
    }
}

fn marked(marks: ClipMarks) -> Clip {
    Clip::new(Program(Vec::from([show(), show(), AGAIN])), marks)
}

#[test]
fn a_kick_marks_a_shown_row_after_the_first() {
    let paces = paces(0);
    assert_eq!(marked(marks()).admission(BASE, &paces), Ok(()));
    for at in [Step::FIRST, Step(3)] {
        let kicked = ClipMarks {
            kick: Some(at),
            ..marks()
        };
        assert_eq!(
            marked(kicked).admission(BASE, &paces),
            Err(ClipRefusal::Mark(at)),
            "{at:?}"
        );
    }
}

#[test]
fn the_other_marks_name_shown_rows() {
    let paces = paces(0);
    let fast_fall = ClipMarks {
        fast_fall: Some(Step(2)),
        ..marks()
    };
    assert_eq!(
        marked(fast_fall).admission(BASE, &paces),
        Err(ClipRefusal::Mark(Step(2)))
    );
    let rising = ClipMarks {
        rising: Some(Step(3)),
        ..marks()
    };
    assert_eq!(
        marked(rising).admission(BASE, &paces),
        Err(ClipRefusal::Mark(Step(3)))
    );
    let contacts = ClipMarks {
        contacts: std::iter::once(Step(2)).collect(),
        ..marks()
    };
    assert_eq!(
        marked(contacts).admission(BASE, &paces),
        Err(ClipRefusal::Mark(Step(2)))
    );
}

#[test]
fn samus_ends_preserve_the_read_ahead_and_use_family_controls() {
    let paces = paces(3);
    for control in [Control::End, Control::EndUnlessJump] {
        let rows = [show(), show(), program::Step::Family(control)];
        let clip = clip(&rows);
        assert_eq!(clip.admission(BASE, &paces), Ok(()));
        assert_eq!(
            [
                (Body::Upright, Action::Still),
                (Body::Upright, Action::Running),
                (Body::Ball, Action::Falling),
                (Body::SpringBall, Action::Morphing),
            ]
            .into_iter()
            .find(|&(body, action)| {
                clip.admission(figure(body, action, Aim::Forward), &paces)
                    .is_ok()
            }),
            None
        );
    }
}

#[test]
fn samus_ends_refuse_a_kick_fast_fall_or_rising_mark() {
    let paces = paces(3);
    for control in [Control::End, Control::EndUnlessJump] {
        let rows = [show(), show(), program::Step::Family(control)];
        for marks in [
            ClipMarks {
                kick: Some(Step::SECOND),
                ..ClipMarks::default()
            },
            ClipMarks {
                fast_fall: Some(Step::FIRST),
                ..ClipMarks::default()
            },
            ClipMarks {
                rising: Some(Step::FIRST),
                ..ClipMarks::default()
            },
        ] {
            let marked = Clip::new(Program(rows.to_vec()), marks);
            assert_eq!(
                marked.admission(BASE, &paces),
                Err(ClipRefusal::Row(Step(2)))
            );
        }
    }
}

#[test]
fn samus_clips_end_with_their_own_controls() {
    let paces = paces(3);
    for row in [
        program::Step::Goto(StepIndex(0)),
        program::Step::Repeat {
            from: StepIndex(0),
            times: Times::try_from(1).unwrap(),
        },
        program::Step::End,
    ] {
        assert_eq!(
            clip(&[show(), row, AGAIN]).admission(BASE, &paces),
            Err(ClipRefusal::Row(Step::SECOND))
        );
    }
}

#[test]
fn only_appearance_terminators_take_mounted_art() {
    let art = MountedFrame {
        picture: None,
        tiles: Some(player::appearance::FrameTiles {
            top: player::appearance::TilesId(1),
            bottom: None,
        }),
    };
    let replacement = MountedFrame {
        picture: None,
        tiles: None,
    };
    let mut unsupported = clip(&[show(), program::Step::End]);
    assert_eq!(
        unsupported.mount_frame(Step::SECOND, art.clone()),
        Err(Step::SECOND)
    );
    assert_eq!(unsupported.frame(Step::SECOND), None);
    assert_eq!(
        unsupported.replace_frame(Step::SECOND, replacement.clone()),
        None
    );
    assert_eq!(unsupported.at(Step::SECOND), Some(&program::Step::End));

    for control in [Control::End, Control::EndUnlessJump] {
        let mut appearance = clip(&[show(), program::Step::Family(control)]);
        assert_eq!(appearance.mount_frame(Step::SECOND, art.clone()), Ok(()));
        assert_eq!(appearance.frame(Step::SECOND), Some(&art));
        assert_eq!(
            appearance.replace_frame(Step::SECOND, replacement.clone()),
            Some(art.clone())
        );
        assert_eq!(appearance.frame(Step::SECOND), Some(&replacement));
        assert_eq!(
            appearance.at(Step::SECOND),
            Some(&program::Step::Family(control))
        );
    }
}

#[test]
fn the_report_uses_one_look_for_the_selected_figure_and_step() {
    let position = Position {
        x: types::ZERO,
        y: types::ZERO,
    };
    let base = State::appears(position, Facing::Right, WholeEnergy::ZERO);
    let appearance = base.appearance;
    let progress = ClipProgress::new(Step::SECOND, Frames::NONE);
    let state = State {
        figure: BASE,
        appearance: Appearance {
            animation: appearance.animation.with_progress(progress),
            ..appearance
        },
        ..base
    };
    let report = state.held();
    let look = report.body_look();
    assert_eq!(look.figure, BASE);
    assert_eq!(look.step, Step::SECOND);
    assert_eq!(report.body_drawing(position, None).look, look);
}

#[test]
fn reading_a_clip_keeps_marks_and_art_at_both_kinds_of_frame() {
    let art = MountedFrame {
        picture: None,
        tiles: Some(player::appearance::FrameTiles {
            top: player::appearance::TilesId(3),
            bottom: Some(player::appearance::TilesId(4)),
        }),
    };
    let mut clip = Clip::new(
        Program(Vec::from([
            show(),
            program::Step::Family(Control::Rest),
            show(),
            AGAIN,
        ])),
        ClipMarks {
            rising: Some(Step(2)),
            contacts: std::iter::once(Step::FIRST).collect(),
            ..ClipMarks::default()
        },
    );
    clip.mount_frame(Step::FIRST, art.clone()).unwrap();
    clip.mount_frame(Step::SECOND, art).unwrap();

    let saved = toml::to_string(&clip).unwrap();
    assert_eq!(toml::from_str::<Clip>(&saved).unwrap(), clip);
}

#[test]
fn reading_a_clip_rejects_control_art_at_non_control_positions() {
    #[derive(serde::Serialize)]
    struct ClipRows {
        program: Program<AppearanceProgram>,
        marks: ClipMarks,
        control_frames: std::collections::BTreeMap<Step, MountedFrame>,
    }

    let art = MountedFrame {
        picture: None,
        tiles: Some(player::appearance::FrameTiles {
            top: player::appearance::TilesId(3),
            bottom: None,
        }),
    };
    for step in [Step::FIRST, Step(2), Step(3)] {
        let saved = toml::to_string(&ClipRows {
            program: Program(Vec::from([show(), AGAIN, program::Step::End])),
            marks: ClipMarks::default(),
            control_frames: [(step, art.clone())].into(),
        })
        .unwrap();
        let error = toml::from_str::<Clip>(&saved).unwrap_err();
        assert_ne!(
            error
                .message()
                .find("mounted control frame must name an appearance control"),
            None,
            "{error}"
        );
    }
}
