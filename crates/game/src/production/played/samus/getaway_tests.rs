use super::{GetawayInputs, GetawayPass, TurnContent, step_getaway};
use crate::production::played::{Content, Fault, Inputs, Rules, tests};
use crate::production::tests::empty_world;
use crate::production::world::MovementWorld;
use core::num::Wrapping;
use player::movement::{Direction, Getaway, Outcome};
use player::pose::Action;
use types::room_cell::CellKind;
use types::{Parts, Side, ZERO, button, fixed};

const NO_PASS: GetawayInputs = GetawayInputs {
    energy: types::WholeEnergy::new(99).unwrap(),
    waiting: sound::SoundsWaiting::NONE,
    view_left: Wrapping(0),
    pass: None,
    slowdown: player::movement::GetawaySlowdown::NONE,
    carry: ZERO,
};

#[derive(Clone, Copy)]
enum Geometry<'a> {
    Empty,
    Room(&'a MovementWorld),
}

struct GetawayTurn<'a> {
    inputs: &'a Inputs,
    geometry: Geometry<'a>,
    content: &'a Content,
    rules: &'a Rules,
}

impl GetawayTurn<'_> {
    fn step(&self, state: &mut player::State, getaway: GetawayInputs) -> Result<Outcome, Fault> {
        self.run(state, getaway, &self.content.appearance)
    }

    fn run(
        &self,
        state: &mut player::State,
        getaway: GetawayInputs,
        appearance: &crate::production::AppearanceContent,
    ) -> Result<Outcome, Fault> {
        let step = |samus, geometry| {
            step_getaway(
                samus,
                (self.inputs, getaway, geometry),
                (&[], &self.rules.ceres, &self.content.door_program),
                TurnContent {
                    movement: &self.content.movement,
                    appearance,
                    movement_rules: &self.rules.movement,
                    appearance_rules: &self.rules.appearance,
                },
            )
        };
        match self.geometry {
            Geometry::Empty => step(state, &empty_world()),
            Geometry::Room(room) => step(state, room),
        }
    }
}

#[test]
fn the_pass_keeps_ordinary_travel_and_the_next_turn_reads_the_completed_position() {
    let mut her = tests::state(Vec::new()).samus;
    her.movement.position.x = fixed(Wrapping(127), 0x8000);
    her.movement.run.speed = types::px(Wrapping(3));
    let inputs = tests::inputs(button::RIGHT);
    let content = tests::content();
    let rules = tests::rules();
    let turn = GetawayTurn {
        inputs: &inputs,
        geometry: Geometry::Empty,
        content: &content,
        rules: &rules,
    };
    let mut ordinary = her.clone();
    let expected = turn.step(&mut ordinary, NO_PASS).unwrap();
    let arm = GetawayInputs {
        pass: Some(GetawayPass),
        ..NO_PASS
    };
    let armed = turn.step(&mut her, arm).unwrap();
    assert_eq!(armed, expected);
    assert_eq!(her.travelled.travels, armed.travelled);
    assert!(armed.travelled[Direction::Right].0 > ZERO);
    assert!(her.movement.position.x.pixel().0 >= 128);
    assert_eq!(her.movement.getaway, Getaway::Pending);
    let state = her.movement;
    let start = GetawayTurn {
        inputs: &tests::inputs(button::LEFT),
        ..turn
    }
    .step(&mut her, NO_PASS)
    .unwrap();
    assert_eq!(her.movement.position.x, state.position.x);
    assert_eq!(her.movement.getaway, Getaway::Travelling(Side::Right));
    assert_eq!(
        start.travelled,
        player::movement::DirectionalTravels::default()
    );
    assert_eq!(her.travelled.travels, start.travelled);
    assert_eq!(her.figure.pose.action, Action::Recoiling);

    let adjusted_view = GetawayInputs {
        view_left: Wrapping(8),
        ..NO_PASS
    };
    ordinary.movement.request_getaway();
    let _ = turn.step(&mut ordinary, adjusted_view).unwrap();
    assert_eq!(ordinary.movement.getaway, Getaway::Travelling(Side::Left));
}

fn floor_and_wall() -> MovementWorld {
    let width: u8 = 16;
    crate::production::tests::terrain(
        width,
        (0..128).map(|cell| {
            if cell / width >= 6 || cell % width == 4 {
                CellKind::Solid
            } else {
                CellKind::Air
            }
        }),
    )
}

fn getaway_radii(previous: player::pose::Pose) -> crate::production::MovementContent {
    crate::production::MovementContent::new(
        data::assets::samus::map::MAP
            .iter()
            .map(|entry| data::assets::samus::PoseContent {
                pose: entry.key,
                radius: types::Radius {
                    x: Wrapping(5),
                    y: Wrapping(if entry.key == previous { 19 } else { 21 }),
                },
                cannon_heading: None,
            })
            .collect(),
    )
    .unwrap()
}

#[test]
fn leftward_travel_survives_the_floor_and_restores_through_the_side_stop() {
    let mut her = tests::state(Vec::new()).samus;
    her.movement.position.y = fixed(Wrapping(74), 0x8000);
    let inputs = tests::inputs(button::RIGHT);
    let geometry = floor_and_wall();
    let previous = her.movement.pose;
    let mut content = tests::content();
    content.movement = getaway_radii(previous);
    let rules = tests::rules();
    let turn = GetawayTurn {
        inputs: &inputs,
        geometry: Geometry::Room(&geometry),
        content: &content,
        rules: &rules,
    };
    let advance = |current: &mut player::State| -> Outcome { turn.step(current, NO_PASS).unwrap() };
    let at_arm = crate::production::played::Inputs {
        held: types::Buttons::default(),
        pressed: types::Buttons::default(),
        ..inputs.clone()
    };
    let cue = GetawayInputs {
        pass: Some(GetawayPass),
        ..NO_PASS
    };
    let _ = GetawayTurn {
        inputs: &at_arm,
        ..turn
    }
    .step(&mut her, cue)
    .unwrap();
    assert_eq!(her.movement.getaway, Getaway::Pending);

    let start = advance(&mut her);
    assert_eq!(her.movement.position.y, fixed(Wrapping(72), 0x8000));
    let backward_leap = data::assets::samus::map::MAP
        .iter()
        .find(|entry| entry.key.action == Action::Leaping)
        .unwrap()
        .key;
    let mut blast = Some(());
    let mut deferred = Some((previous, ()));
    start.deferred_motion.discard_blast_lift(&mut blast);
    start.deferred_motion.discard_pose(&mut deferred);
    assert!(blast.is_none() && deferred.is_none());

    let first = advance(&mut her);
    assert_eq!(her.movement.getaway, Getaway::Travelling(Side::Left));
    assert_eq!(her.movement.position.y.pixel(), Wrapping(75));
    assert!(first.travelled[Direction::Down].0 < types::px(Wrapping(5)));
    assert!(first.floor_response.is_none());
    let mut pending_blast = Some(());
    let mut leap = Some((backward_leap, ()));
    let mut other = Some((previous, ()));
    first.deferred_motion.discard_blast_lift(&mut pending_blast);
    first.deferred_motion.discard_pose(&mut leap);
    first.deferred_motion.discard_pose(&mut other);
    assert!(pending_blast.is_some() && leap.is_none() && other.is_some());
    let floor_y = her.movement.position.y;
    let saved = canonical::try_to_bytes(&her).unwrap();
    let mut resumed = canonical::from_bytes(&saved).unwrap();

    let mut adjusted = her.clone();
    let mut adjusted_rules = rules.clone();
    adjusted_rules.movement.push.step = types::px(Wrapping(3));
    let _ = GetawayTurn {
        rules: &adjusted_rules,
        ..turn
    }
    .step(&mut adjusted, NO_PASS)
    .unwrap();

    let next = advance(&mut her);
    assert_eq!(advance(&mut resumed), next);
    assert_eq!(resumed, her);
    assert_eq!(her.movement.getaway, Getaway::Travelling(Side::Left));
    assert_eq!(her.movement.position.y, floor_y);
    assert!(next.travelled[Direction::Left].0.0.cast_signed() < 0);
    assert_eq!(next.travelled[Direction::Down].0, ZERO);
    assert!(adjusted.movement.position.x < her.movement.position.x);

    for _ in 0..5 {
        let direct = advance(&mut her);
        assert_eq!(advance(&mut resumed), direct);
        assert_eq!(resumed, her);
        if her.movement.getaway == Getaway::Idle {
            assert_eq!(her.movement.position.x.pixel(), Wrapping(85));
            assert_eq!(her.movement.position.y, floor_y);
            assert_eq!(her.movement.run.speed, ZERO);
            assert_eq!(her.movement.vertical.speed, ZERO);
            assert_eq!(direct.travelled[Direction::Down].0, ZERO);
            assert!(direct.travelled[Direction::Left].0.0.cast_signed() < 0);
            assert_eq!(her.travelled.travels, direct.travelled);
            assert_ne!(advance(&mut her).deferred_motion, direct.deferred_motion);
            return;
        }
    }
    panic!("the solid wall must release the shove");
}

#[test]
fn a_missing_recoil_clip_leaves_the_pending_turn_and_its_appearance_intact() {
    let mut her = tests::state(Vec::new()).samus;
    her.movement.request_getaway();
    let saved = her.clone();
    let inputs = tests::inputs(button::LEFT);
    let content = tests::content();
    let rules = tests::rules();
    let figure = her.figure;
    let appearance = crate::production::AppearanceContent::new(
        vec![crate::production::FigureClip {
            figure,
            clip: content.appearance.get(figure).unwrap().clone(),
        }],
        player::appearance::Paces {
            plain: player::appearance::Pace(Vec::new()),
            boosted: enum_map::EnumMap::from_fn(|_| player::appearance::Pace(Vec::new())),
        },
        crate::production::pulse_colours(&data::assets::samus::palettes::SamusPalettes::default()),
    )
    .unwrap();
    let turn = GetawayTurn {
        inputs: &inputs,
        geometry: Geometry::Empty,
        content: &content,
        rules: &rules,
    };
    let fault = turn.run(&mut her, NO_PASS, &appearance);
    assert!(
        matches!(fault, Err(Fault::Player(player::Unplayed::Clip(missing_figure))) if missing_figure.pose.action == Action::Recoiling)
    );
    assert_eq!(her, saved);
    assert!(turn.step(&mut her, NO_PASS).is_ok());
    assert_eq!(her.movement.getaway, Getaway::Travelling(Side::Left));
}

#[test]
fn slowdown_precedes_signed_room_carry_and_the_move_can_reverse() {
    let mut her = tests::state(Vec::new()).samus;
    her.movement.run.dash = fixed(Wrapping(0), 0x8000);
    her.movement.request_getaway();
    let inputs = tests::inputs(types::Buttons::default());
    let content = tests::content();
    let rules = tests::rules();
    let turn = GetawayTurn {
        inputs: &inputs,
        geometry: Geometry::Empty,
        content: &content,
        rules: &rules,
    };
    let _ = turn.step(&mut her, NO_PASS).unwrap();
    let x_before = her.movement.position.x;
    let mut at_block = her.clone();
    at_block.movement.position.x = fixed(Wrapping(107), 0x8000);
    let with_room_carry = GetawayInputs {
        slowdown: player::movement::GetawaySlowdown::new(1).unwrap(),
        carry: fixed(Wrapping(2), 0x4000),
        ..NO_PASS
    };
    let outcome = turn.step(&mut her, with_room_carry).unwrap();

    let right = fixed(Wrapping(1), 0x4000);
    assert_eq!(her.movement.position.x, x_before + right);
    assert_eq!(her.movement.getaway, Getaway::Travelling(Side::Left));
    assert_eq!(outcome.travelled[Direction::Right].0, right);
    assert_eq!(outcome.travelled[Direction::Left].0, ZERO);

    let width: u8 = 16;
    let cells = (0..128).map(|cell| {
        if cell % width == 7 {
            CellKind::Solid
        } else {
            CellKind::Air
        }
    });
    let blocked = crate::production::tests::terrain(width, cells);
    let output = GetawayTurn {
        geometry: Geometry::Room(&blocked),
        ..turn
    }
    .step(&mut at_block, with_room_carry)
    .unwrap();
    assert_eq!(at_block.movement.position.x, fixed(Wrapping(107), u16::MAX));
    assert_eq!(at_block.movement.getaway, Getaway::Travelling(Side::Left));
    assert_eq!(output.travelled[Direction::Right].0, ZERO);
    assert_eq!(output.travelled[Direction::Down].0, types::px(Wrapping(5)));
}
