#![cfg(test)]

use enum_map::EnumMap;
use player::State;
use player::appearance::Admission::{Admitted, Refused};
use player::appearance::{
    Appearance, AppearanceProgram, BoostStage, Branch, Clip, ClipMarks, ClipProgress, Control,
    Figure, Frames, Hold, MountedFrame, Pace, Paces, Step,
};
use player::pose::{Action, Aim, Body, Gun, LandedFrom, Legs, Pose, Sprite};
use types::program::{Program, Step as Row, StepIndex, Times};
use types::{Facing, Position, WholeEnergy};

const BASE: Figure = Figure {
    pose: Pose {
        body: Body::Upright,
        action: Action::Falling,
        facing: Facing::Left,
        aim: Aim::Forward,
        gun: Gun::Stowed,
        legs: Legs::Together,
    },
    sprite: Sprite::Plain,
};

fn figure(body: Body, action: Action, aim: Aim) -> Figure {
    Figure {
        pose: Pose {
            body,
            action,
            aim,
            ..BASE.pose
        },
        ..BASE
    }
}

fn hold() -> Hold {
    Hold::new(4).unwrap()
}

fn show() -> Row<AppearanceProgram> {
    AppearanceProgram::show(hold(), None)
}

const AGAIN: Row<AppearanceProgram> = Row::Family(Control::Again(Step::FIRST));

fn clip(rows: impl Into<Vec<Row<AppearanceProgram>>>) -> Clip {
    Clip::new(Program(rows.into()), ClipMarks::default())
}

fn paces(rows: usize) -> Paces {
    Paces {
        plain: Pace(std::iter::repeat_n(hold(), rows).collect()),
        boosted: EnumMap::from_fn(|_| Pace(std::iter::repeat_n(hold(), rows).collect())),
    }
}

#[test]
fn row_count_and_starting_positions_follow_the_figure() {
    let paces = paces(0);
    let short = clip([show(), AGAIN]);
    let two_shows = clip([show(), show(), AGAIN]);
    assert_eq!(short.admits(BASE, &paces), Admitted);
    for (body, action, aim) in [
        (Body::Upright, Action::Spinning, Aim::Forward),
        (Body::Upright, Action::Still, Aim::Up),
        (Body::Upright, Action::Landing(LandedFrom::Spin), Aim::Up),
        (Body::Upright, Action::Jumping, Aim::Up),
        (Body::Crouched, Action::Still, Aim::Up),
    ] {
        let figure = figure(body, action, aim);
        assert_eq!(short.admits(figure, &paces), Refused, "{figure:?}");
        assert_eq!(two_shows.admits(figure, &paces), Admitted, "{figure:?}");
    }
    assert_eq!(
        [clip([show()]), clip([AGAIN, AGAIN]), clip([show(), show()])]
            .iter()
            .position(|refused| refused.admits(BASE, &paces) == Admitted),
        None,
        "expected a clip without a show and a closing jump refused"
    );
    let with_shows = |shown| {
        clip(
            std::iter::repeat_n(show(), shown)
                .chain([AGAIN])
                .collect::<Vec<Row<AppearanceProgram>>>(),
        )
    };
    assert_eq!(with_shows(255).admits(BASE, &paces), Admitted);
    assert_eq!(with_shows(256).admits(BASE, &paces), Refused);
}

#[test]
fn run_paces_cover_each_show_in_all_stages() {
    let running = figure(Body::Upright, Action::Running, Aim::Forward);
    let clip = clip([show(), Row::Family(Control::Rest), show(), AGAIN]);
    let full = paces(3);
    assert_eq!(clip.admits(running, &full), Admitted);
    assert_eq!(clip.admits(BASE, &paces(0)), Admitted);
    let mut short = full.clone();
    short.plain.0.truncate(2);
    assert_eq!(clip.admits(running, &short), Refused);
    for stage in BoostStage::ALL {
        let mut truncated = full.clone();
        truncated.boosted[stage].0.truncate(2);
        assert_eq!(clip.admits(running, &truncated), Refused, "{stage:?}");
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
        [Control::Branch(branch), Control::Rest, Control::Breathe]
            .into_iter()
            .find(
                |&control| clip([show(), Row::Family(control), show(), AGAIN]).admits(BASE, &paces)
                    == Refused
            ),
        None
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
        .into_iter()
        .find(|&control| clip([show(), Row::Family(control)]).admits(BASE, &paces) == Admitted),
        None
    );
    let mut clip = Clip::new(
        Program(Vec::from([show(), show(), AGAIN])),
        ClipMarks {
            kick: Some(Step(2)),
            fast_fall: Some(Step::SECOND),
            rising: Some(Step::FIRST),
            contacts: [Step::FIRST, Step::SECOND].into_iter().collect(),
        },
    );
    assert_eq!(clip.admits(BASE, &paces), Admitted);
    let marks = clip.marks.clone();
    for invalid in [
        ClipMarks {
            kick: Some(Step::FIRST),
            ..marks.clone()
        },
        ClipMarks {
            kick: Some(Step(3)),
            ..marks.clone()
        },
        ClipMarks {
            fast_fall: Some(Step(2)),
            ..marks.clone()
        },
        ClipMarks {
            rising: Some(Step(3)),
            ..marks.clone()
        },
        ClipMarks {
            contacts: std::iter::once(Step(2)).collect(),
            ..marks
        },
    ] {
        clip.marks = invalid;
        assert_eq!(clip.admits(BASE, &paces), Refused, "{:?}", clip.marks);
    }
}

#[test]
fn her_ends_preserve_the_read_ahead_and_use_family_controls() {
    let paces = paces(3);
    for control in [Control::End, Control::EndUnlessJump] {
        let mut clip = clip([show(), show(), Row::Family(control)]);
        assert_eq!(clip.admits(BASE, &paces), Admitted);
        assert_eq!(
            [
                (Body::Upright, Action::Still),
                (Body::Upright, Action::Running),
                (Body::Ball, Action::Falling),
                (Body::SpringBall, Action::Morphing),
            ]
            .into_iter()
            .find(|&(body, action)| {
                clip.admits(figure(body, action, Aim::Forward), &paces) == Admitted
            }),
            None
        );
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
            clip.marks = marks;
            assert_eq!(clip.admits(BASE, &paces), Refused);
        }
    }
    for row in [
        Row::Goto(StepIndex(0)),
        Row::Repeat {
            from: StepIndex(0),
            times: Times::try_from(1).unwrap(),
        },
        Row::End,
    ] {
        assert_eq!(clip([show(), row, AGAIN]).admits(BASE, &paces), Refused);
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
    let mut unsupported = clip([show(), Row::End]);
    assert_eq!(
        unsupported.mount_frame(Step::SECOND, art.clone()),
        Err(Step::SECOND)
    );
    assert_eq!(unsupported.frame(Step::SECOND), None);
    assert_eq!(
        unsupported.replace_frame(Step::SECOND, replacement.clone()),
        None
    );
    assert_eq!(unsupported.at(Step::SECOND), Some(&Row::End));

    for control in [Control::End, Control::EndUnlessJump] {
        let mut appearance = clip([show(), Row::Family(control)]);
        assert_eq!(appearance.mount_frame(Step::SECOND, art.clone()), Ok(()));
        assert_eq!(appearance.frame(Step::SECOND), Some(&art));
        assert_eq!(
            appearance.replace_frame(Step::SECOND, replacement.clone()),
            Some(art.clone())
        );
        assert_eq!(appearance.frame(Step::SECOND), Some(&replacement));
        assert_eq!(appearance.at(Step::SECOND), Some(&Row::Family(control)));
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
            Row::Family(Control::Rest),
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
            program: Program(Vec::from([show(), AGAIN, Row::End])),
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
