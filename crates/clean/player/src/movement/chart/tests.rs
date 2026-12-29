use super::{Moment, Reading, table};
use crate::movement::rows::{BACK, FORWARD, Met, Next, PAD, Row, RowId, SIDES, Situation, Test};
use crate::movement::rules::MovementRules;
use crate::movement::situation::{CLASSES, UnknownPose, classify};
use crate::pose::Action::{Crouching, Morphing, Rolling, StandingUp, Unmorphing};
use crate::pose::tests::every_pose;
use crate::pose::{Action, Aim, Body, Gun, Legs, Pose, Turn};
use core::num::Wrapping;
use types::button::{DOWN, UP};
use types::{Buttons, Facing, Fixed, Item, Set, ZERO, px};

fn situations() -> Vec<&'static Situation> {
    CLASSES
        .iter()
        .enumerate()
        .filter(|&(index, class)| first_class_of(class.is) == Some(index))
        .map(|(_, class)| class.is)
        .collect()
}

fn first_class_of(situation: &Situation) -> Option<usize> {
    CLASSES
        .iter()
        .position(|class| ::core::ptr::eq(class.is, situation))
}

struct Outcome {
    next: Next,
    row: String,
}

fn every_outcome() -> Vec<Outcome> {
    let pad = situations()
        .into_iter()
        .flat_map(|s| s.rows.iter().chain([&s.last]));
    pad.chain(table::MOVES_MET)
        .chain(table::ANIMATION_ENDS)
        .map(|r| Outcome {
            next: r.next,
            row: format!("{:?}", r.id),
        })
        .chain([Outcome {
            next: table::STEP_BLOCKED,
            row: "the blocked step's".to_owned(),
        }])
        .collect()
}

#[test]
fn a_crouch_and_a_morph_lower_her_by_their_distances() {
    let adjusted = MovementRules {
        crouch_lowers: px(Wrapping(6)),
        morph_lowers: px(Wrapping(11)),
        ..MovementRules::default()
    };
    for Outcome { next, row } in every_outcome() {
        let lowered = next.lower.map(|by| adjusted.lowers(by));
        let expected = match next.action {
            Some(Crouching) => Some(adjusted.crouch_lowers),
            Some(Morphing) => Some(adjusted.morph_lowers),
            Some(StandingUp | Unmorphing) => Some(ZERO),
            Some(_) | None => None,
        };
        assert_eq!(lowered, expected, "the row {row}");
    }
    let vanilla = MovementRules::default();
    assert_eq!(vanilla.crouch_lowers, px(Wrapping(5)), "the crouch's 5 px");
    assert_eq!(vanilla.morph_lowers, px(Wrapping(9)), "the morph's 9 px");
}

#[test]
fn forward_and_back_are_apart_from_the_pad() {
    assert_eq!(FORWARD.0 & PAD.0, 0, "forward is a pad button");
    assert_eq!(BACK.0 & PAD.0, 0, "back is a pad button");
    assert_eq!(FORWARD.0 & BACK.0, 0, "forward and back overlap");
    assert_ne!(FORWARD.0, 0, "forward is empty");
    assert_ne!(BACK.0, 0, "back is empty");
}

#[test]
fn a_pose_no_situation_names_is_reported() {
    let pose = Pose {
        body: Body::Upright,
        action: Rolling,
        facing: Facing::Right,
        aim: Aim::Forward,
        gun: Gun::Stowed,
        legs: Legs::Together,
    };
    assert_eq!(classify(pose).err(), Some(UnknownPose(pose)));
    let still = Moment {
        pad: Buttons(0),
        pressed: Buttons(0),
        items: Set::default(),
        animation_ends: None,
        speed: ZERO,
        support: super::PoseSupport::Grounded,
        met: None,
    };
    assert_eq!(still.next_pose(pose), Err(UnknownPose(pose)));
}

#[test]
fn a_specific_situation_takes_precedence_over_the_general_one() {
    let screen = Pose {
        body: Body::Upright,
        action: Action::Still,
        facing: Facing::Screen,
        aim: Aim::Forward,
        gun: Gun::Stowed,
        legs: Legs::Together,
    };
    let diagonal_turn = Pose {
        action: Action::Turning(Turn::Ground),
        facing: Facing::Left,
        aim: Aim::UpForward,
        ..screen
    };
    for (pose, first_row) in [
        (screen, RowId::RightHeld),
        (diagonal_turn, RowId::AnyButtonHeld),
    ] {
        let matching = CLASSES.iter().filter(|class| class.poses.has_pose(pose));
        assert_eq!(matching.count(), 2);
        let selected = classify(pose).unwrap();
        let row = selected.rows.first().expect("a selected row");
        assert_eq!(row.id, first_row);
    }
}

fn poses(s: &Situation) -> Vec<Pose> {
    every_pose()
        .into_iter()
        .filter(|p| p.legs == Legs::Together)
        .filter(|&p| matches!(classify(p), Ok(c) if ::core::ptr::eq(c, s)))
        .collect()
}

const fn probe_buttons(buttons: Buttons) -> Buttons {
    let sides = if buttons.has_any(FORWARD.union(BACK)) {
        SIDES
    } else {
        Buttons(0)
    };
    buttons.intersection(PAD).union(sides)
}

#[derive(Clone, Copy, Default)]
struct PadProbe {
    held: Buttons,
    pressed: Buttons,
}

impl PadProbe {
    const fn of(held: u16, pressed: u16) -> Self {
        Self {
            held: Buttons(held),
            pressed: Buttons(pressed),
        }
    }

    const fn moment(self, m: Moment) -> Moment {
        Moment {
            pad: self.held,
            pressed: self.pressed,
            ..m
        }
    }

    const fn union(self, other: Self) -> Self {
        Self {
            held: self.held.union(other.held),
            pressed: self.pressed.union(other.pressed),
        }
    }
}

fn named(tests: &[Test]) -> PadProbe {
    tests
        .iter()
        .map(|&test| match test {
            Test::Held(b) => PadProbe {
                held: probe_buttons(b),
                ..PadProbe::default()
            },
            Test::Pressed(b) => PadProbe {
                pressed: probe_buttons(b),
                ..PadProbe::default()
            },
            Test::Not(inner) => named(core::slice::from_ref(inner)),
            Test::Aimed(_)
            | Test::Gun(_)
            | Test::Faces(_)
            | Test::Body(_)
            | Test::Action(_)
            | Test::Doing(_)
            | Test::Airborne
            | Test::With(_)
            | Test::Moving
            | Test::Met(_) => PadProbe::default(),
        })
        .fold(PadProbe::default(), PadProbe::union)
}

fn subsets(of: u16) -> Vec<u16> {
    (0..=of).filter(move |b| b & !of == 0).collect()
}

fn row_tests(r: &Row) -> Vec<Test> {
    core::iter::once(r.needs)
        .chain(r.beats_unless.iter().flat_map(|c| c.unless.iter().copied()))
        .flatten()
        .copied()
        .collect()
}

fn pads(s: &Situation) -> Vec<PadProbe> {
    let tests: Vec<Test> = s.rows.iter().chain([&s.last]).flat_map(row_tests).collect();
    let PadProbe {
        held: Buttons(held),
        pressed: Buttons(pressed),
    } = named(&tests);
    let up_down = UP.union(DOWN);
    subsets(held | pressed)
        .into_iter()
        .filter(|&subset| Buttons(subset).intersection(up_down) != up_down)
        .flat_map(|h| probes_holding(h, pressed))
        .collect()
}

fn probes_holding(held: u16, pressed: u16) -> Vec<PadProbe> {
    subsets(pressed & held)
        .into_iter()
        .map(|p| PadProbe::of(held, p))
        .collect()
}

fn unbeaten(reading: &Reading, fit: &[&Row]) -> Vec<RowId> {
    fit.iter()
        .filter(|a| !fit.iter().any(|b| reading.has_priority(b, a)))
        .map(|r| r.id)
        .collect()
}

fn misnamed(rows: &[Row], a: &Row) -> Option<String> {
    let conditional = a.beats_unless.iter().map(|c| &c.row);
    let unknown = a
        .beats
        .iter()
        .chain(conditional)
        .find(|&&id| !rows.iter().any(|b| b.id == id));
    let mutual = rows
        .iter()
        .find(|b| a.beats.contains(&b.id) && b.beats.contains(&a.id));
    unknown
        .map(|id| format!("{:?} beats {id:?}, not a row of its situation", a.id))
        .or_else(|| mutual.map(|b| format!("{:?} and {:?} beat each other", a.id, b.id)))
}

fn shared(ids: &[RowId]) -> Vec<RowId> {
    let twice: Vec<RowId> = ids
        .iter()
        .enumerate()
        .filter(|&(n, id)| ids.iter().take(n).any(|earlier| earlier == id))
        .map(|(_, &id)| id)
        .collect();
    let before = core::iter::once(None).chain(twice.iter().map(Some));
    twice
        .iter()
        .zip(before)
        .filter(|&(id, earlier)| earlier != Some(id))
        .map(|(&id, _)| id)
        .collect()
}

#[test]
fn beats_clauses_name_rows_of_their_situation_and_go_one_way() {
    let problems: Vec<String> = situations()
        .into_iter()
        .flat_map(|s| s.rows.iter().filter_map(|a| misnamed(s.rows, a)))
        .collect();
    assert_eq!(problems.len(), 0, "{problems:?}");
}

#[test]
fn no_two_rows_share_an_identity() {
    for s in situations() {
        let twice = shared(
            &s.rows
                .iter()
                .chain([&s.last])
                .map(|r| r.id)
                .collect::<Vec<RowId>>(),
        );
        assert_eq!(twice.len(), 0, "rows of one situation share {twice:?}");
    }
    for rows in [table::MOVES_MET, table::ANIMATION_ENDS] {
        let twice = shared(&rows.iter().map(|r| r.id).collect::<Vec<RowId>>());
        assert_eq!(twice.len(), 0, "rows of one table share {twice:?}");
    }
}

const MOVING: Fixed = Wrapping(0x1_0000);

struct MotionCase {
    support: super::PoseSupport,
    speed: Fixed,
}

const MOTIONS: [MotionCase; 4] = [
    MotionCase {
        support: super::PoseSupport::Grounded,
        speed: ZERO,
    },
    MotionCase {
        support: super::PoseSupport::Grounded,
        speed: MOVING,
    },
    MotionCase {
        support: super::PoseSupport::Airborne,
        speed: ZERO,
    },
    MotionCase {
        support: super::PoseSupport::Airborne,
        speed: MOVING,
    },
];

const EVERY_MET: [Option<Met>; 6] = [
    None,
    Some(Met::Wall),
    Some(Met::WallKick),
    Some(Met::Floor),
    Some(Met::NoFloor),
    Some(Met::Ceiling),
];

const ITEMS_READ: [Option<Item>; 4] = [
    None,
    Some(Item::SpringBall),
    Some(Item::ScrewAttack),
    Some(Item::SpaceJump),
];

fn moments() -> Vec<Moment> {
    MOTIONS
        .into_iter()
        .flat_map(still_moments)
        .flat_map(|moment| EVERY_MET.map(|met| Moment { met, ..moment }))
        .collect()
}

fn still_moments(MotionCase { support, speed }: MotionCase) -> Vec<Moment> {
    ITEMS_READ
        .into_iter()
        .map(|item| Moment {
            pad: Buttons(0),
            pressed: Buttons(0),
            items: item.iter().copied().collect(),
            animation_ends: None,
            speed,
            support,
            met: None,
        })
        .collect()
}

struct Tie {
    rows: Vec<RowId>,
    example: String,
}

fn is_mutual(reading: &Reading, fit: &[&Row], a: &Row) -> bool {
    fit.iter()
        .any(|b| reading.has_priority(a, b) && reading.has_priority(b, a))
}

fn tie(s: &'static Situation, pose: Pose, moment: Moment) -> Option<Tie> {
    let reading = Reading {
        moment,
        pose,
        situation: s,
    };
    let fit: Vec<&Row> = s
        .rows
        .iter()
        .filter(|r| reading.is_match_for(r.needs))
        .collect();
    let won = unbeaten(&reading, &fit);
    let mutual = fit.iter().find(|a| is_mutual(&reading, &fit, a));
    if won.len() <= 1 && mutual.is_none() {
        None
    } else {
        let tied = match mutual {
            Some(row) => Vec::from([row.id]),
            None => won,
        };
        let line = format!(
            "{:?} rows {tied:?} are left, e.g. {pose:?} {moment:?}",
            pose.action
        );
        Some(Tie {
            rows: tied,
            example: line,
        })
    }
}

fn ties(s: &'static Situation) -> Vec<Tie> {
    let pads = pads(s);
    let moments: Vec<Moment> = moments()
        .into_iter()
        .flat_map(|m| pads.iter().map(move |&pad| pad.moment(m)))
        .collect();
    poses(s)
        .into_iter()
        .flat_map(|pose| moments.iter().filter_map(move |&m| tie(s, pose, m)))
        .collect()
}

fn with_new_tie(mut failures: Vec<Tie>, found: Tie) -> Vec<Tie> {
    if !failures.iter().any(|failure| failure.rows == found.rows) {
        failures.push(found);
    }
    failures
}

#[test]
fn every_tie_is_decided() {
    let failures = situations()
        .into_iter()
        .flat_map(ties)
        .fold(Vec::<Tie>::new(), with_new_tie);
    assert_eq!(
        failures.len(),
        0,
        "{} ties left undecided:\n{}",
        failures.len(),
        failures
            .iter()
            .map(|f| f.example.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}
