#![cfg(test)]
use core::convert::Infallible;
use core::num::Wrapping;
use player::appearance::TouchdownGraphics;
use player::movement::{
    Direction, DrawnJumpHistory, FrameBefore, Getaway, JumpButton, JumpHeld, MovementFrame,
    MovementRules, Samus, TravelDistance, TravelledDistances,
};
use player::pose::{Action, Body, LandedFrom, Pose, Sprite};
use serde::{Deserialize, Serialize};
use types::weapons::FiringDirection;
use types::{
    Block, Buttons, Cell, Hitbox, Pair, Parity, Radius, Set, Side, Span, SpanCell, Way, World,
    button,
};

struct Content {
    upright: Radius,
    eligible: Vec<Hitbox>,
}
impl Content {
    fn imported() -> Self {
        let upright = Pair {
            x: Wrapping(5),
            y: Wrapping(21),
        };
        assert!(upright.x.0 > 0 && upright.y.0 > 0);
        Self {
            upright,
            eligible: Vec::new(),
        }
    }
    fn body(&self, _pose: Pose) -> Radius {
        self.upright
    }
}
fn floor(row: u16) -> Block {
    if row >= 12 { Block::Solid } else { Block::Air }
}

impl World for Content {
    type Reason = Infallible;
    fn span(&self, span: Span) -> impl FnMut() -> Result<SpanCell, Infallible> {
        let mut cells = span.geometric_cells();
        move || {
            let cell: Cell = cells.next().unwrap().into();
            Ok(SpanCell {
                cell,
                block: floor(cell.y),
            })
        }
    }
    fn lets_through(&self, _at: Cell, _way: Way) -> Result<types::TouchPassage, Infallible> {
        Ok(types::TouchPassage::Blocked)
    }
    fn solid_enemies(&self) -> &[Hitbox] {
        &self.eligible
    }
}
#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
struct Checkpoint {
    samus: Samus,
    travels: TravelledDistances,
    pending_aim: Option<FiringDirection>,
}

#[test]
fn complete_ordinary_call_and_publication_lifetimes() {
    let content = Content::imported();
    let initial = Checkpoint {
        samus: standing(JumpHeld::NONE),
        travels: TravelledDistances::fresh(),
        pending_aim: Some(FiringDirection::UpFacingLeft),
    };
    let encoded = toml::to_string(&initial).unwrap();
    let mut caller: Checkpoint = toml::from_str(&encoded).unwrap();
    assert_eq!(caller, initial);
    let firing_reads = (caller.travels.travels, caller.pending_aim);
    assert_eq!(firing_reads.1, Some(FiringDirection::UpFacingLeft));
    caller.pending_aim = None;
    caller.travels.refresh();
    let mut body = |pose| content.body(pose);
    let headings = |_| Some(FiringDirection::Right);
    let frame = MovementFrame {
        view_left: Wrapping(0),
        getaway_slowdown: player::movement::GetawaySlowdown::NONE,
        getaway_carry: types::ZERO,
        sprite_before_movement: Sprite::Plain,
        cinematic: player::movement::MovementCinematic::Inactive,
        pad: button::RIGHT,
        pressed: button::RIGHT,
        items: Set::default().into(),
        spin_turn: player::appearance::SpinTurn::NotFarEnough,
        animation_ends: None,
        elevator: player::movement::ElevatorMotion::Held,
        parity: Parity::Even,
        cannon_heading: &headings,
    };
    let rules = MovementRules::default();
    let moves = caller
        .samus
        .moves(player::movement::MovementTurn::new(
            &frame, &mut body, &content, &rules,
        ))
        .unwrap();
    assert_eq!(moves.position_after_moves().x, Wrapping(0x002B_4000));
    let outcome = caller.samus.react(moves, None).unwrap();
    assert_eq!(outcome.push_started, player::movement::PushStart::NoPush);
    caller.travels.travels = outcome.travelled;
    if let Some(aim) = outcome.pending_aim {
        caller.pending_aim = Some(aim);
    }
    assert_eq!(caller.pending_aim, None);
    let world_reads = (&outcome.inside, &outcome.reached);
    assert_ne!(world_reads.0.as_slice(), []);
    assert_ne!(world_reads.1.as_slice(), []);
    let minimap_reads = outcome.position_after_moves;
    assert_eq!(minimap_reads.x, Wrapping(0x002B_4000));
    assert_eq!(caller.samus.position.x, Wrapping(0x002C_4000));
    let sound_reads = &outcome.touchdown_requests;
    assert_eq!(sound_reads.as_slice(), []);
    let appearance_reads = (
        outcome.floor_response,
        outcome.touchdown_graphics,
        outcome.vertical_speed_after_moves,
        outcome.handed_over,
    );
    assert_eq!(appearance_reads.0, None);
    assert_eq!(appearance_reads.1, TouchdownGraphics::Held);
    let camera_reads = (
        caller.samus.position,
        outcome.placed,
        outcome.rising,
        outcome.skidding,
    );
    assert_eq!(camera_reads.1, None);
    let retained = (caller.travels, caller.pending_aim);
    assert_eq!(retained.0.travels, outcome.travelled);
    let saved = toml::to_string(&caller).unwrap();
    assert_eq!(toml::from_str::<Checkpoint>(&saved).unwrap(), caller);
}

fn standing(jump_held: JumpHeld) -> Samus {
    let pose = Pose {
        body: Body::Upright,
        action: player::pose::Action::Still,
        facing: types::Facing::Right,
        aim: player::pose::Aim::Forward,
        gun: player::pose::Gun::Stowed,
        legs: player::pose::Legs::Together,
    };
    Samus {
        position: Pair {
            x: Wrapping(0x002B_4000),
            y: Wrapping(0x00AB_FFFF),
        },
        pose,
        run: player::movement::Run {
            speed: Wrapping(0),
            way: types::Side::Right,
            carry: player::movement::Carry::FollowsPad,
            dash: Wrapping(0),
            dashing: player::movement::Dashing::Off,
        },
        vertical: player::movement::Vertical {
            speed: Wrapping(0),
            phase: player::movement::Phase::Ground,
            bounces: player::movement::Bounces::None,
        },
        choices: player::movement::Choices::starting_in(pose),
        seat: player::movement::Seat::Unseated,
        jump_held,
        knockback: player::movement::Knockback::spent(types::Side::Right),
        getaway: player::movement::Getaway::Idle,
        getaway_release_speed: None,
        pending_proposal: None,
    }
}

#[test]
fn first_ordinary_cut_after_the_getaway_releases() {
    let content = Content::imported();
    let mut body = |pose| content.body(pose);
    let frame = MovementFrame {
        view_left: Wrapping(0),
        getaway_slowdown: player::movement::GetawaySlowdown::NONE,
        getaway_carry: types::ZERO,
        sprite_before_movement: Sprite::Plain,
        cinematic: player::movement::MovementCinematic::Inactive,
        pad: button::RIGHT,
        pressed: Buttons(0),
        items: Set::default().into(),
        spin_turn: player::appearance::SpinTurn::NotFarEnough,
        elevator: player::movement::ElevatorMotion::Held,
        parity: Parity::Even,
        animation_ends: None,
        cannon_heading: &|_| None,
    };
    let rules = MovementRules::default();
    let mut samus = standing(HELD_5);
    samus.pose.action = Action::Running;
    samus.position.x = Wrapping(0x0026_4000);
    let moves = samus
        .moves(player::movement::MovementTurn::new(
            &frame, &mut body, &content, &rules,
        ))
        .unwrap();
    let signal = samus.react(moves, None).unwrap();
    let ordinary = samus;
    samus.request_getaway();
    assert_eq!(
        samus,
        Samus {
            getaway: Getaway::Pending,
            ..ordinary
        }
    );
    let prior = signal.travelled;
    assert_eq!(prior[Direction::Right], TravelDistance(Wrapping(0x3000)));

    let start = continue_after_restore(&mut samus, prior, |restored| {
        let mut body_of = |pose| content.body(pose);
        let turn = player::movement::MovementTurn::new(&frame, &mut body_of, &content, &rules);
        let start_moves = restored.moves(turn).unwrap();
        restored.react(start_moves, None).unwrap()
    });
    assert_eq!(start.travelled, TravelledDistances::fresh().travels);
    assert_eq!(samus.getaway, Getaway::Travelling(Side::Left));
    assert_eq!(start.pose_change, Some(samus.pose));
    assert_eq!(samus.pose.action, Action::Recoiling);
    assert_eq!(samus.pose.facing, types::Facing::Right);

    let wall = Content {
        eligible: Vec::from([Hitbox {
            centre: Pair {
                x: Wrapping(24),
                y: Wrapping(171),
            },
            radius: Pair {
                x: Wrapping(8),
                y: Wrapping(20),
            },
        }]),
        ..content
    };
    let release = continue_after_restore(&mut samus, start.travelled, |resumed| {
        let mut wall_body = |pose| wall.body(pose);
        let turn = player::movement::MovementTurn::new(&frame, &mut wall_body, &wall, &rules);
        let release_moves = resumed.moves(turn).unwrap();
        resumed.react(release_moves, None).unwrap()
    });
    assert_eq!(samus.getaway, Getaway::Idle);
    assert_eq!(samus.run.speed, types::ZERO);
    assert_eq!(samus.run.dash, types::ZERO);
    assert_eq!(samus.run.carry, player::movement::Carry::FollowsPad);
    assert_eq!(samus.vertical.phase, player::movement::Phase::Ground);
    assert_eq!(samus.pose.action, Action::Recoiling);
    assert_eq!(release.floor_response, None);
    assert_eq!(
        release.travelled[Direction::Left],
        TravelDistance(Wrapping(0xFFFF_0000))
    );
    assert_eq!(release.travelled[Direction::Down], TravelDistance::ZERO);

    let next_frame = MovementFrame {
        pad: button::JUMP,
        ..frame
    };
    let next_turn = player::movement::MovementTurn::new(&next_frame, &mut body, &wall, &rules);
    let next_moves = samus.moves(next_turn).unwrap();
    let continued = samus
        .react_after_draw(next_moves, None, JumpButton::Up)
        .unwrap();
    assert_eq!(samus.pose.action, Action::Landing(LandedFrom::Jump));
    assert_eq!(samus.jump_held.frames.0, 0);
    assert_eq!(samus.jump_held.before, FrameBefore::LandedOrEnded);
    assert_eq!(continued.pose_change, Some(samus.pose));
    assert!(continued.floor_response.is_some());
    assert_eq!(continued.travelled, TravelledDistances::fresh().travels);
}

fn continue_after_restore(
    samus: &mut Samus,
    preceding: player::movement::DirectionalTravels,
    play: impl Fn(&mut Samus) -> player::movement::Outcome,
) -> player::movement::Outcome {
    let saved = Checkpoint {
        samus: *samus,
        travels: TravelledDistances { travels: preceding },
        pending_aim: None,
    };
    let mut restored: Checkpoint = toml::from_str(&toml::to_string(&saved).unwrap()).unwrap();
    assert_eq!(restored.travels.travels, preceding);
    let resumed = play(&mut restored.samus);
    let uninterrupted = play(samus);
    assert_eq!(restored.samus, *samus);
    assert_eq!(resumed, uninterrupted);
    uninterrupted
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExpectedTakeoff {
    StaysDown,
    TakesOff,
}

struct AfterPassage {
    name: &'static str,
    start: JumpHeld,
    pad: Buttons,
    pressed: Buttons,
    last_draw: JumpButton,
    after_draw: u16,
    ordinary: u16,
    takes_off: ExpectedTakeoff,
}

const HELD_5: JumpHeld = JumpHeld {
    frames: Wrapping(5),
    before: FrameBefore::Other,
};
const LANDED_3: JumpHeld = JumpHeld {
    frames: Wrapping(3),
    before: FrameBefore::LandedOrEnded,
};

const AFTER_PASSAGE: [AfterPassage; 7] = [
    AfterPassage {
        name: "held now, released on the last draw, no press reported",
        start: HELD_5,
        pad: button::JUMP,
        pressed: Buttons(0),
        last_draw: JumpButton::Up,
        after_draw: 0,
        ordinary: 6,
        takes_off: ExpectedTakeoff::StaysDown,
    },
    AfterPassage {
        name: "held now and on the last draw, no press reported",
        start: HELD_5,
        pad: button::JUMP,
        pressed: Buttons(0),
        last_draw: JumpButton::Held,
        after_draw: 6,
        ordinary: 6,
        takes_off: ExpectedTakeoff::StaysDown,
    },
    AfterPassage {
        name: "held now and on the last draw, a fresh press reported",
        start: HELD_5,
        pad: button::JUMP,
        pressed: button::JUMP,
        last_draw: JumpButton::Held,
        after_draw: 6,
        ordinary: 0,
        takes_off: ExpectedTakeoff::TakesOff,
    },
    AfterPassage {
        name: "held now, released on the last draw, a fresh press reported",
        start: HELD_5,
        pad: button::JUMP,
        pressed: button::JUMP,
        last_draw: JumpButton::Up,
        after_draw: 0,
        ordinary: 0,
        takes_off: ExpectedTakeoff::TakesOff,
    },
    AfterPassage {
        name: "up now, held on the last draw",
        start: HELD_5,
        pad: Buttons(0),
        pressed: Buttons(0),
        last_draw: JumpButton::Held,
        after_draw: 0,
        ordinary: 0,
        takes_off: ExpectedTakeoff::StaysDown,
    },
    AfterPassage {
        name: "landed the frame before, held now and on the last draw",
        start: LANDED_3,
        pad: button::JUMP,
        pressed: Buttons(0),
        last_draw: JumpButton::Held,
        after_draw: 1,
        ordinary: 1,
        takes_off: ExpectedTakeoff::TakesOff,
    },
    AfterPassage {
        name: "landed the frame before, held now, released on the last draw",
        start: LANDED_3,
        pad: button::JUMP,
        pressed: Buttons(0),
        last_draw: JumpButton::Up,
        after_draw: 0,
        ordinary: 1,
        takes_off: ExpectedTakeoff::TakesOff,
    },
];

#[test]
fn an_active_frame_after_a_passage_counts_against_the_last_draw() {
    let content = Content::imported();
    let mut body = |pose| content.body(pose);
    let headings = |_| None;
    let rules = MovementRules::default();
    for case in &AFTER_PASSAGE {
        let frame = MovementFrame {
            view_left: Wrapping(0),
            getaway_slowdown: player::movement::GetawaySlowdown::NONE,
            getaway_carry: types::ZERO,
            sprite_before_movement: Sprite::Plain,
            cinematic: player::movement::MovementCinematic::Inactive,
            pad: case.pad,
            pressed: case.pressed,
            items: Set::default().into(),
            spin_turn: player::appearance::SpinTurn::NotFarEnough,
            animation_ends: None,
            elevator: player::movement::ElevatorMotion::Held,
            parity: Parity::Even,
            cannon_heading: &headings,
        };
        let mut drawn = standing(case.start);
        let turn = player::movement::MovementTurn::new(&frame, &mut body, &content, &rules);
        let moves = drawn.moves(turn).unwrap();
        let _ = drawn.react_after_draw(moves, None, case.last_draw).unwrap();
        let mut ordinary = standing(case.start);
        let next_turn = player::movement::MovementTurn::new(&frame, &mut body, &content, &rules);
        let continued_moves = ordinary.moves(next_turn).unwrap();
        let _ = ordinary.react(continued_moves, None).unwrap();
        let name = case.name;
        assert_eq!(drawn.jump_held.frames.0, case.after_draw, "{name}");
        assert_eq!(ordinary.jump_held.frames.0, case.ordinary, "{name}");
        let took_off = drawn.pose.action == player::pose::Action::TakingOff;
        assert_eq!(
            took_off,
            case.takes_off == ExpectedTakeoff::TakesOff,
            "{name}"
        );
        drawn.jump_held.frames = ordinary.jump_held.frames;
        assert_eq!(drawn, ordinary, "{name}");
    }
}

#[test]
fn a_passage_then_an_active_frame_keep_one_history() {
    let content = Content::imported();
    let mut body = |pose| content.body(pose);
    let headings = |_| None;
    let rules = MovementRules::default();
    let mut history = DrawnJumpHistory {
        jump_held: HELD_5,
        last_draw: JumpButton::Held,
    };
    history.draw(JumpButton::Up);
    assert_eq!(history.jump_held.frames.0, 0);
    let mut samus = standing(history.jump_held);
    let frame = MovementFrame {
        view_left: Wrapping(0),
        getaway_slowdown: player::movement::GetawaySlowdown::NONE,
        getaway_carry: types::ZERO,
        sprite_before_movement: Sprite::Plain,
        cinematic: player::movement::MovementCinematic::Inactive,
        pad: button::JUMP,
        pressed: Buttons(0),
        items: Set::default().into(),
        spin_turn: player::appearance::SpinTurn::NotFarEnough,
        animation_ends: None,
        elevator: player::movement::ElevatorMotion::Held,
        parity: Parity::Even,
        cannon_heading: &headings,
    };
    let moves = samus
        .moves(player::movement::MovementTurn::new(
            &frame, &mut body, &content, &rules,
        ))
        .unwrap();
    let _ = samus
        .react_after_draw(moves, None, history.last_draw)
        .unwrap();
    assert_eq!(samus.jump_held.frames.0, 0);
    assert_eq!(samus.pose.action, player::pose::Action::Still);
}
