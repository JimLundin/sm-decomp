use super::{GetawayInputs, GetawayPass, GetawayTurn, step_getaway};
use crate::production::MovementContent;
use crate::production::played::{Content, Fault, Inputs, Rules, tests};
use crate::production::tests::empty_world;
use crate::production::world::MovementWorld;
use core::num::Wrapping;
use player::movement::{Getaway, Outcome};
use player::pose::Action;
use types::Heading;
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

struct GetawayFixture {
    content: Content,
    rules: Rules,
    room: Option<MovementWorld>,
}

impl GetawayFixture {
    fn new() -> Self {
        Self {
            content: tests::content(),
            rules: tests::rules(),
            room: None,
        }
    }

    fn turn_content(&self) -> player::PlayerContent<'_, MovementContent> {
        player::PlayerContent {
            movement: &self.content.movement,
            appearance: self.content.appearance.content(),
            movement_rules: &self.rules.movement,
            appearance_rules: &self.rules.appearance,
        }
    }

    fn arm(&self, samus: &mut player::State) {
        let at_arm = Inputs {
            held: types::Buttons::default(),
            pressed: types::Buttons::default(),
            ..tests::inputs(button::RIGHT)
        };
        let cue = GetawayInputs {
            pass: Some(GetawayPass::Due),
            ..NO_PASS
        };
        let _ = self.step(samus, &at_arm, cue).unwrap();
    }

    fn advance_right(&self, current: &mut player::State) -> Outcome {
        self.step(current, &tests::inputs(button::RIGHT), NO_PASS)
            .unwrap()
    }

    fn step(
        &self,
        state: &mut player::State,
        inputs: &Inputs,
        getaway: GetawayInputs,
    ) -> Result<Outcome, Fault> {
        let run = |samus, world| {
            let turn = GetawayTurn {
                inputs,
                getaway,
                geometry: world,
            };
            step_getaway(samus, turn, &[], self.turn_content())
        };
        match &self.room {
            Some(room) => run(state, room),
            None => run(state, &empty_world()),
        }
    }
}

#[test]
fn the_pass_keeps_ordinary_travel_and_the_next_turn_reads_the_completed_position() {
    let mut samus = running_start();
    let inputs = tests::inputs(button::RIGHT);
    let fixture = GetawayFixture::new();
    let mut ordinary = samus;
    let expected = fixture.step(&mut ordinary, &inputs, NO_PASS).unwrap();
    let arm = GetawayInputs {
        pass: Some(GetawayPass::Due),
        ..NO_PASS
    };
    let armed = fixture.step(&mut samus, &inputs, arm).unwrap();
    assert_eq!(armed, expected);
    assert_eq!(samus.travelled.travels, armed.travelled);
    assert_eq!(armed.travelled[Heading::Right].0, types::px(Wrapping(1)));
    assert_eq!(samus.movement.position.x, fixed(Wrapping(128), 0x8000));
    assert_eq!(samus.movement.getaway, Getaway::Pending);
    let state = samus.movement;
    let start = fixture
        .step(&mut samus, &tests::inputs(button::LEFT), NO_PASS)
        .unwrap();
    assert_eq!(samus.movement.position.x, state.position.x);
    assert_eq!(samus.movement.getaway, Getaway::Travelling(Side::Right));
    assert_eq!(
        start.travelled,
        player::movement::DirectionalTravels::default()
    );
    assert_eq!(samus.travelled.travels, start.travelled);
    assert_eq!(samus.figure.pose.action, Action::Recoiling);

    let adjusted_view = GetawayInputs {
        view_left: Wrapping(8),
        ..NO_PASS
    };
    ordinary.movement.request_getaway();
    let _ = fixture.step(&mut ordinary, &inputs, adjusted_view).unwrap();
    assert_eq!(ordinary.movement.getaway, Getaway::Travelling(Side::Left));
}

const TERRAIN_WIDTH: u8 = 16;

const fn corner_cell(cell: u8) -> CellKind {
    if cell / TERRAIN_WIDTH >= 6 || cell % TERRAIN_WIDTH == 4 {
        CellKind::Solid
    } else {
        CellKind::Air
    }
}

fn corner_terrain() -> MovementWorld {
    crate::production::tests::terrain(TERRAIN_WIDTH, Vec::from_iter((0..128).map(corner_cell)))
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
    let mut samus = tests::state(Vec::new()).samus;
    samus.movement.place_at_height(fixed(Wrapping(74), 0x8000));
    let previous = samus.movement.pose;
    let fixture = corner_fixture(previous);
    fixture.arm(&mut samus);
    assert_eq!(samus.movement.getaway, Getaway::Pending);

    let start = fixture.advance_right(&mut samus);
    assert_eq!(samus.movement.position.y, fixed(Wrapping(72), 0x8000));
    assert_start_discards(&start, previous);

    let first = fixture.advance_right(&mut samus);
    assert_eq!(samus.movement.getaway, Getaway::Travelling(Side::Left));
    assert_eq!(samus.movement.position.y.pixel(), Wrapping(75));
    assert_eq!(first.travelled[Heading::Down].0, types::px(Wrapping(3)));
    assert_eq!(first.floor_response, None);
    assert_others_kept(&first, previous);
    let floor_y = samus.movement.position.y;
    let saved = canonical::try_to_bytes(&samus).unwrap();
    let mut resumed = canonical::from_bytes(&saved).unwrap();
    let adjusted = adjusted_push(&fixture, samus);

    let next = fixture.advance_right(&mut samus);
    assert_eq!(fixture.advance_right(&mut resumed), next);
    assert_eq!(resumed, samus);
    assert_eq!(samus.movement.getaway, Getaway::Travelling(Side::Left));
    assert_eq!(samus.movement.position.y, floor_y);
    assert_eq!(next.travelled[Heading::Left].0, leftward(3));
    assert_eq!(next.travelled[Heading::Down].0, ZERO);
    assert_eq!(adjusted.movement.position.x, types::px(Wrapping(94)));
    assert_eq!(samus.movement.position.x, fixed(Wrapping(95), 0x8000));
    assert_released(&fixture, &mut samus, &mut resumed, floor_y);
}

fn corner_fixture(previous: player::pose::Pose) -> GetawayFixture {
    let base_content = tests::content();
    GetawayFixture {
        content: Content {
            movement: getaway_radii(previous),
            ..base_content
        },
        rules: tests::rules(),
        room: Some(corner_terrain()),
    }
}

fn assert_start_discards(start: &Outcome, previous: player::pose::Pose) {
    let mut blast = Some(11u8);
    let mut deferred = Some(previous);
    start.deferred_motion.discard_blast_lift(&mut blast);
    start.deferred_motion.discard_pose(&mut deferred);
    assert_eq!(blast, None);
    assert_eq!(deferred, None);
}

fn assert_others_kept(first: &Outcome, previous: player::pose::Pose) {
    let backward_leap = data::assets::samus::map::MAP
        .iter()
        .find(|entry| entry.key.action == Action::Leaping)
        .unwrap()
        .key;
    let mut pending_blast = Some(37u8);
    let mut leap = Some(backward_leap);
    let mut other = Some(previous);
    first.deferred_motion.discard_blast_lift(&mut pending_blast);
    first.deferred_motion.discard_pose(&mut leap);
    first.deferred_motion.discard_pose(&mut other);
    assert_eq!(pending_blast, Some(37));
    assert_eq!(leap, None);
    assert_eq!(other, Some(previous));
}

fn adjusted_push(fixture: &GetawayFixture, samus: player::State) -> player::State {
    let inputs = tests::inputs(button::RIGHT);
    let mut adjusted = samus;
    let rules = fixture.rules.clone();
    let movement = rules.movement;
    let push = movement.push;
    let adjusted_rules = Rules {
        movement: player::movement::MovementRules {
            push: player::movement::rules::Limits {
                step: types::px(Wrapping(3)),
                ..push
            },
            ..movement
        },
        ..rules
    };
    let _ = step_getaway(
        &mut adjusted,
        GetawayTurn {
            inputs: &inputs,
            getaway: NO_PASS,
            geometry: fixture.room.as_ref().unwrap(),
        },
        &[],
        player::PlayerContent {
            movement_rules: &adjusted_rules.movement,
            appearance_rules: &adjusted_rules.appearance,
            ..fixture.turn_content()
        },
    )
    .unwrap();
    adjusted
}

fn assert_released(
    fixture: &GetawayFixture,
    samus: &mut player::State,
    resumed: &mut player::State,
    floor_y: types::Fixed,
) {
    let direct = (0..5)
        .find_map(|_| released_step(fixture, samus, resumed))
        .expect("the solid wall must release the shove");
    assert_eq!(samus.movement.position.x.pixel(), Wrapping(85));
    assert_eq!(samus.movement.position.y, floor_y);
    assert_eq!(samus.movement.run.speed, ZERO);
    assert_eq!(samus.movement.vertical.speed, ZERO);
    assert_eq!(direct.travelled[Heading::Down].0, ZERO);
    assert_eq!(direct.travelled[Heading::Left].0, leftward(1));
    assert_eq!(samus.travelled.travels, direct.travelled);
    assert_ne!(
        fixture.advance_right(samus).deferred_motion,
        direct.deferred_motion
    );
}

fn released_step(
    fixture: &GetawayFixture,
    samus: &mut player::State,
    resumed: &mut player::State,
) -> Option<Outcome> {
    let direct = fixture.advance_right(samus);
    assert_eq!(fixture.advance_right(resumed), direct);
    assert_eq!(resumed, samus);
    match samus.movement.getaway {
        Getaway::Idle => Some(direct),
        Getaway::Pending | Getaway::Travelling(_) => None,
    }
}

#[test]
fn a_missing_recoil_clip_leaves_the_pending_turn_and_its_appearance_intact() {
    let mut samus = tests::state(Vec::new()).samus;
    samus.movement.request_getaway();
    let saved = samus;
    let inputs = tests::inputs(button::LEFT);
    let fixture = GetawayFixture::new();
    let appearance = only_appearance(&fixture, samus.figure);
    let fault = step_getaway(
        &mut samus,
        GetawayTurn {
            inputs: &inputs,
            getaway: NO_PASS,
            geometry: &empty_world(),
        },
        &[],
        player::PlayerContent {
            appearance: appearance.content(),
            ..fixture.turn_content()
        },
    );
    assert_eq!(
        fault,
        Err(Fault::Player(player::Unplayed::Clip(recoiling_figure())))
    );
    assert_eq!(samus, saved);
    assert_eq!(
        fixture.step(&mut samus, &inputs, NO_PASS).err(),
        None,
        "the step must be accepted"
    );
    assert_eq!(samus.movement.getaway, Getaway::Travelling(Side::Left));
}

fn only_appearance(
    fixture: &GetawayFixture,
    figure: player::appearance::Figure,
) -> crate::production::AppearanceContent {
    crate::production::AppearanceContent::new(
        Vec::from([crate::production::FigureClip {
            figure,
            clip: fixture.content.appearance.get(figure).unwrap().clone(),
        }]),
        player::appearance::Paces {
            plain: player::appearance::Pace(Vec::new()),
            boosted: enum_map::EnumMap::from_array(std::array::repeat(player::appearance::Pace(
                Vec::new(),
            ))),
        },
        crate::production::pulse_colours(&data::assets::samus::palettes::SamusPalettes::default()),
    )
    .unwrap()
}

fn running_start() -> player::State {
    let start = tests::state(Vec::new()).samus;
    let position = start.movement.position;
    let run = start.movement.run;
    moved(
        start,
        types::Pair {
            x: fixed(Wrapping(127), 0x8000),
            ..position
        },
        player::movement::Run {
            speed: types::px(Wrapping(3)),
            ..run
        },
    )
}

fn dashing_start() -> player::State {
    let start = tests::state(Vec::new()).samus;
    let position = start.movement.position;
    let run = start.movement.run;
    let dashing = player::movement::Run {
        dash: fixed(Wrapping(0), 0x8000),
        ..run
    };
    moved(start, position, dashing)
}

fn moved(
    samus: player::State,
    position: types::Position,
    run: player::movement::Run,
) -> player::State {
    let movement = samus.movement;
    player::State {
        movement: player::movement::Samus {
            position,
            run,
            ..movement
        },
        ..samus
    }
}

fn leftward(pixels: u16) -> types::Fixed {
    ZERO - types::px(Wrapping(pixels))
}

const fn recoiling_figure() -> player::appearance::Figure {
    player::appearance::Figure {
        pose: player::pose::Pose {
            body: player::pose::Body::Upright,
            action: Action::Recoiling,
            facing: types::Facing::Right,
            aim: player::pose::Aim::Forward,
            gun: player::pose::Gun::Stowed,
            legs: player::pose::Legs::Together,
        },
        sprite: player::pose::Sprite::Plain,
    }
}

const fn seventh_column_cell(cell: u8) -> CellKind {
    if cell % TERRAIN_WIDTH == 7 {
        CellKind::Solid
    } else {
        CellKind::Air
    }
}

fn seventh_column_wall() -> MovementWorld {
    crate::production::tests::terrain(
        TERRAIN_WIDTH,
        Vec::from_iter((0..128).map(seventh_column_cell)),
    )
}

#[test]
fn slowdown_precedes_signed_room_carry_and_the_move_can_reverse() {
    let mut samus = dashing_start();
    samus.movement.request_getaway();
    let inputs = tests::inputs(types::Buttons::default());
    let fixture = GetawayFixture::new();
    let _ = fixture.step(&mut samus, &inputs, NO_PASS).unwrap();
    let x_before = samus.movement.position.x;
    let shifted = samus.movement.position;
    let block_position = types::Pair {
        x: fixed(Wrapping(107), 0x8000),
        ..shifted
    };
    let mut at_block = moved(samus, block_position, samus.movement.run);
    let with_room_carry = GetawayInputs {
        slowdown: player::movement::GetawaySlowdown::new(1).unwrap(),
        carry: fixed(Wrapping(2), 0x4000),
        ..NO_PASS
    };
    let outcome = fixture.step(&mut samus, &inputs, with_room_carry).unwrap();

    let right = fixed(Wrapping(1), 0x4000);
    assert_eq!(samus.movement.position.x, x_before + right);
    assert_eq!(samus.movement.getaway, Getaway::Travelling(Side::Left));
    assert_eq!(outcome.travelled[Heading::Right].0, right);
    assert_eq!(outcome.travelled[Heading::Left].0, ZERO);

    let blocked_fixture = GetawayFixture {
        room: Some(seventh_column_wall()),
        ..fixture
    };
    let output = blocked_fixture
        .step(&mut at_block, &inputs, with_room_carry)
        .unwrap();
    assert_eq!(at_block.movement.position.x, fixed(Wrapping(107), u16::MAX));
    assert_eq!(at_block.movement.getaway, Getaway::Travelling(Side::Left));
    assert_eq!(output.travelled[Heading::Right].0, ZERO);
    assert_eq!(output.travelled[Heading::Down].0, types::px(Wrapping(5)));
}
