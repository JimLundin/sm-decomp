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
    Block, Buttons, Cell, Fixed, Hitbox, Pair, Parity, Radius, Set, Side, Span, SpanCell, Way,
    World, button,
};

struct Content {
    rules: MovementRules,
    eligible: Vec<Hitbox>,
}
impl Content {
    const UPRIGHT: Radius = Pair {
        x: Wrapping(5),
        y: Wrapping(21),
    };

    fn imported() -> Self {
        let upright = Self::UPRIGHT;
        assert_ne!(upright.x, Wrapping(0));
        assert_ne!(upright.y, Wrapping(0));
        Self {
            rules: MovementRules::default(),
            eligible: Vec::new(),
        }
    }
    fn body(_pose: Pose) -> Radius {
        Self::UPRIGHT
    }
}

fn no_cannon_heading(_: Pose) -> Option<FiringDirection> {
    None
}

fn floor(row: u16) -> Block {
    if row >= 12 { Block::Solid } else { Block::Air }
}

impl World for Content {
    type Reason = Infallible;
    fn span(&self, span: Span) -> impl FnMut() -> Result<SpanCell, Infallible> {
        let mut cells = span.geometric_cells().into_iter();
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
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
struct Checkpoint {
    samus: Samus,
    travels: TravelledDistances,
    pending_aim: Option<FiringDirection>,
}

fn restored_checkpoint() -> Checkpoint {
    let initial = Checkpoint {
        samus: standing(JumpHeld::NONE),
        travels: TravelledDistances::fresh(),
        pending_aim: Some(FiringDirection::UpFacingLeft),
    };
    let encoded = toml::to_string(&initial).unwrap();
    let restored: Checkpoint = toml::from_str(&encoded).unwrap();
    assert_eq!(restored, initial);
    assert_eq!(restored.pending_aim, Some(FiringDirection::UpFacingLeft));
    restored
}

#[test]
fn complete_ordinary_call_and_publication_lifetimes() {
    let content = Content::imported();
    let restored = restored_checkpoint();
    let mut caller = Checkpoint {
        pending_aim: None,
        ..restored
    };
    caller.travels.refresh();
    let mut body = Content::body;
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
    let moves = caller
        .samus
        .moves(player::movement::MovementTurn::new(
            &frame,
            &mut body,
            &content,
            &content.rules,
        ))
        .unwrap();
    assert_eq!(moves.position_after_moves().x, Wrapping(0x002B_4000));
    let outcome = caller.samus.react(moves, None).unwrap();
    check_published(&outcome, caller);
}

fn check_published(outcome: &player::movement::Outcome, caller: Checkpoint) {
    assert_eq!(outcome.push_started, player::movement::PushStart::NoPush);
    let published = Checkpoint {
        travels: TravelledDistances {
            travels: outcome.travelled,
        },
        pending_aim: outcome.pending_aim.or(caller.pending_aim),
        ..caller
    };
    assert_eq!(published.pending_aim, None);
    assert_ne!(outcome.inside.as_slice(), []);
    assert_ne!(outcome.reached.as_slice(), []);
    let minimap_reads = outcome.position_after_moves;
    assert_eq!(minimap_reads.x, Wrapping(0x002B_4000));
    assert_eq!(published.samus.position.x, Wrapping(0x002C_4000));
    let sound_reads = &outcome.touchdown_requests;
    assert_eq!(sound_reads.as_slice(), []);
    assert_eq!(outcome.floor_response, None);
    assert_eq!(outcome.touchdown_graphics, TouchdownGraphics::Held);
    assert_eq!(outcome.placed, None);
    assert_eq!(published.travels.travels, outcome.travelled);
    let published_text = toml::to_string(&published).unwrap();
    assert_eq!(
        toml::from_str::<Checkpoint>(&published_text).unwrap(),
        published
    );
}

fn upright(action: Action) -> Pose {
    Pose {
        body: Body::Upright,
        action,
        facing: types::Facing::Right,
        aim: player::pose::Aim::Forward,
        gun: player::pose::Gun::Stowed,
        legs: player::pose::Legs::Together,
    }
}

fn standing(jump_held: JumpHeld) -> Samus {
    on_ground(jump_held, Wrapping(0x002B_4000), Action::Still)
}

fn on_ground(jump_held: JumpHeld, x: Fixed, action: Action) -> Samus {
    let previous_choice = upright(Action::Still);
    Samus {
        position: Pair {
            x,
            y: Wrapping(0x00AB_FFFF),
        },
        pose: upright(action),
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
        choices: player::movement::Choices::starting_in(previous_choice),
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
        cannon_heading: &no_cannon_heading,
    };
    let mut samus = on_ground(HELD_5, Wrapping(0x0026_4000), Action::Running);
    let signal = ordinary_turn(&mut samus, &frame, &content);
    let ordinary = samus;
    samus.request_getaway();
    assert_eq!(
        samus,
        Samus {
            getaway: Getaway::Pending,
            ..ordinary
        }
    );
    let start = start_getaway(&mut samus, signal.travelled, &frame, &content);
    let wall = with_wall(content);
    let release = continue_after_restore(&mut samus, start.travelled, &frame, &wall);
    check_released(&samus, &release);
    let next_frame = MovementFrame {
        pad: button::JUMP,
        ..frame
    };
    check_next_jump(&mut samus, &next_frame, &wall);
}

fn ordinary_turn(
    samus: &mut Samus,
    frame: &MovementFrame<'_>,
    content: &Content,
) -> player::movement::Outcome {
    let mut body = Content::body;
    let moves = samus
        .moves(player::movement::MovementTurn::new(
            frame,
            &mut body,
            content,
            &content.rules,
        ))
        .unwrap();
    samus.react(moves, None).unwrap()
}

fn start_getaway(
    samus: &mut Samus,
    prior: player::movement::DirectionalTravels,
    frame: &MovementFrame<'_>,
    content: &Content,
) -> player::movement::Outcome {
    assert_eq!(prior[Direction::Right], TravelDistance(Wrapping(0x3000)));

    let start = continue_after_restore(samus, prior, frame, content);
    assert_eq!(start.travelled, TravelledDistances::fresh().travels);
    assert_eq!(samus.getaway, Getaway::Travelling(Side::Left));
    assert_eq!(start.pose_change, Some(samus.pose));
    assert_eq!(samus.pose.action, Action::Recoiling);
    assert_eq!(samus.pose.facing, types::Facing::Right);
    start
}

fn with_wall(content: Content) -> Content {
    Content {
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
    }
}

fn check_released(samus: &Samus, release: &player::movement::Outcome) {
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
}

fn check_next_jump(samus: &mut Samus, next_frame: &MovementFrame<'_>, wall: &Content) {
    let mut next_body = Content::body;
    let next_turn =
        player::movement::MovementTurn::new(next_frame, &mut next_body, wall, &wall.rules);
    let next_moves = samus.moves(next_turn).unwrap();
    let continued = samus
        .react_after_draw(next_moves, None, JumpButton::Up)
        .unwrap();
    assert_eq!(samus.pose.action, Action::Landing(LandedFrom::Jump));
    assert_eq!(samus.jump_held.frames.0, 0);
    assert_eq!(samus.jump_held.before, FrameBefore::LandedOrEnded);
    assert_eq!(continued.pose_change, Some(samus.pose));
    assert_ne!(
        continued.floor_response, None,
        "continued.floor_response must not be None"
    );
    assert_eq!(continued.travelled, TravelledDistances::fresh().travels);
}

fn continue_after_restore(
    samus: &mut Samus,
    preceding: player::movement::DirectionalTravels,
    frame: &MovementFrame<'_>,
    content: &Content,
) -> player::movement::Outcome {
    let saved = Checkpoint {
        samus: *samus,
        travels: TravelledDistances { travels: preceding },
        pending_aim: None,
    };
    let mut restored: Checkpoint = toml::from_str(&toml::to_string(&saved).unwrap()).unwrap();
    assert_eq!(restored.travels.travels, preceding);
    let play = |actor: &mut Samus| {
        let mut body = Content::body;
        let turn = player::movement::MovementTurn::new(frame, &mut body, content, &content.rules);
        let moves = actor.moves(turn).unwrap();
        actor.react(moves, None).unwrap()
    };
    let resumed = play(&mut restored.samus);
    let uninterrupted = play(samus);
    assert_eq!(&restored.samus, samus);
    assert_eq!(resumed, uninterrupted);
    uninterrupted
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

const AFTER_PASSAGE: &[AfterPassage] = &[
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
    for case in AFTER_PASSAGE {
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
            cannon_heading: &no_cannon_heading,
        };
        let mut drawn = standing(case.start);
        let mut body = Content::body;
        let turn = player::movement::MovementTurn::new(&frame, &mut body, &content, &content.rules);
        let moves = drawn.moves(turn).unwrap();
        let _ = drawn.react_after_draw(moves, None, case.last_draw).unwrap();
        let mut ordinary = standing(case.start);
        let mut ordinary_body = Content::body;
        let next_turn = player::movement::MovementTurn::new(
            &frame,
            &mut ordinary_body,
            &content,
            &content.rules,
        );
        let continued_moves = ordinary.moves(next_turn).unwrap();
        let _ = ordinary.react(continued_moves, None).unwrap();
        check_after_passage(case, drawn, ordinary);
    }
}

fn check_after_passage(case: &AfterPassage, drawn: Samus, ordinary: Samus) {
    let name = case.name;
    assert_eq!(drawn.jump_held.frames.0, case.after_draw, "{name}");
    assert_eq!(ordinary.jump_held.frames.0, case.ordinary, "{name}");
    assert_eq!(
        if drawn.pose.action == player::pose::Action::TakingOff {
            ExpectedTakeoff::TakesOff
        } else {
            ExpectedTakeoff::StaysDown
        },
        case.takes_off,
        "{name}"
    );
    let drawn_held = drawn.jump_held;
    let drawn_as_ordinary = Samus {
        jump_held: JumpHeld {
            frames: ordinary.jump_held.frames,
            ..drawn_held
        },
        ..drawn
    };
    assert_eq!(drawn_as_ordinary, ordinary, "{name}");
}

#[test]
fn a_passage_then_an_active_frame_keep_one_history() {
    let content = Content::imported();
    let mut body = Content::body;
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
        cannon_heading: &no_cannon_heading,
    };
    let moves = samus
        .moves(player::movement::MovementTurn::new(
            &frame,
            &mut body,
            &content,
            &content.rules,
        ))
        .unwrap();
    let _ = samus
        .react_after_draw(moves, None, history.last_draw)
        .unwrap();
    assert_eq!(samus.jump_held.frames.0, 0);
    assert_eq!(samus.pose.action, player::pose::Action::Still);
}
