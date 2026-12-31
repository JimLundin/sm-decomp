#![cfg(test)]

use core::fmt;
use core::num::Wrapping;
use player::appearance::TouchdownGraphics;
use player::controls::{ControllerSample, MovementActions};
use player::movement::rules::Limits;
use player::movement::{
    AimStep, AnimationHandover, Bounces, Carry, Choices, Dashing, DirectionalTravels,
    DrawnJumpHistory, Effect, FrameBefore, Getaway, Hit, JumpButton, JumpHeld, Knockback, Met,
    Moment, MovementFrame, MovementRules, MovementTurn, Outcome, Phase, PoseSupport, Push,
    PushFrames, PushStart, Question, Refused, Run, Samus, Seat, SpeedCap, TravelDistance,
    TravelKind, TravelledDistances, Unmoved, Vertical, WallTest, WithItem,
};
use player::pose::{Action, Aim, Body, ClipEnd, Gun, LandedFrom, Legs, Pose, Sprite, Turn};
use serde::Deserialize;
use sound::{CueId, EffectOccasion, EffectOffer};
use types::save_files::{Binding, Control, ControlBindings, default_controls};
use types::{
    Block, Buttons, Cell, ControllerButton, Facing, Fixed, GridCell, Heading, Hitbox, InsidePoint,
    InsideTouch, Item, Pair, Parity, Parts, Position, Px, Radius, Set, Side, Slope, SlopeFaces,
    Span, SpanCell, SpanWay, Touch, Way, World, ZERO, button, fixed,
};

struct MovementReceipt {
    state: Samus,
    outcome: Outcome,
}

fn receipt(vector: &Vector) -> MovementReceipt {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    assert_eq!(vector.lead_in.len(), 0, "vector.lead_in must be empty");
    let step = step_of(&vector.checked());
    let end = vector.next_pose.as_ref().map(PoseTable::sized);
    let known: Vec<SizedPose> = std::iter::once(vector.pose.sized())
        .chain(end)
        .chain(ending(vector))
        .collect();
    let world = room(&vector.world);
    let frame = vector.movement_frame(&step);
    let mut samus = start(&vector.before, step.body.pose);
    let rules = applied_rules(vector);
    let moves = samus
        .moves(player::movement::MovementTurn::new(
            &frame,
            |pose| body_size(pose, &step, end, &known).unwrap(),
            &world,
            &rules,
        ))
        .unwrap();
    let outcome = samus.react(moves, step.hit, no_cannon_heading).unwrap();
    MovementReceipt {
        state: samus,
        outcome,
    }
}

#[test]
fn equipped_suits_choose_the_front_facing_figure() {
    let elevator = file()
        .vector
        .into_iter()
        .find(|vector| vector.id == "C-elevator")
        .unwrap();
    let baseline = receipt(&elevator);
    assert_eq!(baseline.state.pose.facing, Facing::Screen);
    assert_eq!(baseline.outcome.sprite, Sprite::Plain);

    for (items, sprite) in [
        (Vec::from([ItemName::SpaceJump]), Sprite::Plain),
        (
            Vec::from([ItemName::VariaSuit, ItemName::ScrewAttack]),
            Sprite::OtherSuit,
        ),
        (
            Vec::from([ItemName::GravitySuit, ItemName::SpaceJump]),
            Sprite::OtherSuit,
        ),
    ] {
        let equipped = receipt(&Vector {
            items,
            ..elevator.clone()
        });
        assert_eq!(equipped.state, baseline.state);
        assert_eq!(
            equipped.outcome,
            Outcome {
                sprite,
                ..baseline.outcome.clone()
            }
        );
    }
}

#[test]
fn animation_handover_bypasses_fit_at_every_supplied_target_height() {
    let vectors = file().vector;
    let vector = vectors
        .iter()
        .find(|v| v.id == "C-attempt-taller-animation-handover")
        .unwrap();
    assert_eq!(run(vector), Vec::<String>::new());
    let expected = receipt(vector);
    assert_eq!(expected.outcome.handed_over, AnimationHandover::HandedOver);
    assert_eq!(expected.outcome.placed, None);
    for radius in [[0, 0], [5, 19], [5, 21], [u16::MAX, u16::MAX]] {
        let actual = receipt(&Vector {
            next_pose: Some(PoseTable {
                radius: Some(radius),
                ..vector.next_pose.clone().unwrap()
            }),
            ..vector.clone()
        });
        assert_eq!(actual.state, expected.state);
        assert_eq!(actual.outcome, expected.outcome);
    }
}

#[test]
fn position_after_moves_is_compared_apart_from_the_step() {
    let vectors = file().vector;
    let given = vectors
        .iter()
        .filter(|v| v.after.position_after_moves.is_some())
        .count();
    assert_ne!(given, 0, "no vector gives position_after_moves");
    let vector = vectors
        .iter()
        .find(|v| v.id == "C-after-moves-screen-edge")
        .unwrap();
    assert_eq!(run(vector), Vec::<String>::new());
    let moved = receipt(vector);
    assert_ne!(moved.outcome.position_after_moves, moved.state.position);
    let wrong_position = Vector {
        after: After {
            position_after_moves: vector.after.position,
            ..vector.after.clone()
        },
        ..vector.clone()
    };
    assert_ne!(
        run(&wrong_position)
            .iter()
            .position(|m| m.contains("position_after_moves")),
        None,
        "her final position passed as her position after her moves"
    );
}

#[test]
fn the_first_enemy_in_order_decides() {
    let vectors = file().vector;
    let find = |id: &str| vectors.iter().find(|v| v.id == id).unwrap();
    let gap_first = find("C-attempt-running-gap-touch");
    let touch_first = find("C-attempt-running-touch-gap");
    for vector in [gap_first, touch_first] {
        assert_eq!(run(vector), Vec::<String>::new());
    }
    let gap = receipt(gap_first);
    let touch = receipt(touch_first);
    assert_ne!(gap.state.position, touch.state.position);
}

#[test]
fn push_started_is_reported_where_a_push_starts() {
    let vectors = file().vector;
    let started = vectors
        .iter()
        .filter(|v| v.lead_in.is_empty() && v.after.refused.is_none())
        .map(checked_push_start)
        .filter(|&start| start == PushStart::Started)
        .count();
    assert_ne!(started, 0, "no vector starts a push");
}

fn checked_push_start(vector: &Vector) -> PushStart {
    let before = start(&vector.before, vector.pose.pose()).knockback.push;
    let moved = receipt(vector);
    let expected = if before.is_none() && moved.state.knockback.push.is_some() {
        PushStart::Started
    } else {
        PushStart::NoPush
    };
    assert_eq!(moved.outcome.push_started, expected, "{}", vector.id);
    expected
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum DrawFrame {
    Skipped,
    Drawn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum JumpPress {
    NotPressed,
    Pressed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum VerticalFall {
    Steady,
    Falling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum VerticalPermission {
    MayMove,
    NoMotion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum TravelRefresh {
    Kept,
    Refreshed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum GetawayRequest {
    Idle,
    Requested,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum GetawayPose {
    Ordinary,
    Recoil,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: vector_file::NonEmpty<Vector>,
    distance_history: vector_file::NonEmpty<DistanceHistory>,
    jump_history: vector_file::NonEmpty<JumpHistory>,
    pose_step: vector_file::NonEmpty<PoseStep>,
    getaway: vector_file::NonEmpty<GetawayVector>,
    getaway_history: vector_file::NonEmpty<GetawayHistory>,
    created: vector_file::NonEmpty<CreatedVector>,
    stood: vector_file::NonEmpty<StoodVector>,
    ring_push: vector_file::NonEmpty<RingPushVector>,
    bound_actions: vector_file::NonEmpty<BoundActionsVector>,
    drawn_controls: Vec<DrawnControlsStep>,
    drawn_controls_sequence: Vec<DrawnControlsSequence>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoundActionsVector {
    id: String,
    source: String,
    entries: Vec<String>,
    #[serde(default)]
    bindings: Vec<BindingRow>,
    held: Vec<ControllerButton>,
    pressed: Vec<ControllerButton>,
    expected: BoundResult,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingRow {
    control: Control,
    binding: Binding,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
enum BoundResult {
    Actions {
        movement: Vec<ButtonName>,
        starts: Vec<ButtonName>,
    },
    Refused(Control),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RingPushVector {
    id: String,
    source: String,
    entries: Vec<String>,
    before: Before,
    pose: PoseTable,
    grant: RingGrant,
    after: KnockbackTable,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RingGrant {
    Offered(HitTable),
    Absent(vector_file::EmptyTable),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JumpHistory {
    id: String,
    source: String,
    entries: Vec<String>,
    before: HistoryTable,
    input: DrawInput,
    after: HistoryTable,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryTable {
    frames: u16,
    last_draw_held: JumpButton,
    handover: FrameBefore,
}

impl HistoryTable {
    const fn model(&self) -> DrawnJumpHistory {
        DrawnJumpHistory {
            jump_held: JumpHeld {
                frames: Wrapping(self.frames),
                before: self.handover,
            },
            last_draw: self.last_draw_held,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawInput {
    drawn: DrawFrame,
    held: JumpButton,
    pressed: Option<JumpPress>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    entries: Vec<String>,
    rules: Option<RulesTable>,
    #[serde(default)]
    items: Vec<ItemName>,
    world: WorldTable,
    before: Before,
    #[serde(default)]
    lead_in: Vec<FrameTable>,
    pose: PoseTable,
    next_pose: Option<PoseTable>,
    sprite_before_movement: Option<player::pose::Sprite>,
    cinematic_active: Option<player::movement::MovementCinematic>,
    frame: Option<Parity>,
    pad: Vec<ButtonName>,
    jump_pressed: JumpPress,
    #[serde(default)]
    pressed: Vec<ButtonName>,
    animation_ends: Option<EndName>,
    spin_turned_far: Option<player::appearance::SpinTurn>,
    cannon_heading: Option<types::weapons::FiringDirection>,
    previous_cannon_heading: Option<types::weapons::FiringDirection>,
    hit: Option<HitTable>,
    after: After,
}

fn no_cannon_heading(_: Pose) -> Option<types::weapons::FiringDirection> {
    None
}

impl Vector {
    fn movement_frame(&self, step: &Step) -> MovementFrame {
        let items: Set<Item> = self.items.iter().map(|item| item.model()).collect();
        MovementFrame {
            view_left: Wrapping(0),
            getaway_slowdown: player::movement::GetawaySlowdown::NONE,
            getaway_carry: ZERO,
            sprite_before_movement: self.sprite_before_movement.unwrap_or(Sprite::Plain),
            cinematic: self
                .cinematic_active
                .unwrap_or(player::movement::MovementCinematic::Inactive),
            pad: step.pad,
            pressed: step.pressed,
            items: items.into(),
            spin_turn: step.spin_turned_far,
            elevator: self
                .world
                .elevator_moving
                .unwrap_or(player::movement::ElevatorMotion::Held),
            parity: self.frame.unwrap_or(Parity::Even),
            animation_ends: step.animation_ends,
        }
    }

    fn checked(&self) -> FrameTable {
        FrameTable {
            pose: self.pose.clone(),
            pad: self.pad.clone(),
            jump_pressed: self.jump_pressed,
            pressed: self.pressed.clone(),
            animation_ends: self.animation_ends,
            spin_turned_far: self.spin_turned_far,
            cannon_heading: self.cannon_heading,
            previous_cannon_heading: self.previous_cannon_heading,
            hit: self.hit,
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct HitTable {
    side: Side,
    time: PushTime,
}

impl HitTable {
    const fn model(self) -> Hit {
        Hit {
            side: self.side,
            push: self.time.frames,
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(try_from = "u8")]
struct PushTime {
    frames: PushFrames,
}

impl TryFrom<u8> for PushTime {
    type Error = String;

    fn try_from(frames: u8) -> Result<Self, String> {
        match PushFrames::new(frames) {
            Some(checked) => Ok(Self { frames: checked }),
            None => Err(format!("a push time of {frames} frames, past 45")),
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct KnockbackTable {
    time: PushTime,
    side: Side,
    push: PushName,
}

impl KnockbackTable {
    fn model(self) -> Knockback {
        Knockback {
            time_left: self.time.frames,
            side: self.side,
            push: self.push.model(),
        }
    }
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct AfterKnockback {
    time: Option<PushTime>,
    side: Option<Side>,
    push: Option<PushName>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct FrameTable {
    pose: PoseTable,
    pad: Vec<ButtonName>,
    jump_pressed: JumpPress,
    #[serde(default)]
    pressed: Vec<ButtonName>,
    animation_ends: Option<EndName>,
    spin_turned_far: Option<player::appearance::SpinTurn>,
    cannon_heading: Option<types::weapons::FiringDirection>,
    previous_cannon_heading: Option<types::weapons::FiringDirection>,
    hit: Option<HitTable>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PoseStep {
    id: String,
    source: String,
    entries: Vec<String>,
    #[serde(default)]
    items: Vec<ItemName>,
    pose: PoseTable,
    pad: Vec<ButtonName>,
    jump_pressed: JumpPress,
    #[serde(default)]
    pressed: Vec<ButtonName>,
    speed_x: Option<Signed>,
    support: Option<PoseSupport>,
    met: MetName,
    ordinary: Option<OrdinaryTable>,
    after: StepAfter,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OrdinaryTable {
    pose: Option<PoseTable>,
    effects: Option<Vec<Effect>>,
    aim_step: Option<AimStep>,
}

#[derive(Clone, PartialEq, Eq)]
struct OrdinaryObservation {
    pose: Pose,
    effects: Vec<Effect>,
    aim_step: AimStep,
}

impl fmt::Debug for OrdinaryObservation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("")
            .field(&self.pose)
            .field(&self.effects)
            .field(&self.aim_step)
            .finish()
    }
}

impl OrdinaryTable {
    fn expected(&self) -> Option<OrdinaryObservation> {
        let pose = self.pose.as_ref()?.pose();
        let effects = self.effects.clone().expect("a proposal lists its effects");
        let aim_step = self.aim_step.expect("a proposal gives its aim step");
        Some(OrdinaryObservation {
            pose,
            effects,
            aim_step,
        })
    }
}

impl PoseStep {
    fn support(&self, met: Option<Met>) -> PoseSupport {
        match self.support {
            Some(support) => support,
            None => met_support(self.pose.action, met),
        }
    }
}

fn met_support(action: ActionName, met: Option<Met>) -> PoseSupport {
    if met == Some(Met::NoFloor)
        || met != Some(Met::Floor)
            && matches!(
                action,
                ActionName::Jumping
                    | ActionName::Spinning
                    | ActionName::Falling
                    | ActionName::WallJumping
            )
    {
        PoseSupport::Airborne
    } else {
        PoseSupport::Grounded
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StepAfter {
    pose: PoseTable,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct RulesTable {
    speed_cap: Option<SpeedCapName>,
    dash_gain: Option<Fixed>,
    aim_step: Option<Fixed>,
    elevator_descent: Option<Fixed>,
    jump_speed: Option<Fixed>,
    ground_pull: Option<Fixed>,
    crouch_lowers: Option<Fixed>,
    gravity: Option<Fixed>,
    wall_reach: Option<Fixed>,
    small_body: Option<u16>,
    bounce_threshold: Option<u16>,
    move_limit: Option<u16>,
    push_rise: Option<Fixed>,
    push_gain: Option<Fixed>,
    push_brake: Option<Fixed>,
    push_top: Option<Fixed>,
    leap_gain: Option<Fixed>,
    leap_top: Option<Fixed>,
}

impl RulesTable {
    fn applied(&self, rules: MovementRules) -> MovementRules {
        let jump = rules.jump;
        MovementRules {
            dash_gain: fixed_or(self.dash_gain, rules.dash_gain),
            aim_step: fixed_or(self.aim_step, rules.aim_step),
            elevator_descent: fixed_or(self.elevator_descent, rules.elevator_descent),
            jump: WithItem {
                without: fixed_or(self.jump_speed, jump.without),
                ..jump
            },
            ground_pull: fixed_or(self.ground_pull, rules.ground_pull),
            crouch_lowers: fixed_or(self.crouch_lowers, rules.crouch_lowers),
            gravity: fixed_or(self.gravity, rules.gravity),
            wall_reach: fixed_or(self.wall_reach, rules.wall_reach),
            push_rise: fixed_or(self.push_rise, rules.push_rise),
            push: Limits {
                step: fixed_or(self.push_gain, rules.push.step),
                top: fixed_or(self.push_top, rules.push.top),
            },
            push_brake: fixed_or(self.push_brake, rules.push_brake),
            leap: Limits {
                step: fixed_or(self.leap_gain, rules.leap.step),
                top: fixed_or(self.leap_top, rules.leap.top),
            },
            small_body: px_or(self.small_body, rules.small_body),
            bounce_threshold: px_or(self.bounce_threshold, rules.bounce_threshold),
            move_limit: px_or(self.move_limit, rules.move_limit),
            speed_cap: match self.speed_cap {
                Some(name) => name.model(),
                None => rules.speed_cap,
            },
            ..rules
        }
    }
}

fn fixed_or(given: Option<Fixed>, base: Fixed) -> Fixed {
    given.unwrap_or(base)
}

const fn px_or(given: Option<u16>, base: Px) -> Px {
    match given {
        Some(pixels) => Wrapping(pixels),
        None => base,
    }
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct PoseTable {
    body: Body,
    action: ActionName,
    facing: Facing,
    radius: Option<[u16; 2]>,
    aim: Option<Aim>,
    gun: Option<Gun>,
    turn: Option<Turn>,
    landed_from: Option<LandedFrom>,
    legs: Option<Legs>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct WorldTable {
    floor_top: Option<u32>,
    wall_right: Option<u32>,
    ceiling_bottom: Option<u32>,
    slope_floor: Option<Repeated<SlopeTable>>,
    slope_ceiling: Option<SlopeTable>,
    solid_block: Option<[u16; 2]>,
    stepped: Option<SteppedTable>,
    enemy: Option<EnemyTable>,
    #[serde(default)]
    enemies: Vec<EnemyTable>,
    elevator_moving: Option<player::movement::ElevatorMotion>,
    #[serde(default)]
    cells: Vec<CellTable>,
    #[serde(default)]
    refused: Vec<[u16; 2]>,
}

#[derive(Deserialize, Clone)]
#[serde(untagged)]
enum Repeated<T> {
    One(T),
    More(Vec<T>),
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct SlopeTable {
    block: [u16; 2],
    surface: [u16; 16],
    factor: Option<types::SlopeFactor>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct SteppedTable {
    block: [u16; 2],
    quarters: [[types::Quarter; 2]; 2],
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct EnemyTable {
    centre: [u16; 2],
    radius: [u16; 2],
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct CellTable {
    block: [u16; 2],
    kind: CellKind,
    answer: AnswerName,
    names: Option<[u16; 2]>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Before {
    position: [Fixed; 2],
    speed_x: Option<Signed>,
    dash: Option<Fixed>,
    speed_y: Option<Signed>,
    #[serde(default)]
    bounces: u8,
    falling: Option<VerticalFall>,
    #[serde(default)]
    jump_held: u16,
    handover: Option<FrameBefore>,
    dashing: Option<Dashing>,
    knockback: Option<KnockbackTable>,
    motion: Option<MotionName>,
    vertical_motion: Option<VerticalPermission>,
}

impl Before {
    fn knockback(&self) -> Knockback {
        let Some(table) = self.knockback else {
            return Knockback::spent(Side::Right);
        };
        table.model()
    }
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct After {
    seated: Option<Seat>,
    floor_response: Option<ExpectedFloor>,
    touchdown_requests: Option<Vec<TouchdownCueName>>,
    touchdown_graphics: Option<TouchdownGraphics>,
    pending_aim: Option<Observation<types::weapons::FiringDirection>>,
    position: Option<[Fixed; 2]>,
    position_after_moves: Option<[Fixed; 2]>,
    travelled: Option<DistanceMap>,
    position_x: Option<Fixed>,
    speed_x: Option<Signed>,
    speed_y: Option<Signed>,
    dash: Option<Fixed>,
    bounces: Option<u8>,
    pose: Option<PoseTable>,
    jump_held: Option<u16>,
    handover: Option<FrameBefore>,
    placed: Option<Observation<Fixed>>,
    rising: Option<types::motion::Ascent>,
    skidding: Option<player::movement::Skid>,
    reached: Option<Vec<TouchTable>>,
    inside: Option<Vec<InsideTable>>,
    wall_test: Option<WallTestName>,
    dashing: Option<Dashing>,
    dashing_after_moves: Option<player::appearance::DashDuringMoves>,
    dash_began: Option<player::appearance::DashStart>,
    dash_lost: Option<player::appearance::DashEnd>,
    handed_over: Option<player::movement::AnimationHandover>,
    heading_down: Option<player::appearance::DrawVerticalHeading>,
    moved_speed_y: Option<Signed>,
    knockback: Option<AfterKnockback>,
    falling: Option<VerticalFall>,
    motion: Option<MotionName>,
    refused: Option<RefusedTable>,
}

impl After {
    fn expected_state(&self) -> ExpectedState {
        let k = self.knockback.as_ref();
        ExpectedState {
            x: self.position.map(|[x, _]| x).or(self.position_x),
            y: self.position.map(|[_, y]| y),
            pose: self.pose.as_ref().map(PoseTable::pose),
            speed_x: self.speed_x,
            dash: self.dash,
            speed_y: self.speed_y,
            bounces: self.bounces,
            dashing: self.dashing,
            falling: self.falling,
            motion: self.motion,
            seated: self.seated,
            jump_held: self.jump_held,
            handover: self.handover,
            knockback_time: k.and_then(|knockback| knockback.time),
            knockback_side: k.and_then(|knockback| knockback.side),
            knockback_push: k.and_then(|knockback| knockback.push),
            ..ExpectedState::default()
        }
    }
}

#[derive(Deserialize, Clone)]
#[serde(untagged)]
enum RefusedTable {
    Span(RefusedSpan),
    Touch(RefusedTouch),
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct RefusedSpan {
    span: SpanTable,
    cell: [u16; 2],
    reason: Refusal,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct SpanTable {
    first: [u16; 2],
    way: SpanWayName,
    length: u16,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct RefusedTouch {
    touch: TouchTable,
    reason: Refusal,
}

impl RefusedTable {
    fn show(&self) -> String {
        match self {
            Self::Span(RefusedSpan { span, cell, reason }) => format!(
                "span [{}, {}] {:?} {}, cell [{}, {}], {reason:?}",
                span.first[0], span.first[1], span.way, span.length, cell[0], cell[1]
            ),
            Self::Touch(RefusedTouch { touch, reason }) => format!(
                "touch [{}, {}] {:?}, {reason:?}",
                touch.cell[0], touch.cell[1], touch.way
            ),
        }
    }
}

fn show_refused(refused: &Refused<Refusal>) -> String {
    let reason = refused.reason;
    match refused.question {
        Question::Span { span, cell } => format!(
            "span [{}, {}] {:?} {}, cell [{}, {}], {reason:?}",
            span.first.x(),
            span.first.y(),
            SpanWayName::of(span.way),
            span.length.get(),
            cell.x(),
            cell.y()
        ),
        Question::Touch(touch) => format!(
            "touch [{}, {}] {:?}, {reason:?}",
            touch.cell.x,
            touch.cell.y,
            WayName::of(touch.way)
        ),
    }
}

#[derive(Deserialize, Clone)]
#[serde(untagged)]
enum ExpectedFloor {
    None(NoFloorResponse),
    Response(FloorTable),
}

#[derive(Deserialize, Clone)]
enum NoFloorResponse {
    None,
}

#[derive(Deserialize, Clone, Debug)]
enum FloorKindName {
    UprightTouchdown,
    BallSettles,
    SpringHop,
    Rebound,
    ChangingBodyStops,
    TurningStops,
    GroundedBallStops,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct FloorTable {
    kind: FloorKindName,
    speed: Signed,
    bounces: Option<u8>,
}

impl ExpectedFloor {
    fn show(&self) -> String {
        match self {
            Self::None(_) => "None".to_owned(),
            Self::Response(r) => format!("{:?} {:?} {}", r.kind, r.bounces, r.speed.show()),
        }
    }
}

fn show_floor(response: Option<player::movement::FloorResponse>) -> String {
    use player::movement::FloorResponseKind;

    let Some(floor) = response else {
        return "None".to_owned();
    };
    let kind = match floor.kind {
        FloorResponseKind::UprightTouchdown => FloorKindName::UprightTouchdown,
        FloorResponseKind::BallSettles => FloorKindName::BallSettles,
        FloorResponseKind::SpringHop => FloorKindName::SpringHop,
        FloorResponseKind::Rebound(_) => FloorKindName::Rebound,
        FloorResponseKind::ChangingBodyStops => FloorKindName::ChangingBodyStops,
        FloorResponseKind::TurningStops => FloorKindName::TurningStops,
        FloorResponseKind::GroundedBallStops => FloorKindName::GroundedBallStops,
    };
    let count = match floor.kind {
        FloorResponseKind::Rebound(ball) => Some(bounces(ball)),
        FloorResponseKind::UprightTouchdown
        | FloorResponseKind::BallSettles
        | FloorResponseKind::SpringHop
        | FloorResponseKind::ChangingBodyStops
        | FloorResponseKind::TurningStops
        | FloorResponseKind::GroundedBallStops => None,
    };
    format!("{kind:?} {count:?} {}", speed_y(floor.speed.0).show())
}

#[derive(Clone, Copy, Deserialize)]
enum TouchdownCueName {
    SpinEnded,
    ScrewAttackEnded,
    Landed,
    SamusLandedHard,
}

fn expected_sound(identity: TouchdownCueName) -> EffectOffer {
    match identity {
        TouchdownCueName::SpinEnded => {
            EffectOffer::new(CueId::SpinEnded, EffectOccasion::Touchdown)
        }
        TouchdownCueName::ScrewAttackEnded => EffectOffer::usual(CueId::ScrewAttackEnded),
        TouchdownCueName::Landed => EffectOffer::usual(CueId::Land),
        TouchdownCueName::SamusLandedHard => EffectOffer::usual(CueId::HardLand),
    }
}

fn compared_new_outputs(after: &After, outcome: &Outcome) -> Vec<Compared> {
    Vec::from([
        Compared::new(
            "floor_response",
            after.floor_response.as_ref().map(ExpectedFloor::show),
            show_floor(outcome.floor_response),
        ),
        compared_touchdown_requests(after, &outcome.touchdown_requests),
        part(
            "touchdown_graphics",
            after.touchdown_graphics,
            outcome.touchdown_graphics,
            debug_value,
        ),
    ])
}

fn expected_sounds_text(list: &[TouchdownCueName]) -> String {
    format!(
        "{:?}",
        list.iter().copied().map(expected_sound).collect::<Vec<_>>()
    )
}

fn compared_touchdown_requests(after: &After, offers: &[EffectOffer]) -> Compared {
    Compared::new(
        "touchdown_requests",
        after
            .touchdown_requests
            .as_deref()
            .map(expected_sounds_text),
        format!("{offers:?}"),
    )
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct TouchTable {
    cell: [u16; 2],
    way: WayName,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct InsideTable {
    cell: [u16; 2],
    point: InsidePoint,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct DistanceMap {
    left: Signed,
    right: Signed,
    up: Signed,
    down: Signed,
}

impl DistanceMap {
    fn model(&self) -> DirectionalTravels {
        travels([self.down, self.left, self.right, self.up])
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DistanceHistory {
    id: String,
    source: String,
    entries: Vec<String>,
    before: DistanceMap,
    refresh: TravelRefresh,
    travels: Vec<MeasuredTravel>,
    after: DistanceMap,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MeasuredTravel {
    kind: TravelKindName,
    direction: DirectionName,
    accepted: Signed,
}

#[derive(Deserialize)]
enum TravelKindName {
    Walk,
    Vertical,
    AimStep,
    Placement,
    Look,
}

impl TravelKindName {
    fn model(&self) -> TravelKind {
        match self {
            Self::Walk => TravelKind::Walk,
            Self::Vertical => TravelKind::Vertical,
            Self::AimStep => TravelKind::AimStep,
            Self::Placement => TravelKind::Placement,
            Self::Look => TravelKind::Look,
        }
    }
}

#[derive(Deserialize)]
enum DirectionName {
    Down,
    Left,
    Right,
    Up,
}

impl DirectionName {
    fn model(&self) -> Heading {
        match self {
            Self::Down => Heading::Down,
            Self::Left => Heading::Left,
            Self::Right => Heading::Right,
            Self::Up => Heading::Up,
        }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Sign {
    Positive,
    Negative,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Signed {
    sign: Sign,
    size: Fixed,
}

const STILL: Signed = Signed {
    sign: Sign::Positive,
    size: ZERO,
};

impl Signed {
    fn value(self) -> Fixed {
        if self.sign == Sign::Negative {
            -self.size
        } else {
            self.size
        }
    }

    fn show(self) -> String {
        let sign = if self.sign == Sign::Negative && self.size != ZERO {
            '-'
        } else {
            '+'
        };
        format!("{sign}{}", show(self.size))
    }
}

#[derive(Deserialize, Clone, Copy)]
enum Observation<T> {
    Absent,
    Present(T),
}

impl<T> From<Observation<T>> for Option<T> {
    fn from(observation: Observation<T>) -> Self {
        match observation {
            Observation::Absent => None,
            Observation::Present(value) => Some(value),
        }
    }
}

#[derive(serde::Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct AimCheckpoint {
    aim: Option<types::weapons::FiringDirection>,
}

fn show_aim(aim: Option<types::weapons::FiringDirection>) -> String {
    let Some(direction) = aim else {
        return "None".to_owned();
    };
    format!("{direction:?}")
}

#[derive(Deserialize, Clone, Copy)]
enum ActionName {
    AgainstWall,
    Crouching,
    Falling,
    Jumping,
    Landing,
    Leaping,
    Moonwalking,
    Morphing,
    Recoiling,
    Rolling,
    Running,
    Spinning,
    StandingUp,
    Still,
    TakingOff,
    Turning,
    Unmorphing,
    WallJumping,
}

impl ActionName {
    fn model(self, turn: Turn, landed_from: Option<LandedFrom>) -> Action {
        match self {
            Self::AgainstWall => Action::AgainstWall,
            Self::Crouching => Action::Crouching,
            Self::Falling => Action::Falling,
            Self::Jumping => Action::Jumping,
            Self::Landing => Action::Landing(landed_from.expect("a landing's landed_from")),
            Self::Leaping => Action::Leaping,
            Self::Moonwalking => Action::Moonwalking,
            Self::Morphing => Action::Morphing,
            Self::Recoiling => Action::Recoiling,
            Self::Rolling => Action::Rolling,
            Self::Running => Action::Running,
            Self::Spinning => Action::Spinning,
            Self::StandingUp => Action::StandingUp,
            Self::Still => Action::Still,
            Self::TakingOff => Action::TakingOff,
            Self::Turning => Action::Turning(turn),
            Self::Unmorphing => Action::Unmorphing,
            Self::WallJumping => Action::WallJumping,
        }
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum PushName {
    None,
    Down,
    Up,
}

impl PushName {
    const fn model(self) -> Option<Push> {
        match self {
            Self::None => None,
            Self::Down => Some(Push::Down),
            Self::Up => Some(Push::Up),
        }
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum MotionName {
    Follows,
    CarriesOn,
    Skids,
}

struct RunDirection {
    way: Side,
    carry: Carry,
}

impl MotionName {
    fn model(self, ahead: Side) -> RunDirection {
        match self {
            Self::Follows => RunDirection {
                way: ahead,
                carry: Carry::FollowsPad,
            },
            Self::CarriesOn => RunDirection {
                way: ahead,
                carry: Carry::CarriesOn,
            },
            Self::Skids => RunDirection {
                way: match ahead {
                    Side::Left => Side::Right,
                    Side::Right => Side::Left,
                },
                carry: Carry::CarriesOn,
            },
        }
    }

    fn of(run: &Run, ahead: Side) -> Self {
        match run.carry {
            Carry::FollowsPad => Self::Follows,
            Carry::CarriesOn => Self::carrying(run.way, ahead),
        }
    }

    fn carrying(way: Side, ahead: Side) -> Self {
        if way == ahead {
            Self::CarriesOn
        } else {
            Self::Skids
        }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
enum ButtonName {
    AimDown,
    AimUp,
    Down,
    Jump,
    Left,
    Right,
    Run,
    Shoot,
    Up,
}

impl ButtonName {
    const fn model(self) -> Buttons {
        match self {
            Self::Run => button::RUN,
            Self::Jump => button::JUMP,
            Self::Shoot => button::SHOOT,
            Self::Left => button::LEFT,
            Self::Right => button::RIGHT,
            Self::Up => button::UP,
            Self::Down => button::DOWN,
            Self::AimUp => button::AIM_UP,
            Self::AimDown => button::AIM_DOWN,
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
enum ItemName {
    Bombs,
    GrappleBeam,
    GravitySuit,
    HiJumpBoots,
    MorphBall,
    ScrewAttack,
    SpaceJump,
    SpeedBooster,
    SpringBall,
    VariaSuit,
    XRayScope,
}

impl ItemName {
    const fn model(self) -> Item {
        match self {
            Self::Bombs => Item::Bombs,
            Self::GrappleBeam => Item::GrappleBeam,
            Self::GravitySuit => Item::GravitySuit,
            Self::HiJumpBoots => Item::HiJumpBoots,
            Self::MorphBall => Item::MorphBall,
            Self::ScrewAttack => Item::ScrewAttack,
            Self::SpaceJump => Item::SpaceJump,
            Self::SpeedBooster => Item::SpeedBooster,
            Self::SpringBall => Item::SpringBall,
            Self::VariaSuit => Item::VariaSuit,
            Self::XRayScope => Item::XRayScope,
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
enum SpeedCapName {
    Wordwise,
    Exact,
}

impl SpeedCapName {
    const fn model(self) -> SpeedCap {
        match self {
            Self::Wordwise => SpeedCap::Wordwise,
            Self::Exact => SpeedCap::Exact,
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
enum CellKind {
    DoorToRoom,
    DoorToNowhere,
    Spikes,
    AirWithSpikes,
    BreaksToShots,
    HoldsGrapple,
    ShotAir,
    BreaksToBombs,
    BombedAir,
    ReactingBlock,
    ReactingAir,
    StandIn,
}

impl CellKind {
    const fn model(self, names: Option<GridCell>) -> Block {
        match self {
            Self::DoorToRoom
            | Self::AirWithSpikes
            | Self::ShotAir
            | Self::BombedAir
            | Self::ReactingAir => Block::Air,
            Self::DoorToNowhere | Self::Spikes | Self::BreaksToShots | Self::HoldsGrapple => {
                Block::Solid
            }
            Self::BreaksToBombs | Self::ReactingBlock => Block::Answered,
            Self::StandIn => Block::StandsFor(names),
        }
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
enum AnswerName {
    Solid,
    Air,
    Refused,
}

#[derive(Deserialize, Clone, Copy)]
enum EndName {
    End,
    EndUnlessJump,
}

impl EndName {
    const fn model(self) -> ClipEnd {
        match self {
            Self::End => ClipEnd::End,
            Self::EndUnlessJump => ClipEnd::EndUnlessJump,
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum MetName {
    AnimationEnd,
    EndUnlessJump,
    Floor,
    NoFloor,
    Nothing,
    Wall,
    WallKick,
}

enum PoseStimulus {
    Contact(Met),
    Animation(ClipEnd),
    Neither,
}

impl PoseStimulus {
    const fn contact(&self) -> Option<Met> {
        match self {
            &Self::Contact(met) => Some(met),
            Self::Animation(_) | Self::Neither => None,
        }
    }

    const fn animation_end(&self) -> Option<ClipEnd> {
        match self {
            &Self::Animation(end) => Some(end),
            Self::Contact(_) | Self::Neither => None,
        }
    }
}

impl MetName {
    const fn stimulus(self) -> PoseStimulus {
        match self {
            Self::AnimationEnd => PoseStimulus::Animation(ClipEnd::End),
            Self::EndUnlessJump => PoseStimulus::Animation(ClipEnd::EndUnlessJump),
            Self::Floor => PoseStimulus::Contact(Met::Floor),
            Self::NoFloor => PoseStimulus::Contact(Met::NoFloor),
            Self::Nothing => PoseStimulus::Neither,
            Self::Wall => PoseStimulus::Contact(Met::Wall),
            Self::WallKick => PoseStimulus::Contact(Met::WallKick),
        }
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum WayName {
    Down,
    Left,
    Look,
    Right,
    Up,
}

impl WayName {
    const fn of(way: Way) -> Self {
        match way {
            Way::Move(Heading::Down) => Self::Down,
            Way::Move(Heading::Left) => Self::Left,
            Way::Move(Heading::Right) => Self::Right,
            Way::Move(Heading::Up) => Self::Up,
            Way::Look => Self::Look,
        }
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum SpanWayName {
    Down,
    Left,
    Right,
}

impl SpanWayName {
    const fn of(way: SpanWay) -> Self {
        match way {
            SpanWay::Down => Self::Down,
            SpanWay::Left => Self::Left,
            SpanWay::Right => Self::Right,
        }
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum WallTestName {
    Kicked,
    Neither,
    Readied,
}

impl WallTestName {
    const fn of(test: WallTest) -> Self {
        match test {
            WallTest::Kicked => Self::Kicked,
            WallTest::Neither => Self::Neither,
            WallTest::Readied => Self::Readied,
        }
    }
}

fn buttons(names: &[ButtonName]) -> Buttons {
    names
        .iter()
        .fold(Buttons::default(), |pad, b| pad.union(b.model()))
}

const fn px_pair([x, y]: [u16; 2]) -> Pair<Px> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

#[derive(Clone, Copy)]
struct SizedPose {
    pose: Pose,
    radius: Radius,
}

impl PoseTable {
    fn pose(&self) -> Pose {
        Pose {
            body: self.body,
            action: self
                .action
                .model(self.turn.unwrap_or(Turn::Ground), self.landed_from),
            facing: self.facing,
            aim: self.aim.unwrap_or(Aim::Forward),
            gun: self.gun.unwrap_or(Gun::Stowed),
            legs: self.legs.unwrap_or(Legs::Together),
        }
    }

    fn sized(&self) -> SizedPose {
        let radius = self.radius.expect("a vector's pose gives its radius");
        SizedPose {
            pose: self.pose(),
            radius: px_pair(radius),
        }
    }
}

struct Room {
    floor_top: Option<u32>,
    wall_right: Option<u32>,
    ceiling_bottom: Option<u32>,
    blocks: Vec<SpanCell>,
    through: Vec<Cell>,
    refused: Vec<Cell>,
    unanswered: Vec<Cell>,
    enemies: Vec<Hitbox>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum Refusal {
    Outside,
    Unanswered,
}

impl Room {
    fn answer(&self, cell: Cell) -> Result<Block, Refusal> {
        if self.refused.contains(&cell) {
            Err(Refusal::Outside)
        } else {
            Ok(self.block(cell))
        }
    }

    fn block(&self, cell: Cell) -> Block {
        match self.blocks.iter().find(|answer| answer.cell == cell) {
            Some(answer) => answer.block,
            None => self.face_block(cell),
        }
    }

    fn face_block(&self, cell: Cell) -> Block {
        if is_from_face(cell.y, self.floor_top)
            || is_from_face(cell.x, self.wall_right)
            || is_above_face(cell.y, self.ceiling_bottom)
        {
            Block::Solid
        } else {
            Block::Air
        }
    }
}

impl Room {
    fn passage(&self, cell: Cell) -> types::TouchPassage {
        if self.through.contains(&cell) {
            types::TouchPassage::Open
        } else {
            types::TouchPassage::Blocked
        }
    }
}

fn is_from_face(index: u16, face: Option<u32>) -> bool {
    matches!(face, Some(surface) if u32::from(index).wrapping_mul(16) >= surface)
}

fn is_above_face(index: u16, face: Option<u32>) -> bool {
    matches!(face, Some(surface) if u32::from(index).wrapping_add(1).wrapping_mul(16) <= surface)
}

impl World for Room {
    type Reason = Refusal;

    fn span_cell(&self, span: Span, number: usize) -> Result<SpanCell, Refusal> {
        let cell = span.geometric_cells().nth(number).unwrap().into();
        self.answer(cell).map(|block| SpanCell { cell, block })
    }
    fn lets_through(&self, cell: Cell, _: Way) -> Result<types::TouchPassage, Refusal> {
        if self.unanswered.contains(&cell) {
            Err(Refusal::Unanswered)
        } else {
            Ok(self.passage(cell))
        }
    }
    fn solid_enemies(&self) -> &[Hitbox] {
        &self.enemies
    }
}

const fn corner([x, y]: [u16; 2]) -> Cell {
    Cell {
        x: x / 16,
        y: y / 16,
    }
}

fn slope_depth(n: u16, faces: SlopeFaces) -> Wrapping<u16> {
    assert_eq!(n.min(17), n, "surface row {n}");
    Wrapping(if faces == SlopeFaces::Ceiling && n <= 15 {
        15_u16.saturating_sub(n)
    } else {
        n
    })
}

const WHOLE_SLOPE_FACTOR: types::SlopeFactor = types::SlopeFactor(0x100);

fn slope(table: &SlopeTable, faces: SlopeFaces) -> SpanCell {
    let depth = table.surface.map(|n| slope_depth(n, faces));
    let factor = table.factor.unwrap_or(WHOLE_SLOPE_FACTOR);
    SpanCell {
        cell: corner(table.block),
        block: Block::Slope(Slope {
            faces,
            depth,
            factor,
        }),
    }
}

fn stepped(table: &SteppedTable) -> SpanCell {
    SpanCell {
        cell: corner(table.block),
        block: Block::Stepped(table.quarters),
    }
}

fn table_cell(c: &CellTable) -> SpanCell {
    let names = c.names.map(|n| GridCell::holding(px_pair(n)));
    SpanCell {
        cell: corner(c.block),
        block: c.kind.model(names),
    }
}

fn room(world: &WorldTable) -> Room {
    let answering = |answer: AnswerName| {
        world
            .cells
            .iter()
            .filter(move |c| c.answer == answer)
            .map(|c| corner(c.block))
            .collect()
    };
    Room {
        floor_top: world.floor_top,
        wall_right: world.wall_right,
        ceiling_bottom: world.ceiling_bottom,
        blocks: world_blocks(world),
        through: answering(AnswerName::Air),
        refused: world.refused.iter().map(|&cell| corner(cell)).collect(),
        unanswered: answering(AnswerName::Refused),
        enemies: world_enemies(world),
    }
}

fn world_blocks(world: &WorldTable) -> Vec<SpanCell> {
    let cells = world.cells.iter().map(table_cell);
    let floors = match &world.slope_floor {
        Some(Repeated::One(one)) => core::slice::from_ref(one),
        Some(Repeated::More(more)) => more.as_slice(),
        None => &[],
    };
    cells
        .chain(floors.iter().map(|s| slope(s, SlopeFaces::Floor)))
        .chain(
            world
                .slope_ceiling
                .iter()
                .map(|s| slope(s, SlopeFaces::Ceiling)),
        )
        .chain(world.solid_block.map(|b| SpanCell {
            cell: corner(b),
            block: Block::Solid,
        }))
        .chain(world.stepped.iter().map(stepped))
        .collect()
}

fn world_enemies(world: &WorldTable) -> Vec<Hitbox> {
    world
        .enemy
        .iter()
        .chain(&world.enemies)
        .map(|e| Hitbox {
            centre: px_pair(e.centre),
            radius: px_pair(e.radius),
        })
        .collect()
}

fn start(before: &Before, pose: Pose) -> Samus {
    let speed_x = before.speed_x.unwrap_or(STILL);
    let speed_y = before.speed_y.unwrap_or(STILL);
    let [x, y] = before.position;
    let modelled = model_bounces(before.bounces);
    assert_ne!(modelled, None, "bounces {}, past 2", before.bounces);
    let bounces = modelled.expect("bounces up to 2");
    let facing = Side::of(pose.facing);
    let knockback = before.knockback();
    let motion = start_motion(before.motion, pushes(pose, knockback), speed_x, facing);
    let RunDirection { way, carry } = motion.model(facing);
    let phase = start_phase(before, pose, speed_y);
    let jump_held = JumpHeld {
        frames: Wrapping(before.jump_held),
        before: before.handover.unwrap_or(FrameBefore::Other),
    };
    Samus {
        position: Position { x, y },
        run: Run {
            speed: speed_x.size,
            way,
            carry,
            dash: before.dash.unwrap_or(ZERO),
            dashing: before.dashing.unwrap_or(Dashing::Off),
        },
        vertical: Vertical {
            speed: speed_y.value(),
            phase,
            bounces,
        },
        pose,
        choices: Choices::starting_in(pose),
        seat: Seat::Unseated,
        jump_held,
        knockback,
        getaway: Getaway::Idle,
        getaway_release_speed: None,
        pending_proposal: None,
    }
}

fn start_motion(
    given: Option<MotionName>,
    pushed: Option<Side>,
    speed_x: Signed,
    facing: Side,
) -> MotionName {
    if let Some(points) = pushed.filter(|_| speed_x.size != ZERO) {
        assert_eq!(
            speed_x.sign == Sign::Negative,
            points == Side::Left,
            "a push's pose: speed_x points its side"
        );
    }
    match (given, pushed) {
        (Some(motion), _) => motion,
        (None, Some(_)) => MotionName::Follows,
        (None, None) => unpushed_motion(speed_x, facing),
    }
}

fn unpushed_motion(speed_x: Signed, facing: Side) -> MotionName {
    let way = if speed_x.size == ZERO {
        facing
    } else {
        match speed_x.sign {
            Sign::Negative => Side::Left,
            Sign::Positive => Side::Right,
        }
    };
    if way == facing {
        MotionName::Follows
    } else {
        MotionName::Skids
    }
}

const fn is_airborne_action(action: Action) -> bool {
    matches!(
        action,
        Action::TakingOff
            | Action::Jumping
            | Action::Spinning
            | Action::Falling
            | Action::WallJumping
            | Action::Leaping
            | Action::Turning(Turn::Jump | Turn::Fall)
    )
}

fn start_phase(before: &Before, pose: Pose, speed_y: Signed) -> Phase {
    let moving_phase = if is_airborne_action(pose.action) {
        Phase::Falling
    } else {
        settled_phase(before.falling.unwrap_or(VerticalFall::Steady))
    };
    if speed_y.sign == Sign::Negative
        && (is_airborne_action(pose.action) || pose.action == Action::Recoiling)
    {
        Phase::Rising
    } else {
        match before
            .vertical_motion
            .unwrap_or(VerticalPermission::MayMove)
        {
            VerticalPermission::NoMotion => Phase::Ground,
            VerticalPermission::MayMove => moving_phase,
        }
    }
}

const fn settled_phase(falling: VerticalFall) -> Phase {
    match falling {
        VerticalFall::Falling => Phase::GroundFalling,
        VerticalFall::Steady => Phase::Ground,
    }
}

const fn model_bounces(count: u8) -> Option<Bounces> {
    match count {
        0 => Some(Bounces::None),
        1 => Some(Bounces::Once),
        2 => Some(Bounces::Twice),
        _ => None,
    }
}

fn pushes(pose: Pose, knockback: Knockback) -> Option<Side> {
    if pose.action == Action::Recoiling {
        Some(knockback.side)
    } else {
        leap_push(pose)
    }
}

fn leap_push(pose: Pose) -> Option<Side> {
    if pose.action == Action::Leaping {
        Some(Side::of(pose.facing.back()))
    } else {
        None
    }
}

struct Step {
    body: SizedPose,
    pad: Buttons,
    pressed: Buttons,
    animation_ends: Option<ClipEnd>,
    spin_turned_far: player::appearance::SpinTurn,
    hit: Option<Hit>,
    headings: FiringHeadings,
}

struct FiringHeadings {
    starting: Option<types::weapons::FiringDirection>,
    ending: Option<types::weapons::FiringDirection>,
}

fn step_of(f: &FrameTable) -> Step {
    let body = f.pose.sized();
    let jump = if f.jump_pressed == JumpPress::Pressed {
        button::JUMP
    } else {
        Buttons::default()
    };
    Step {
        body,
        pad: buttons(&f.pad),
        pressed: buttons(&f.pressed).union(jump),
        animation_ends: f.animation_ends.map(EndName::model),
        spin_turned_far: f
            .spin_turned_far
            .unwrap_or(player::appearance::SpinTurn::NotFarEnough),
        hit: f.hit.map(HitTable::model),
        headings: FiringHeadings {
            starting: f.previous_cannon_heading,
            ending: f.cannon_heading,
        },
    }
}

const fn first_parity(checked: Parity, frames: usize) -> Parity {
    if frames % 2 == 1 {
        checked
    } else {
        other(checked)
    }
}

const fn other(p: Parity) -> Parity {
    match p {
        Parity::Even => Parity::Odd,
        Parity::Odd => Parity::Even,
    }
}

fn body_size(p: Pose, step: &Step, end: Option<SizedPose>, known: &[SizedPose]) -> Option<Radius> {
    Some(step.body)
        .filter(|s| s.pose == p)
        .or_else(|| end.filter(|e| e.pose == p))
        .or_else(|| known.iter().find(|k| k.pose == p).copied())
        .map(|k| k.radius)
}

fn ending(vector: &Vector) -> Option<SizedPose> {
    vector.after.pose.as_ref().map(PoseTable::sized)
}

fn applied_rules(vector: &Vector) -> MovementRules {
    let Some(r) = &vector.rules else {
        return MovementRules::default();
    };
    r.applied(MovementRules::default())
}

fn given_heading(
    p: Pose,
    step: &Step,
    end: Option<SizedPose>,
) -> Option<types::weapons::FiringDirection> {
    if p == step.body.pose {
        step.headings.starting
    } else {
        end.filter(|e| e.pose == p).and(step.headings.ending)
    }
}

enum FrameFailure {
    MissingBody(Pose),
    Unmoved(Unmoved<Refusal>),
}

impl FrameFailure {
    fn show(self, name: &str, n: usize) -> String {
        match self {
            Self::MissingBody(p) => format!("{name}: frame {n} reads the body of {p:?}, not given"),
            Self::Unmoved(Unmoved::Refused(refused)) => {
                let reason = show_refused(&refused);
                format!("{name}: frame {n} refused: {reason}")
            }
            Self::Unmoved(Unmoved::UnknownPose(unknown)) => {
                format!("{name}: frame {n} starts in {unknown:?}")
            }
        }
    }
}

fn run(vector: &Vector) -> Vec<String> {
    let name = format!("{} ({})", vector.id, vector.source);
    let rules = applied_rules(vector);
    let room = room(&vector.world);
    let checked_table = vector.checked();
    let frames = Vec::from_iter(vector.lead_in.iter().chain([&checked_table]).map(step_of));
    let (checked, lead_in) = frames.split_last().expect("a checked frame");
    let mut samus = start(&vector.before, lead_in.first().unwrap_or(checked).body.pose);
    let last_next = vector.next_pose.as_ref().map(PoseTable::sized);
    let after_pose = ending(vector);
    let known = known_poses(&frames, last_next, after_pose);
    let initial_parity = first_parity(vector.frame.unwrap_or(Parity::Even), frames.len());
    let play = Play {
        vector,
        name: &name,
        rules: &rules,
        room: &room,
        known: &known,
        initial_parity,
    };
    let lead_in_result =
        frames
            .array_windows()
            .enumerate()
            .try_fold(Vec::new(), |misses, (n, [step, next])| {
                lead_in_frame(
                    &play,
                    &mut samus,
                    misses,
                    PlayedFrame::new(step, Some(next.body), n),
                )
            });
    let frame = PlayedFrame::new(checked, last_next, lead_in.len());
    match lead_in_result {
        Ok(misses) => checked_frame(&play, &mut samus, misses, frame),
        Err(misses) => misses,
    }
}

fn known_poses(
    frames: &[Step],
    last_next: Option<SizedPose>,
    after_pose: Option<SizedPose>,
) -> Vec<SizedPose> {
    frames
        .iter()
        .map(|frame| frame.body)
        .chain(last_next)
        .chain(after_pose)
        .collect()
}

impl PlayedFrame<'_> {
    const fn new(step: &Step, end: Option<SizedPose>, n: usize) -> PlayedFrame<'_> {
        PlayedFrame { step, end, n }
    }
}

fn lead_in_frame(
    play: &Play<'_>,
    samus: &mut Samus,
    mut misses: Vec<String>,
    frame: PlayedFrame<'_>,
) -> Result<Vec<String>, Vec<String>> {
    match play.frame(samus, frame) {
        Ok(_) => {
            if misses.is_empty() {
                let expected = frame.end.map(|end| end.pose);
                misses.extend(wrong_pose(play.name, frame.n, samus.pose, expected));
            }
            Ok(misses)
        }
        Err(failure) => {
            misses.push(failure.show(play.name, frame.n));
            Err(misses)
        }
    }
}

fn checked_frame(
    play: &Play<'_>,
    samus: &mut Samus,
    mut misses: Vec<String>,
    frame: PlayedFrame<'_>,
) -> Vec<String> {
    let after = &play.vector.after;
    match play.frame(samus, frame) {
        Ok(outcome) => {
            if misses.is_empty() && ending(play.vector).is_none() {
                let expected = frame.end.map(|end| end.pose);
                misses.extend(wrong_pose(play.name, frame.n, samus.pose, expected));
            }
            misses.extend(mismatches(play.name, after, samus, Ok(&outcome)));
        }
        Err(FrameFailure::Unmoved(Unmoved::Refused(refused))) => {
            misses.extend(mismatches(play.name, after, samus, Err(&refused)));
        }
        Err(failure) => misses.push(failure.show(play.name, frame.n)),
    }
    misses
}

#[derive(Clone, Copy)]
struct PlayedFrame<'run> {
    step: &'run Step,
    end: Option<SizedPose>,
    n: usize,
}

struct Play<'run> {
    vector: &'run Vector,
    name: &'run str,
    rules: &'run MovementRules,
    room: &'run Room,
    known: &'run [SizedPose],
    initial_parity: Parity,
}

impl Play<'_> {
    fn frame(&self, samus: &mut Samus, cut: PlayedFrame) -> Result<Outcome, FrameFailure> {
        let PlayedFrame { step, end, n } = cut;
        let mut missing = None;
        let frame = MovementFrame {
            parity: if n % 2 == 0 {
                self.initial_parity
            } else {
                other(self.initial_parity)
            },
            ..self.vector.movement_frame(step)
        };
        let played = samus
            .moves(player::movement::MovementTurn::new(
                &frame,
                |p| self.body(p, cut, &mut missing),
                self.room,
                self.rules,
            ))
            .and_then(|moves| {
                samus
                    .react(moves, step.hit, |p| given_heading(p, step, end))
                    .map_err(Unmoved::Refused)
            });
        match missing {
            Some(p) => Err(FrameFailure::MissingBody(p)),
            None => played.map_err(FrameFailure::Unmoved),
        }
    }

    fn body(&self, p: Pose, cut: PlayedFrame, missing: &mut Option<Pose>) -> Radius {
        match body_size(p, cut.step, cut.end, self.known) {
            Some(radius) => radius,
            None => {
                let _ = missing.get_or_insert(p);
                cut.step.body.radius
            }
        }
    }
}

fn wrong_pose(name: &str, n: usize, actual: Pose, expected: Option<Pose>) -> Option<String> {
    expected
        .filter(|&e| e != actual)
        .map(|_| format!("{name}: frame {n} ends in pose {actual:?}, expected {expected:?}"))
}

fn show_played(played: Result<&Outcome, &Refused<Refusal>>) -> String {
    let Err(refused) = played else {
        return "none".to_owned();
    };
    show_refused(refused)
}

fn mismatches(
    name: &str,
    after: &After,
    samus: &Samus,
    played: Result<&Outcome, &Refused<Refusal>>,
) -> Vec<String> {
    let mut fields = state_fields(&after.expected_state(), samus);
    fields.push(Compared::new(
        "refused",
        after.refused.as_ref().map(RefusedTable::show),
        show_played(played),
    ));
    if let Ok(outcome) = played {
        fields.extend(frame_outputs(after, outcome));
    }
    fields
        .into_iter()
        .filter_map(|comparison| comparison.mismatch(Some(name)))
        .collect()
}

fn run_pose_step(step: &PoseStep) -> Option<String> {
    assert_ne!(step.entries.len(), 0, "{}: cites no entry", step.id);
    if [&step.pose, &step.after.pose]
        .iter()
        .any(|p| p.radius.is_some())
    {
        Some(format!("{}: a pose step's poses give no radius", step.id))
    } else {
        pose_step_misses(step)
    }
}

fn pose_step_misses(step: &PoseStep) -> Option<String> {
    let start = step.pose.pose();
    let held = buttons(&step.pad);
    let jump = if step.jump_pressed == JumpPress::Pressed {
        button::JUMP
    } else {
        Buttons::default()
    };
    let pressed = buttons(&step.pressed).union(jump);
    let stimulus = step.met.stimulus();
    let met = stimulus.contact();
    let items: Set<Item> = step.items.iter().map(|i| i.model()).collect();
    let moment = Moment {
        pad: held,
        pressed,
        items,
        animation_ends: stimulus.animation_end(),
        speed: step.speed_x.unwrap_or(STILL).size,
        support: step.support(met),
        met,
    };
    let misses: Vec<String> = [
        step.ordinary
            .as_ref()
            .and_then(|ordinary| ordinary_miss(step, &moment, start, ordinary)),
        pose_miss(step, &moment, start),
    ]
    .into_iter()
    .flatten()
    .collect();
    if misses.is_empty() {
        None
    } else {
        Some(misses.join("; "))
    }
}

fn ordinary_miss(
    step: &PoseStep,
    moment: &Moment,
    start: Pose,
    ordinary: &OrdinaryTable,
) -> Option<String> {
    let formed = moment.ordinary_proposal(start).map(|p| p.map(proposed));
    let expected = Ok(ordinary.expected());
    if formed == expected {
        None
    } else {
        Some(format!(
            "{} ({}): ordinary proposal expected {expected:?}, actual {formed:?}",
            step.id, step.source
        ))
    }
}

fn pose_miss(step: &PoseStep, moment: &Moment, start: Pose) -> Option<String> {
    let chosen = moment.next_pose(start);
    let expected = Ok(step.after.pose.pose());
    if chosen == expected {
        None
    } else {
        Some(format!(
            "{} ({}): pose expected {expected:?}, actual {chosen:?}",
            step.id, step.source
        ))
    }
}

fn proposed(c: player::movement::Choice) -> OrdinaryObservation {
    OrdinaryObservation {
        pose: c.pose,
        effects: c.effects.to_vec(),
        aim_step: c.aim_step,
    }
}

fn discovery_step(steps: &vector_file::NonEmpty<PoseStep>) -> &PoseStep {
    let step = steps
        .iter()
        .find(|s| s.id == "R-discovery-ordinary-pose")
        .expect("the discovery release's pose step");
    assert_eq!(step.pad, [], "the release reads a neutral pad");
    assert_eq!(step.pressed, [], "the release reads a neutral pad");
    assert_eq!(
        step.jump_pressed,
        JumpPress::NotPressed,
        "the release reads a neutral pad"
    );
    let met = step.met.stimulus().contact();
    assert_eq!(
        step.support(met),
        PoseSupport::Grounded,
        "she is released on the ground"
    );
    step
}

fn released_samus(step: &PoseStep) -> Samus {
    let pose = step.pose.pose();
    let speed = step.speed_x.expect("her running speed");
    let fresh = Samus::appears(Position { x: ZERO, y: ZERO }, pose.facing).samus;
    assert_eq!(
        fresh.pending_proposal, None,
        "a new actor holds no proposal"
    );
    let fresh_run = fresh.run;
    Samus {
        pose,
        run: Run {
            speed: speed.size,
            way: if speed.sign == Sign::Negative {
                Side::Left
            } else {
                Side::Right
            },
            ..fresh_run
        },
        choices: Choices {
            latest: pose,
            before: Some(Pose {
                action: Action::Still,
                ..pose
            }),
        },
        ..fresh
    }
}

#[test]
fn the_discovery_release_keeps_the_ordinary_proposal_pending() {
    let steps = file().pose_step;
    let step = discovery_step(&steps);
    let expected = step.ordinary.as_ref().expect("a proposal").expected();
    let mut samus = released_samus(step);
    let entered = samus;
    let items: Set<Item> = step.items.iter().map(|i| i.model()).collect();

    let held = buttons(&step.pad);
    let pressed = buttons(&step.pressed);
    let published = samus.hold_ordinary_proposal(held, pressed, items);
    assert_eq!(
        published.map(|p| p.map(proposed)),
        Ok(expected.clone()),
        "published"
    );
    let pending = samus.pending_proposal.expect("the proposal is held");
    assert_eq!(pending.entry(), entered.pose, "the movement entry");
    assert_eq!(
        pending.proposal().map(|p| p.map(proposed)),
        Ok(expected.clone())
    );
    assert_eq!(
        Samus {
            pending_proposal: None,
            ..samus
        },
        entered,
        "pose, motion, choice history and the rest of movement State hold"
    );
    check_held_restores(&samus, &entered, expected);
}

fn check_held_restores(samus: &Samus, entered: &Samus, expected: Option<OrdinaryObservation>) {
    let restored = restored_samus(samus);
    assert_eq!(&restored, samus, "the held State restores whole");
    let kept = restored.pending_proposal.expect("the restored proposal");
    assert_eq!(kept.entry(), entered.pose);
    assert_eq!(kept.proposal().map(|p| p.map(proposed)), Ok(expected));

    let earlier = toml::to_string(entered).unwrap();
    assert_eq!(earlier.find("pending_proposal"), None, "{earlier}");
    assert_eq!(
        &restored_samus(entered),
        entered,
        "an old checkpoint has none"
    );
}

fn show_cell(cell: Cell) -> String {
    format!("[{}, {}]", u32::from(cell.x) * 16, u32::from(cell.y) * 16)
}

fn show_touch(touch: Touch) -> String {
    format!("{} {:?}", show_cell(touch.cell), WayName::of(touch.way))
}

fn listed<T>(items: &[T], show: impl Fn(&T) -> String) -> String {
    items.iter().map(show).collect::<Vec<String>>().join("; ")
}

fn show(f: Fixed) -> String {
    format!("{:04X}.{:04X}", f.pixel(), f.sub())
}

fn show_placed(placed: Option<Fixed>) -> String {
    let Some(position) = placed else {
        return "none".to_owned();
    };
    show(position)
}

fn speed_x(samus: &Samus) -> Signed {
    let way = pushes(samus.pose, samus.knockback).unwrap_or(samus.run.way);
    Signed {
        sign: if way == Side::Left {
            Sign::Negative
        } else {
            Sign::Positive
        },
        size: samus.run.speed,
    }
}

fn speed_y(speed: Fixed) -> Signed {
    Signed {
        sign: if speed.is_negative() {
            Sign::Negative
        } else {
            Sign::Positive
        },
        size: speed.size(),
    }
}

const fn bounces(b: Bounces) -> u8 {
    match b {
        Bounces::None => 0,
        Bounces::Once => 1,
        Bounces::Twice => 2,
    }
}

struct Compared {
    field: String,
    expected: Option<String>,
    actual: String,
}

impl Compared {
    fn new(field: &str, expected: Option<String>, actual: String) -> Self {
        Self {
            field: field.to_owned(),
            expected,
            actual,
        }
    }

    fn mismatch(self, case: Option<&str>) -> Option<String> {
        let mismatch = self.expected.filter(|expected| expected != &self.actual)?;
        Some(match case {
            Some(label) => format!(
                "{label}: {} expected {mismatch}, actual {}",
                self.field, self.actual
            ),
            None => format!("{} expected {mismatch}, actual {}", self.field, self.actual),
        })
    }
}

#[derive(Default)]
struct ExpectedState {
    x: Option<Fixed>,
    y: Option<Fixed>,
    pose: Option<Pose>,
    speed_x: Option<Signed>,
    dash: Option<Fixed>,
    speed_y: Option<Signed>,
    bounces: Option<u8>,
    dashing: Option<Dashing>,
    falling: Option<VerticalFall>,
    motion: Option<MotionName>,
    seated: Option<Seat>,
    jump_held: Option<u16>,
    handover: Option<FrameBefore>,
    knockback_time: Option<PushTime>,
    knockback_side: Option<Side>,
    knockback_push: Option<PushName>,
    getaway: Option<GetawaySide>,
    release_speed: Option<Observation<Fixed>>,
    latest_choice: Option<Pose>,
    choice_before: Option<EarlierChoice>,
}

fn part<T>(name: &str, expected: Option<T>, actual: T, show: impl Fn(T) -> String) -> Compared {
    Compared::new(name, expected.map(&show), show(actual))
}

fn state_fields(e: &ExpectedState, samus: &Samus) -> Vec<Compared> {
    let mut fields = samus_motion(e, samus);
    fields.extend(samus_memory(e, samus));
    fields
}

fn debug_value<T: core::fmt::Debug + Copy>(value: T) -> String {
    format!("{value:?}")
}

fn samus_motion(e: &ExpectedState, samus: &Samus) -> Vec<Compared> {
    let falling = if samus.vertical.speed == ZERO
        && matches!(samus.vertical.phase, Phase::Falling | Phase::GroundFalling)
    {
        VerticalFall::Falling
    } else {
        VerticalFall::Steady
    };
    let motion = MotionName::of(&samus.run, Side::of(samus.pose.facing));
    Vec::from([
        part("position.x", e.x, samus.position.x, show),
        part("position.y", e.y, samus.position.y, show),
        part("pose", e.pose, samus.pose, debug_value),
        part("speed_x", e.speed_x, speed_x(samus), Signed::show),
        part("dash", e.dash, samus.run.dash, show),
        part(
            "speed_y",
            e.speed_y,
            speed_y(samus.vertical.speed),
            Signed::show,
        ),
        part(
            "bounces",
            e.bounces,
            bounces(samus.vertical.bounces),
            bounce_text,
        ),
        part("dashing", e.dashing, samus.run.dashing, debug_value),
        part("falling", e.falling, falling, debug_value),
        part("motion", e.motion, motion, debug_value),
        part("seated", e.seated, samus.seat, debug_value),
    ])
}

fn samus_memory(e: &ExpectedState, samus: &Samus) -> Vec<Compared> {
    push_memory(e, samus)
        .into_iter()
        .chain(choice_memory(e, samus))
        .collect()
}

fn push_memory(e: &ExpectedState, samus: &Samus) -> [Compared; 5] {
    let k = samus.knockback;
    let Wrapping(held_frames) = samus.jump_held.frames;
    [
        part("jump_held", e.jump_held, held_frames, held_frames_text),
        part("handover", e.handover, samus.jump_held.before, debug_value),
        part(
            "knockback.time",
            e.knockback_time.map(|t| t.frames),
            k.time_left,
            push_frames_text,
        ),
        part("knockback.side", e.knockback_side, k.side, debug_value),
        part(
            "knockback.push",
            e.knockback_push.map(PushName::model),
            k.push,
            debug_value,
        ),
    ]
}

fn choice_memory(e: &ExpectedState, samus: &Samus) -> [Compared; 4] {
    [
        part(
            "getaway",
            e.getaway.map(GetawaySide::model),
            samus.getaway,
            debug_value,
        ),
        part(
            "release_speed",
            e.release_speed.map(Option::from),
            samus.getaway_release_speed,
            show_placed,
        ),
        part(
            "choices.latest",
            e.latest_choice,
            samus.choices.latest,
            debug_value,
        ),
        part(
            "choices.before",
            e.choice_before.map(EarlierChoice::pose),
            samus.choices.before,
            debug_value,
        ),
    ]
}

fn bounce_text(count: u8) -> String {
    count.to_string()
}

fn held_frames_text(frames: u16) -> String {
    frames.to_string()
}

fn push_frames_text(frames: PushFrames) -> String {
    frames.get().to_string()
}

fn inside_cell_text(visit: &InsideTable) -> String {
    cell_text(visit.cell)
}

fn inside_point_text(visit: &InsideTable) -> String {
    format!("{:?}", visit.point)
}

fn touched_point_text(visit: &InsideTouch) -> String {
    format!("{:?}", visit.point)
}

fn cell_text([x, y]: [u16; 2]) -> String {
    format!("[{x}, {y}]")
}

fn touch_text(touch: &TouchTable) -> String {
    format!("{} {:?}", cell_text(touch.cell), touch.way)
}

fn outputs(after: &After, outcome: &Outcome) -> Vec<Compared> {
    placement_outputs(after, outcome)
        .into_iter()
        .chain(contact_outputs(after, outcome))
        .collect()
}

fn placement_outputs(after: &After, outcome: &Outcome) -> [Compared; 4] {
    let moved_to = outcome.position_after_moves;
    [
        Compared::new(
            "placed",
            after.placed.map(|p| show_placed(p.into())),
            show_placed(outcome.placed),
        ),
        Compared::new(
            "position_after_moves",
            after
                .position_after_moves
                .map(|[x, y]| format!("[{}, {}]", show(x), show(y))),
            format!("[{}, {}]", show(moved_to.x), show(moved_to.y)),
        ),
        part("rising", after.rising, outcome.rising, debug_value),
        part("skidding", after.skidding, outcome.skidding, debug_value),
    ]
}

fn contact_outputs(after: &After, outcome: &Outcome) -> [Compared; 4] {
    [
        Compared::new(
            "reached",
            after.reached.as_ref().map(|r| listed(r, touch_text)),
            outcome
                .reached_touches()
                .into_iter()
                .map(show_touch)
                .collect::<Vec<String>>()
                .join("; "),
        ),
        Compared::new(
            "inside",
            after.inside.as_ref().map(|i| listed(i, inside_cell_text)),
            outcome
                .inside_cells()
                .map(show_cell)
                .collect::<Vec<String>>()
                .join("; "),
        ),
        Compared::new(
            "inside points",
            after.inside.as_ref().map(|i| listed(i, inside_point_text)),
            listed(&outcome.inside, touched_point_text),
        ),
        part(
            "wall_test",
            after.wall_test,
            WallTestName::of(outcome.wall_test),
            debug_value,
        ),
    ]
}

fn for_samus_animation(after: &After, outcome: &Outcome) -> Vec<Compared> {
    Vec::from([
        part(
            "dashing_after_moves",
            after.dashing_after_moves,
            outcome.dash.dashing_after_moves,
            debug_value,
        ),
        part(
            "dash_began",
            after.dash_began,
            outcome.dash.began,
            debug_value,
        ),
        part("dash_lost", after.dash_lost, outcome.dash.lost, debug_value),
        part(
            "handed_over",
            after.handed_over,
            outcome.handed_over,
            debug_value,
        ),
        part(
            "heading_down",
            after.heading_down,
            outcome.heading_down,
            debug_value,
        ),
        Compared::new(
            "moved_speed_y",
            after.moved_speed_y.map(Signed::show),
            speed_y(outcome.speed_y_after).show(),
        ),
    ])
}

fn frame_outputs(after: &After, outcome: &Outcome) -> Vec<Compared> {
    std::iter::once(Compared::new(
        "pending_aim",
        after.pending_aim.map(|aim| show_aim(aim.into())),
        show_aim(outcome.pending_aim),
    ))
    .chain(compared_new_outputs(after, outcome))
    .chain(outputs(after, outcome))
    .chain(for_samus_animation(after, outcome))
    .chain(compared_travels(
        after.travelled.as_ref(),
        &outcome.travelled,
    ))
    .collect()
}

struct TravelDisplayRow {
    case_name: &'static str,
    heading: Heading,
}
const TRAVEL_DISPLAY_ROWS: &[TravelDisplayRow; 4] = &[
    TravelDisplayRow {
        case_name: "travelled.left",
        heading: Heading::Left,
    },
    TravelDisplayRow {
        case_name: "travelled.right",
        heading: Heading::Right,
    },
    TravelDisplayRow {
        case_name: "travelled.up",
        heading: Heading::Up,
    },
    TravelDisplayRow {
        case_name: "travelled.down",
        heading: Heading::Down,
    },
];

impl TravelDisplayRow {
    fn compared(
        &self,
        expected: Option<&DirectionalTravels>,
        actual: &DirectionalTravels,
    ) -> Compared {
        let direction = self.heading;
        let TravelDistance(travelled) = actual[direction];
        Compared::new(
            self.case_name,
            expected
                .map(|&e| e[direction])
                .map(|TravelDistance(e)| speed_y(e).show()),
            speed_y(travelled).show(),
        )
    }
}

fn compared_travels(expected: Option<&DistanceMap>, actual: &DirectionalTravels) -> Vec<Compared> {
    let expected_map = expected.map(DistanceMap::model);
    TRAVEL_DISPLAY_ROWS
        .iter()
        .map(|row| row.compared(expected_map.as_ref(), actual))
        .collect()
}

fn history_miss(history: &DistanceHistory, comparison: &Compared) -> String {
    assert_ne!(history.entries.len(), 0, "{}: cites no entry", history.id);
    format!(
        "{} ({}): {} expected {:?}, actual {}",
        history.id, history.source, comparison.field, comparison.expected, comparison.actual
    )
}

fn history_misses(history: &DistanceHistory) -> Vec<String> {
    let mut memory = TravelledDistances {
        travels: history.before.model(),
    };
    if history.refresh == TravelRefresh::Refreshed {
        memory.refresh();
    }
    for travel in &history.travels {
        memory.record(
            travel.kind.model(),
            travel.direction.model(),
            TravelDistance(travel.accepted.value()),
        );
    }
    compared_travels(Some(&history.after), &memory.travels)
        .into_iter()
        .filter(|comparison| comparison.expected.as_ref() != Some(&comparison.actual))
        .map(|comparison| history_miss(history, &comparison))
        .collect()
}

#[test]
fn every_distance_history() {
    let histories = file().distance_history;
    let misses: Vec<String> = histories.iter().flat_map(history_misses).collect();
    assert_eq!(
        misses.len(),
        0,
        "{} of {} histories fail:\n{}",
        misses.len(),
        histories.len(),
        misses.join("\n")
    );
}

fn jump_history_miss(history: &JumpHistory) -> Option<String> {
    assert_ne!(history.entries.len(), 0, "{}: cites no entry", history.id);
    let mut memory = history.before.model();
    if history.input.drawn == DrawFrame::Drawn {
        memory.draw(history.input.held);
    }
    let expected = history.after.model();
    if memory == expected {
        None
    } else {
        Some(format!(
            "{} ({}, pressed {:?}): expected {expected:?}, actual {memory:?}",
            history.id, history.source, history.input.pressed
        ))
    }
}

#[test]
fn every_jump_history() {
    let histories = file().jump_history;
    let misses: Vec<String> = histories.iter().filter_map(jump_history_miss).collect();
    assert_eq!(
        misses.len(),
        0,
        "{} of {} jump histories fail:\n{}",
        misses.len(),
        histories.len(),
        misses.join("\n")
    );
}

fn file() -> VectorFile {
    toml::from_str(&vector_file::read("samus-movement").unwrap()).expect("vector file")
}

#[test]
fn every_vector() {
    let vectors = file().vector;
    let failing: Vec<Vec<String>> = vectors.iter().map(run).filter(|m| !m.is_empty()).collect();
    assert_eq!(
        failing.len(),
        0,
        "{} of {} vectors fail:\n{}",
        failing.len(),
        vectors.len(),
        failing.concat().join("\n")
    );
}

fn bound_controls(rows: &[BindingRow]) -> ControlBindings {
    let defaults = default_controls();
    ControlBindings::from_fn(|control| bound_control(rows, control, defaults[control]))
}

fn bound_control(rows: &[BindingRow], control: Control, default: Binding) -> Binding {
    match rows.iter().rev().find(|row| row.control == control) {
        Some(row) => row.binding,
        None => default,
    }
}

#[test]
fn every_bound_actions_case_passes() {
    for case in file().bound_actions {
        assert_ne!(case.entries.len(), 0, "{}: cites no entry", case.id);
        vector_file::check_source(&case.id, &case.source).expect("the case source is recognized");
        let bindings = bound_controls(&case.bindings);
        let sample = ControllerSample {
            held: case.held.into_iter().collect(),
            pressed: case.pressed.into_iter().collect(),
        };
        let expected = match case.expected {
            BoundResult::Actions { movement, starts } => Ok(MovementActions {
                held: buttons(&movement),
                pressed: buttons(&starts),
            }),
            BoundResult::Refused(control) => Err(control),
        };
        assert_eq!(sample.movement_actions(&bindings), expected, "{}", case.id);
    }
}

#[test]
fn every_ring_push() {
    let vectors = file().ring_push;
    for vector in vectors {
        assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
        let before = start(&vector.before, vector.pose.pose());
        let mut samus = before;
        if let RingGrant::Offered(grant) = vector.grant {
            samus.apply_ring_push(grant.model());
        }
        let expected = Samus {
            knockback: vector.after.model(),
            ..before
        };
        assert_eq!(samus, expected, "{} ({})", vector.id, vector.source);
    }
}

#[test]
fn a_ring_grant_refuses_unknown_or_incomplete_offers() {
    for invalid in [
        "side = 'Left'",
        "time = 7",
        "time = 46\nside = 'Right'",
        "bogus = 1",
        "side = 'Left'\ntime = 7\nbogus = 1",
    ] {
        assert_ne!(
            toml::from_str::<RingGrant>(invalid).err(),
            None,
            "{invalid}"
        );
    }
}

#[test]
fn every_pose_step() {
    let steps = file().pose_step;
    let misses: Vec<String> = steps.iter().filter_map(run_pose_step).collect();
    assert_eq!(
        misses.len(),
        0,
        "{} of {} pose steps fail:\n{}",
        misses.len(),
        steps.len(),
        misses.join("\n")
    );
}

#[test]
fn a_stepped_block_has_two_rows_of_two_known_quarters() {
    use types::Quarter::{Open, Solid};
    let read =
        |rows: &str| toml::from_str::<SteppedTable>(&format!("block = [0, 0]\nquarters = {rows}"));
    let rows = r#"[["Solid", "Open"], ["Open", "Solid"]]"#;
    assert_eq!(read(rows).unwrap().quarters, [[Solid, Open], [Open, Solid]]);
    for refused in [
        r##"["#.", ".#"]"##,
        r#"[["Solid"], ["Open", "Solid"]]"#,
        r#"[["Open", "Solid"]]"#,
        r#"[["Solid", "Other"], ["Open", "Solid"]]"#,
    ] {
        assert_ne!(read(refused).err(), None, "{refused:?} read as quarters");
    }
}

const WALL_HOLD_TABLE: &str = r#"
id = "C-wall"
source = "constructed"
entries = ["WallsAndCeilings"]
world = { floor_top = 288, wall_right = 256 }
before = { position = [0x00FA_0000, 0x010B_FFFF], speed_x = { sign = "Positive", size = 0x0002_0000 } }
pose = { body = "Upright", action = "Running", facing = "Right", radius = [5, 21] }
pad = ["right"]
jump_pressed = "NotPressed"
"#;

struct RuleEdit {
    key: &'static str,
    default: &'static str,
    replacement: &'static str,
}

const RULES_KEYS: &[RuleEdit] = &[
    RuleEdit {
        key: "push_rise",
        default: "0x0005_0000",
        replacement: "0x0004_0000",
    },
    RuleEdit {
        key: "push_gain",
        default: "0x0001_8000",
        replacement: "0x0001_0000",
    },
    RuleEdit {
        key: "push_brake",
        default: "0x0000_8000",
        replacement: "0x0000_4000",
    },
    RuleEdit {
        key: "push_top",
        default: "0x0005_0000",
        replacement: "0x0003_0000",
    },
    RuleEdit {
        key: "leap_gain",
        default: "0x0000_C000",
        replacement: "0x0001_0000",
    },
    RuleEdit {
        key: "leap_top",
        default: "0x0005_0000",
        replacement: "0x0003_0000",
    },
    RuleEdit {
        key: "speed_cap",
        default: "\"Wordwise\"",
        replacement: "\"Exact\"",
    },
    RuleEdit {
        key: "dash_gain",
        default: "0x0000_1000",
        replacement: "0x0000_2000",
    },
    RuleEdit {
        key: "aim_step",
        default: "0x0001_0000",
        replacement: "0x0003_0000",
    },
    RuleEdit {
        key: "elevator_descent",
        default: "0x0001_0000",
        replacement: "0x0002_0000",
    },
    RuleEdit {
        key: "jump_speed",
        default: "0x0004_E000",
        replacement: "0x0003_0000",
    },
    RuleEdit {
        key: "ground_pull",
        default: "0x0001_0000",
        replacement: "0x0002_0000",
    },
    RuleEdit {
        key: "crouch_lowers",
        default: "0x0005_0000",
        replacement: "0x0003_0000",
    },
    RuleEdit {
        key: "gravity",
        default: "0x0000_1C00",
        replacement: "0x0000_4000",
    },
    RuleEdit {
        key: "wall_reach",
        default: "0x0008_0000",
        replacement: "0x0010_0000",
    },
    RuleEdit {
        key: "small_body",
        default: "8",
        replacement: "17",
    },
    RuleEdit {
        key: "bounce_threshold",
        default: "3",
        replacement: "2",
    },
    RuleEdit {
        key: "move_limit",
        default: "15",
        replacement: "8",
    },
];

#[test]
fn every_rules_key_is_applied() {
    let game = MovementRules::default();
    let read = |text: &str| -> MovementRules {
        let table: RulesTable = toml::from_str(text).expect("the rules read");
        table.applied(MovementRules::default())
    };
    let all = RULES_KEYS
        .iter()
        .map(
            |RuleEdit {
                 key,
                 default: value,
                 ..
             }| format!("{key} = {value}"),
        )
        .collect::<Vec<String>>()
        .join("\n");
    assert_eq!(read(&all), game, "the game's values");
    for RuleEdit {
        key,
        replacement: other,
        ..
    } in RULES_KEYS
    {
        assert_ne!(
            read(&format!("{key} = {other}\n")),
            game,
            "{key} isn't applied"
        );
    }
}

#[test]
fn a_vector_missing_a_body_is_refused() {
    let given = format!(
        "{WALL_HOLD_TABLE}{}\nafter = {{}}\n",
        r#"next_pose = { body = "Upright", action = "AgainstWall", facing = "Right", radius = [5, 21] }"#
    );
    let with_body: Vector = toml::from_str(&given).expect("C-wall reads");
    assert_eq!(run(&with_body), Vec::<String>::new());
    let missing: Vector =
        toml::from_str(&format!("{WALL_HOLD_TABLE}after = {{}}\n")).expect("it reads");
    let misses = run(&missing);
    assert_ne!(
        misses.iter().position(|m| m.contains("not given")),
        None,
        "refused for no body: {misses:?}"
    );
}

const EVERY_TABLE: &str = r#"
id = "every-table"
source = "constructed"
entries = ["Landing"]
rules = { speed_cap = "Wordwise", dash_gain = 0x0000_1000, aim_step = 0x0001_0000, elevator_descent = 0x0001_0000, jump_speed = 0x0004_E000, ground_pull = 0x0001_0000, crouch_lowers = 0x0005_0000, gravity = 0x0000_1C00, wall_reach = 0x0008_0000, small_body = 8, bounce_threshold = 3, move_limit = 15, push_rise = 0x0005_0000, push_gain = 0x0001_8000, push_brake = 0x0000_8000, push_top = 0x0005_0000, leap_gain = 0x0000_C000, leap_top = 0x0005_0000%0% }
items = ["MorphBall"]
world = { floor_top = 288, slope_floor = { block = [256, 272], surface = [16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16], factor = 0x1_00%1% }, slope_ceiling = { block = [256, 0], surface = [17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17]%2% }, stepped = { block = [0, 0], quarters = [["Open", "Open"], ["Open", "Open"]]%3% }, enemy = { centre = [8, 8], radius = [1, 1]%4% }, cells = [{ block = [16, 0], kind = "Spikes", answer = "Solid"%5% }]%6% }
before = { position = [0x0100_0000, 0x0100_0000], speed_y = { sign = "Positive", size = 0x0000_0000 }, motion = "Follows", vertical_motion = "MayMove", knockback = { time = 0, side = "Right", push = "None"%16% }%7% }
lead_in = [
  { pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21]%8% }, pad = [], jump_pressed = "NotPressed", hit = { side = "Left", time = 5%17% }%9% },
]
pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21]%10% }
next_pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21]%11% }
hit = { side = "Left", time = 5%18% }
pad = []
jump_pressed = "NotPressed"
after = { reached = [{ cell = [0, 0], way = "Down"%12% }], pose = { body = "Upright", action = "Still", facing = "Right"%13% }, travelled = { left = { sign = "Positive", size = 0x0000_0000 }, right = { sign = "Positive", size = 0x0000_0000 }, up = { sign = "Positive", size = 0x0000_0000 }, down = { sign = "Positive", size = 0x0000_0000 }%15% }, knockback = { time = 4, side = "Left", push = "Up"%19% }, falling = "Steady", motion = "Follows"%14% }
"#;

const TABLES: usize = 20;

const STEP_TABLES: &str = r#"
id = "every-table"
source = "constructed"
entries = ["PadChart"]
pose = { body = "Upright", action = "Still", facing = "Right"%0% }
pad = []
jump_pressed = "NotPressed"
met = "nothing"
ordinary = { pose = { body = "Upright", action = "Still", facing = "Right"%3% }, effects = ["AsRunning"], aim_step = "KeepsPlace"%4% }
after = { pose = { body = "Upright", action = "Still", facing = "Right"%1% }%2% }
"#;

const STEP_MARKS: usize = 5;

fn with_unknown_key(text: &str, marks: usize, n: Option<usize>) -> String {
    (0..marks).fold(text.to_owned(), |sample, mark| marked(&sample, mark, n))
}

fn marked(text: &str, mark: usize, n: Option<usize>) -> String {
    text.replace(
        &format!("%{mark}%"),
        if Some(mark) == n { ", bogus = 1" } else { "" },
    )
}

fn misread_keys<T: serde::de::DeserializeOwned>(text: &str, marks: usize) -> Vec<String> {
    let known = with_unknown_key(text, marks, None);
    let refused = toml::from_str::<T>(&known)
        .err()
        .map(|_| String::from("the known keys refused"));
    let unknown = (0..marks)
        .filter(|&n| toml::from_str::<T>(&with_unknown_key(text, marks, Some(n))).is_ok())
        .map(|n| format!("unknown key {n} read"));
    let bogus = toml::from_str::<T>(&format!("{known}bogus = 1\n"))
        .ok()
        .map(|_| String::from("a bogus key read"));
    refused.into_iter().chain(unknown).chain(bogus).collect()
}

struct TextEdit {
    from: &'static str,
    to: &'static str,
}

const REFUSED_NAME_EDITS: &[TextEdit] = &[
    TextEdit {
        from: "\"Wordwise\"",
        to: "\"Word\"",
    },
    TextEdit {
        from: "0x0000_1C00",
        to: "\"0000.1C00\"",
    },
    TextEdit {
        from: "0x0000_1C00",
        to: "0x1_0000_0000",
    },
    TextEdit {
        from: "sign = \"Positive\"",
        to: "sign = \"Unknown\"",
    },
    TextEdit {
        from: "sign = \"Positive\"",
        to: "sign = \"Positive\", extra = 1",
    },
    TextEdit {
        from: "small_body = 8",
        to: "small_body = \"8\"",
    },
    TextEdit {
        from: "\"MorphBall\"",
        to: "\"Morph\"",
    },
    TextEdit {
        from: "\"Spikes\"",
        to: "\"Spike\"",
    },
    TextEdit {
        from: "\"Upright\"",
        to: "\"Standing\"",
    },
    TextEdit {
        from: "\"Still\"",
        to: "\"Rest\"",
    },
    TextEdit {
        from: "\"Right\"",
        to: "\"East\"",
    },
    TextEdit {
        from: "\"Down\"",
        to: "\"Downward\"",
    },
    TextEdit {
        from: "0x0100_0000",
        to: "\"100\"",
    },
    TextEdit {
        from: "pad = []",
        to: "pad = [\"select\"]",
    },
    TextEdit {
        from: "jump_pressed = \"NotPressed\"\nafter",
        to: "animation_ends = \"Ends\"\njump_pressed = \"NotPressed\"\nafter",
    },
    TextEdit {
        from: "\"Follows\"",
        to: "\"Follow\"",
    },
    TextEdit {
        from: "push = \"None\"",
        to: "push = \"Nothing\"",
    },
    TextEdit {
        from: "side = \"Left\"",
        to: "side = \"West\"",
    },
    TextEdit {
        from: "time = 5",
        to: "time = 46",
    },
    TextEdit {
        from: "\"Still\", facing",
        to: "\"Recoil\", facing",
    },
];

#[test]
fn an_unknown_key_or_name_is_refused() {
    assert_eq!(
        misread_keys::<Vector>(EVERY_TABLE, TABLES),
        Vec::<String>::new(),
        "a vector's"
    );
    assert_eq!(
        misread_keys::<PoseStep>(STEP_TABLES, STEP_MARKS),
        Vec::<String>::new(),
        "a pose step's"
    );
    assert_ne!(
        toml::from_str::<VectorFile>(
            "vector = []\npose_step = []\ndistance_history = []\njump_history = []\nbogus = 1\n"
        )
        .err(),
        None,
        "the file's key"
    );
    let known = with_unknown_key(EVERY_TABLE, TABLES, None);
    for TextEdit {
        from: name,
        to: unknown,
    } in REFUSED_NAME_EDITS
    {
        let text = known.replacen(name, unknown, 1);
        assert_ne!(text, known, "{name} is in the vector");
        assert_ne!(
            toml::from_str::<Vector>(&text).err(),
            None,
            "{unknown} read"
        );
    }
    let step = with_unknown_key(STEP_TABLES, STEP_MARKS, None);
    let met = step.replace("\"nothing\"", "\"nothing_at_all\"");
    assert_ne!(toml::from_str::<PoseStep>(&met).err(), None, "a met read");
}

const REFUSED_TABLES: &str = r#"
id = "refused-tables"
source = "constructed"
entries = ["TheRoomRefuses"]
world = { floor_top = 288, refused = [[256, 256]], cells = [{ block = [256, 240], kind = "ReactingBlock", answer = "Refused"%0% }]%1% }
before = { position = [0x00FA_0000, 0x010B_FFFF] }
pose = { body = "Upright", action = "Running", facing = "Right", radius = [5, 21] }
pad = []
jump_pressed = "NotPressed"
"#;

const REFUSED_SPAN_AFTER: &str = r#"after = { refused = { span = { first = [16, 15], way = "Down", length = 3%2% }, cell = [16, 16], reason = "Outside"%3% }%4% }
"#;

const REFUSED_TOUCH_AFTER: &str = r#"after = { refused = { touch = { cell = [16, 15], way = "Right"%2% }, reason = "Unanswered"%3% }%4% }
"#;

const REFUSED_MARKS: usize = 5;

fn known_refused(after: &str) -> String {
    let tables = format!("{REFUSED_TABLES}{after}");
    assert_eq!(
        misread_keys::<Vector>(&tables, REFUSED_MARKS),
        Vec::<String>::new()
    );
    with_unknown_key(&tables, REFUSED_MARKS, None)
}

#[test]
fn a_refusal_refuses_unknown_keys_and_names() {
    let [span, touch] = [REFUSED_SPAN_AFTER, REFUSED_TOUCH_AFTER].map(known_refused);
    for (text, from, to) in [
        (&span, "way = \"Down\"", "way = \"Up\""),
        (&span, "\"Outside\"", "\"Elsewhere\""),
        (&touch, "\"Unanswered\"", "\"Unknown\""),
        (&touch, "answer = \"Refused\"", "answer = \"Refusing\""),
        (&touch, "way = \"Right\"", "way = \"Sideways\""),
        (
            &span,
            "cell = [16, 16]",
            "cell = [16, 16], touch = { cell = [16, 15], way = \"Right\" }",
        ),
    ] {
        let unknown = text.replacen(from, to, 1);
        assert_ne!(&unknown, text, "{from} is in the vector");
        assert_ne!(toml::from_str::<Vector>(&unknown).err(), None, "{to} read");
    }
}

const HISTORY_TABLES: &str = r#"
id = "history-tables"
source = "constructed"
entries = ["TravelledDistances"]
refresh = "Kept"
before = { left = { sign = "Negative", size = 0x0000_4000 }, right = { sign = "Positive", size = 0x0003_E000 }, up = { sign = "Negative", size = 0x0002_8000 }, down = { sign = "Positive", size = 0x0001_2000 }%0% }
travels = [{ kind = "Walk", direction = "Left", accepted = { sign = "Negative", size = 0x0000_8000 }%1% }]
after = { left = { sign = "Negative", size = 0x0000_8000 }, right = { sign = "Positive", size = 0x0003_E000 }, up = { sign = "Negative", size = 0x0002_8000 }, down = { sign = "Positive", size = 0x0001_2000 }%2% }
"#;

const HISTORY_MARKS: usize = 3;

#[test]
fn distance_tables_refuse_unknown_or_missing_values() {
    assert_eq!(
        misread_keys::<DistanceHistory>(HISTORY_TABLES, HISTORY_MARKS),
        Vec::<String>::new()
    );
    let known = with_unknown_key(HISTORY_TABLES, HISTORY_MARKS, None);
    for (from, to) in [
        ("kind = \"Walk\"", "kind = \"Teleport\""),
        ("direction = \"Left\"", "direction = \"West\""),
        (
            "accepted = { sign = \"Negative\", size = 0x0000_8000 }",
            "accepted = 0x0000_8000",
        ),
        (", down = { sign = \"Positive\", size = 0x0001_2000 }", ""),
    ] {
        let unknown = known.replace(from, to);
        assert_ne!(unknown, known);
        assert_ne!(
            toml::from_str::<DistanceHistory>(&unknown).err(),
            None,
            "{unknown}"
        );
    }
    let movement = with_unknown_key(EVERY_TABLE, TABLES, None);
    let missing = movement.replace(", down = { sign = \"Positive\", size = 0x0000_0000 }", "");
    assert_ne!(
        toml::from_str::<Vector>(&missing).err(),
        None,
        "missing distance"
    );
}

#[test]
fn caller_memory_preserves_complete_wrapping_values() {
    let values = [0_u32, 1, 0xFFFF_C000, 0x8000_0000, u32::MAX];
    for bits in values {
        let travels =
            DirectionalTravels::from_array(std::array::repeat(TravelDistance(Wrapping(bits))));
        let mut refreshed = TravelledDistances { travels };
        let saved = refreshed;
        refreshed.refresh();
        let mut memory = saved;
        assert_eq!(memory.travels, travels);
        memory.record(TravelKind::Walk, Heading::Right, TravelDistance::ZERO);
        for direction in [Heading::Left, Heading::Up, Heading::Down] {
            assert_eq!(memory.travels[direction].0.0, bits);
        }
        assert_eq!(memory.travels[Heading::Right], TravelDistance::ZERO);
    }
    let negative_fraction = TravelDistance(
        Signed {
            sign: Sign::Negative,
            size: Wrapping(0x0000_4000),
        }
        .value(),
    );
    assert_eq!(
        negative_fraction.0.words(),
        types::FixedWords {
            pixel: 0xFFFF,
            sub: 0xC000
        }
    );
}

#[test]
fn a_pose_step_giving_a_body_is_refused() {
    let step: PoseStep = toml::from_str(
        r#"
id = "P21"
source = "r04:473"
entries = ["PadChart"]
pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21] }
pad = ["jump"]
jump_pressed = "Pressed"
met = "nothing"
after = { pose = { body = "Upright", action = "TakingOff", facing = "Right" } }
"#,
    )
    .expect("the step reads");
    assert_ne!(run_pose_step(&step), None, "a radius in a pose step passed");
}

const ENDING_HEADING_CASE: &str = "C-aim-jump-press";

fn check_aim_published(
    vectors: &vector_file::NonEmpty<Vector>,
    direction: types::weapons::FiringDirection,
) {
    for id in [
        ENDING_HEADING_CASE,
        "C-aim-moonwalk-turn",
        "C-aim-moonwalk-jump",
    ] {
        let vector = vectors
            .iter()
            .find(|v| v.id == id)
            .expect("supplied movement vector");
        let headings = match id {
            ENDING_HEADING_CASE => FiringHeadings {
                ending: Some(direction),
                starting: None,
            },
            _ => FiringHeadings {
                ending: None,
                starting: Some(direction),
            },
        };
        let case = Vector {
            cannon_heading: headings.ending,
            previous_cannon_heading: headings.starting,
            after: After {
                pending_aim: Some(Observation::Present(direction)),
                ..vector.after.clone()
            },
            ..vector.clone()
        };
        assert_eq!(run(&case), Vec::<String>::new(), "{id}: {direction:?}");
    }
}

fn check_aim_checkpoint(direction: types::weapons::FiringDirection) {
    let retained = AimCheckpoint {
        aim: Some(direction),
    };
    let saved = toml::to_string(&retained).expect("serialize optional firing direction");
    let cleared = AimCheckpoint { aim: None };
    assert_eq!(cleared.aim, None);
    let restored: AimCheckpoint =
        toml::from_str(&saved).expect("restore optional firing direction");
    assert_eq!(restored.aim, Some(direction));
}

fn check_aim_unpublished(
    vectors: &vector_file::NonEmpty<Vector>,
    direction: types::weapons::FiringDirection,
) {
    for id in ["C-aim-jump-held", "C-aim-jump-released", "C-aim-same-pose"] {
        let vector = vectors
            .iter()
            .find(|v| v.id == id)
            .expect("supplied no publication case");
        let case = Vector {
            cannon_heading: Some(direction),
            previous_cannon_heading: Some(direction),
            ..vector.clone()
        };
        assert_eq!(run(&case), Vec::<String>::new(), "{id}");
    }
}

#[test]
fn every_firing_direction_is_published_and_checkpointed_unchanged() {
    use types::weapons::FiringDirection;

    let directions = [
        FiringDirection::Left,
        FiringDirection::Right,
        FiringDirection::DownLeft,
        FiringDirection::DownRight,
        FiringDirection::UpLeft,
        FiringDirection::UpRight,
        FiringDirection::DownFacingLeft,
        FiringDirection::DownFacingRight,
        FiringDirection::UpFacingLeft,
        FiringDirection::UpFacingRight,
    ];
    let vectors = file().vector;
    for direction in directions {
        check_aim_published(&vectors, direction);
        check_aim_checkpoint(direction);
        check_aim_unpublished(&vectors, direction);
    }
    let empty = AimCheckpoint { aim: None };
    let saved = toml::to_string(&empty).expect("serialize no pending aim");
    assert_eq!(toml::from_str::<AimCheckpoint>(&saved).unwrap(), empty);
}

#[test]
fn firing_content_and_expectations_are_strict() {
    let known = with_unknown_key(EVERY_TABLE, TABLES, None);
    for field in ["cannon_heading", "previous_cannon_heading"] {
        assert_ne!(
            toml::from_str::<Vector>(&format!("{known}{field} = \"Upward\"\n")).err(),
            None,
            "accepted {field}"
        );
    }
    for invalid in [r#""none""#, r#""Right""#, r#"{ Present = "Upward" }"#] {
        assert_eq!(
            toml::from_str::<After>(&format!("pending_aim = {invalid}"))
                .ok()
                .map(|admitted| admitted
                    .pending_aim
                    .map(Option::<types::weapons::FiringDirection>::from)),
            None
        );
    }
}

fn requests_with_replacement(
    requests: &[EffectOffer],
    index: usize,
    replacement: EffectOffer,
) -> Vec<EffectOffer> {
    requests
        .iter()
        .copied()
        .enumerate()
        .map(|(slot, original)| if slot == index { replacement } else { original })
        .collect()
}

#[test]
fn ordinary_call_delivers_outputs_and_comparison_checks_transport_fields() {
    let vectors = file().vector;
    let vector = vectors
        .iter()
        .find(|v| v.id == "C-output-spin-soft")
        .unwrap();
    let step = step_of(&vector.checked());
    let end = vector.next_pose.as_ref().map(PoseTable::sized);
    let known = [
        vector.pose.sized(),
        vector.next_pose.as_ref().unwrap().sized(),
    ];
    let world = room(&vector.world);
    let mut samus = start(&vector.before, step.body.pose);
    let frame = plain_frame(&step);
    let rules = MovementRules::default();
    let moves = samus
        .moves(player::movement::MovementTurn::new(
            &frame,
            |pose| body_size(pose, &step, end, &known).unwrap(),
            &world,
            &rules,
        ))
        .unwrap();
    let outcome = samus.react(moves, None, no_cannon_heading).unwrap();
    check_restores(&samus);
    check_delivered(&vector.after, &outcome);
}

fn plain_frame(step: &Step) -> MovementFrame {
    MovementFrame {
        view_left: Wrapping(0),
        getaway_slowdown: player::movement::GetawaySlowdown::NONE,
        getaway_carry: ZERO,
        sprite_before_movement: player::pose::Sprite::Plain,
        cinematic: player::movement::MovementCinematic::Inactive,
        pad: step.pad,
        pressed: step.pressed,
        items: Set::default().into(),
        spin_turn: step.spin_turned_far,
        elevator: player::movement::ElevatorMotion::Held,
        parity: Parity::Even,
        animation_ends: step.animation_ends,
    }
}

fn check_restores(samus: &Samus) {
    let saved = toml::to_string(samus).unwrap();
    let restored: Samus = toml::from_str(&saved).unwrap();
    assert_eq!(&restored, samus);
}

fn check_delivered(after: &After, outcome: &Outcome) {
    let next_firing = TravelledDistances {
        travels: outcome.travelled,
    };
    assert_eq!(next_firing.travels, outcome.travelled);
    assert_eq!(
        compared_new_outputs(after, outcome)
            .into_iter()
            .find_map(|compared| compared.mismatch(None)),
        None
    );
    let requests = &outcome.touchdown_requests;
    let mismatched_requests =
        |offers: &[EffectOffer]| compared_touchdown_requests(after, offers).mismatch(None);
    for (index, offer) in requests.iter().copied().enumerate() {
        let wrong_cue = requests_with_replacement(
            requests,
            index,
            EffectOffer::new(CueId::Footstep, offer.occasion),
        );
        assert_ne!(mismatched_requests(&wrong_cue), None, "wrong cue must fail");
        let wrong_occasion = requests_with_replacement(
            requests,
            index,
            EffectOffer::new(offer.cue, EffectOccasion::HurtSpinRestart),
        );
        assert_ne!(
            mismatched_requests(&wrong_occasion),
            None,
            "wrong occasion must fail"
        );
    }
    check_transport(outcome);
}

fn check_transport(outcome: &Outcome) {
    let &later_request = outcome
        .touchdown_requests
        .first()
        .expect("expected a touchdown request");
    let mut transport = outcome.touchdown_requests.clone();
    transport.push(later_request);
    assert_eq!(transport.first(), transport.last());
    assert_eq!(
        transport.len(),
        outcome.touchdown_requests.len().strict_add(1)
    );
    assert_eq!(outcome.touchdown_graphics, TouchdownGraphics::Published);
    assert_ne!(outcome.floor_response, None);
}

#[test]
fn lowering_needs_down_pressed_not_merely_held() {
    let vector = file()
        .vector
        .into_iter()
        .find(|v| v.id == "C-touch-lowering-look")
        .unwrap();
    assert_eq!(buttons(&vector.pad), button::DOWN);
    assert_eq!(buttons(&vector.pressed), button::DOWN);
    assert_eq!(run(&vector), Vec::<String>::new());
    let pressed = Vector {
        after: After {
            pose: vector.next_pose.clone(),
            position: Some([fixed(Wrapping(40), 0), fixed(Wrapping(176), 0xFFFF)]),
            placed: Some(Observation::Present(fixed(Wrapping(176), 0xFFFF))),
            ..vector.after.clone()
        },
        ..vector.clone()
    };
    assert_eq!(run(&pressed), Vec::<String>::new());

    let held = Vector {
        pressed: Vec::new(),
        next_pose: None,
        after: toml::from_str(
            r#"
pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21] }
position = [0x0028_0000, 0x00AB_FFFF]
placed = "Absent"
reached = [{ cell = [32, 192], way = "Down" }]
"#,
        )
        .unwrap(),
        ..vector
    };
    assert_eq!(buttons(&held.pad), button::DOWN);
    assert_eq!(run(&held), Vec::<String>::new());
}

#[test]
fn new_output_tables_and_names_are_strict() {
    for text in [
        "kind = \"UprightTouchdown\"\nspeed = { sign = \"Positive\", size = 0x0001_1000 }\nbogus = 1",
        "kind = \"Landed\"\nspeed = { sign = \"Positive\", size = 0x0001_1000 }",
    ] {
        assert_eq!(
            toml::from_str::<FloorTable>(text)
                .ok()
                .map(|admitted| admitted.speed.size),
            None
        );
    }
    let known = with_unknown_key(EVERY_TABLE, TABLES, None);
    for field in [
        "sprite_before_movement = \"Unknown\"",
        "cinematic_active = \"false\"",
        "cinematic_active = false",
        "cinematic_active = true",
    ] {
        assert_ne!(
            toml::from_str::<Vector>(&format!("{known}{field}\n")).err(),
            None,
            "accepted {field}"
        );
    }
}

const STANDS_ON: &str = r#"
id = "choice-same-pose"
source = "constructed"
entries = ["WallJump"]
world = { floor_top = 288 }
before = { position = [0x0100_0000, 0x010B_FFFF] }
pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21] }
pad = []
jump_pressed = "NotPressed"
after = { pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21] } }
"#;

const RIDES_ON: &str = r#"
id = "choice-none"
source = "constructed"
entries = ["WallJump"]
world = { floor_top = 288, elevator_moving = "Moving" }
before = { position = [0x0100_0000, 0x010B_FFFF] }
pose = { body = "Upright", action = "Still", facing = "Screen", radius = [5, 21] }
pad = []
jump_pressed = "NotPressed"
after = { pose = { body = "Upright", action = "Still", facing = "Screen", radius = [5, 21] } }
"#;

#[test]
fn recorded_choice_tells_a_same_pose_choice_from_none() {
    let same: Vector = toml::from_str(STANDS_ON).expect("the standing frame reads");
    assert_eq!(run(&same), Vec::<String>::new());
    let chosen = receipt(&same);
    assert_eq!(
        chosen.state.pose,
        same.pose.pose(),
        "the pose stays the same"
    );
    assert_eq!(chosen.outcome.recorded_choice, Some(same.pose.pose()));
    let started = Choices::starting_in(same.pose.pose());
    assert_eq!(
        chosen.state.choices,
        Choices {
            latest: started.latest,
            before: Some(started.latest),
        }
    );

    let none: Vector = toml::from_str(RIDES_ON).expect("the ride reads");
    assert_eq!(run(&none), Vec::<String>::new());
    let unchanged = receipt(&none);
    assert_eq!(
        unchanged.state.pose,
        none.pose.pose(),
        "the pose stays the same"
    );
    assert_eq!(unchanged.outcome.recorded_choice, None);
    assert_eq!(
        unchanged.state.choices,
        Choices::starting_in(none.pose.pose())
    );
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GetawayVector {
    id: String,
    source: String,
    entries: Vec<String>,
    request: GetawayRequest,
    #[serde(default)]
    view_left: u16,
    #[serde(default)]
    slowdown: u8,
    carry: Option<Signed>,
    #[serde(default)]
    solid: Vec<GetawaySolidRow>,
    travel_before: Option<[Signed; 4]>,
    travel_after: Option<[Signed; 4]>,
    before: GetawayTable,
    after: GetawayTable,
    attempted_x: Option<Signed>,
    successor: Option<GetawaySuccessor>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GetawaySuccessor {
    x: Fixed,
    y: Fixed,
    down_travel: Signed,
    action: ActionName,
    landed_from: LandedFrom,
    facing: Facing,
    release_speed: Fixed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GetawaySolidRow {
    left: u16,
    top: u16,
    right: u16,
    bottom: u16,
    kind: GetawaySolid,
}

#[derive(Clone, Copy, Deserialize)]
enum GetawaySolid {
    Enemy,
    Block,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GetawayTable {
    x: Fixed,
    y: Fixed,
    speed: Fixed,
    down: Fixed,
    side: GetawaySide,
    facing: Facing,
    radius: u16,
    recoil: GetawayPose,
    choice: Option<DeferredChoice>,
    dash: Option<Fixed>,
    vertical_phase: Option<Phase>,
    blast_lift: Option<Side>,
    release_speed: Option<Fixed>,
}

#[derive(Deserialize, Clone, Copy)]
enum GetawaySide {
    Idle,
    Pending,
    Left,
    Right,
}

impl GetawaySide {
    const fn model(self) -> Getaway {
        match self {
            Self::Idle => Getaway::Idle,
            Self::Pending => Getaway::Pending,
            Self::Left => Getaway::Travelling(Side::Left),
            Self::Right => Getaway::Travelling(Side::Right),
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
enum DeferredChoice {
    None,
    Other,
    BackwardLeap,
}

impl GetawayTable {
    fn pose(&self) -> Pose {
        Pose {
            body: Body::Upright,
            action: if self.recoil == GetawayPose::Recoil {
                Action::Recoiling
            } else {
                Action::Still
            },
            facing: self.facing,
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        }
    }

    fn deferred(&self) -> Option<Pose> {
        let action = match self.choice? {
            DeferredChoice::None => None,
            DeferredChoice::Other => Some(Action::StandingUp),
            DeferredChoice::BackwardLeap => Some(Action::Leaping),
        }?;
        Some(Pose {
            action,
            ..self.pose()
        })
    }

    fn position(&self) -> Position {
        Pair {
            x: self.x,
            y: self.y,
        }
    }

    fn samus(&self) -> Samus {
        let pose = self.pose();
        let getaway = self.side.model();
        if let Some(down) = getaway.downward_speed() {
            assert_eq!(down, self.down);
        }
        Samus {
            position: self.position(),
            run: Run {
                speed: self.speed,
                way: Side::of(pose.facing),
                carry: Carry::FollowsPad,
                dash: self.dash.unwrap_or(ZERO),
                dashing: Dashing::Off,
            },
            vertical: Vertical {
                speed: if self.recoil == GetawayPose::Recoil {
                    ZERO
                } else {
                    self.down
                },
                phase: self.vertical_phase.unwrap_or(Phase::Ground),
                bounces: Bounces::None,
            },
            pose,
            choices: Choices::starting_in(pose),
            seat: Seat::Unseated,
            jump_held: JumpHeld::NONE,
            knockback: Knockback::spent(Side::of(pose.facing)),
            getaway,
            getaway_release_speed: self.release_speed,
            pending_proposal: None,
        }
    }
}

impl GetawayVector {
    fn movement_frame(&self, view_left: Px) -> MovementFrame {
        MovementFrame {
            view_left,
            getaway_slowdown: player::movement::GetawaySlowdown::new(self.slowdown).unwrap(),
            getaway_carry: self.carry.unwrap_or(STILL).value(),
            ..getaway_frame()
        }
    }

    fn room(&self) -> Room {
        let mut world = room(&toml::from_str("").unwrap());
        for solid in &self.solid {
            place_solid(&mut world, solid);
        }
        world
    }
}

const fn solid(x: u16, y: u16) -> SpanCell {
    SpanCell {
        cell: corner([x, y]),
        block: Block::Solid,
    }
}

fn place_solid(
    world: &mut Room,
    &GetawaySolidRow {
        left,
        top,
        right,
        bottom,
        kind,
    }: &GetawaySolidRow,
) {
    match kind {
        GetawaySolid::Block => {
            let rows = (top..bottom).step_by(16);
            world
                .blocks
                .extend(rows.flat_map(|y| (left..right).step_by(16).map(move |x| solid(x, y))));
        }
        GetawaySolid::Enemy => {
            let rx = right.abs_diff(left) / 2;
            let ry = bottom.abs_diff(top) / 2;
            world.enemies.push(Hitbox {
                centre: px_pair([left.midpoint(right), top.midpoint(bottom)]),
                radius: px_pair([rx, ry]),
            });
        }
    }
}

fn travels([down, left, right, up]: [Signed; 4]) -> DirectionalTravels {
    DirectionalTravels::from_array([down, left, right, up].map(signed_travel))
}

fn signed_travel(signed: Signed) -> TravelDistance {
    TravelDistance(signed.value())
}

fn getaway_travels(table: Option<[Signed; 4]>) -> DirectionalTravels {
    match table {
        Some([left, right, up, down]) => travels([down, left, right, up]),
        None => TravelledDistances::fresh().travels,
    }
}

fn down_only(distance: TravelDistance) -> DirectionalTravels {
    DirectionalTravels::from_array([
        distance,
        TravelDistance::ZERO,
        TravelDistance::ZERO,
        TravelDistance::ZERO,
    ])
}

fn getaway_frame() -> MovementFrame {
    MovementFrame {
        view_left: Wrapping(0),
        getaway_slowdown: player::movement::GetawaySlowdown::NONE,
        getaway_carry: ZERO,
        sprite_before_movement: player::pose::Sprite::Plain,
        cinematic: player::movement::MovementCinematic::Inactive,
        pad: Buttons(0),
        pressed: Buttons(0),
        items: Set::default().into(),
        spin_turn: player::appearance::SpinTurn::NotFarEnough,
        elevator: player::movement::ElevatorMotion::Held,
        parity: Parity::Even,
        animation_ends: None,
    }
}

fn restored_samus(samus: &Samus) -> Samus {
    toml::from_str(&toml::to_string(samus).unwrap()).unwrap()
}

fn ordinary_cut(
    samus: &mut Samus,
    frame: &MovementFrame,
    body: impl FnMut(Pose) -> Radius,
    room: &Room,
) -> Outcome {
    let rules = MovementRules::default();
    let moves = samus
        .moves(player::movement::MovementTurn::new(
            frame, body, room, &rules,
        ))
        .unwrap();
    samus.react(moves, None, no_cannon_heading).unwrap()
}

fn upright_body(_: Pose) -> Radius {
    px_pair([5, 21])
}

fn check_successor(name: &str, after: &GetawaySuccessor, samus: &Samus) {
    assert_eq!(
        samus.position,
        Pair {
            x: after.x,
            y: after.y
        },
        "{name}: successor position"
    );
    assert_eq!(samus.run.speed, ZERO, "{name}: successor speed");
    assert_eq!(samus.run.dash, ZERO, "{name}: successor dash");
    assert_eq!(
        samus.getaway_release_speed.unwrap_or(ZERO),
        after.release_speed,
        "{name}: successor release speed"
    );
    assert_eq!(
        samus.getaway_release_speed, None,
        "{name}: saved speed consumed"
    );
}

fn check_getaway_successor(vector: &GetawayVector, after: &GetawaySuccessor, mut samus: Samus) {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    let name = &vector.id;
    let mut restored = restored_samus(&samus);
    let frame = getaway_frame();
    let room = vector.room();
    let outcome = ordinary_cut(&mut samus, &frame, upright_body, &room);
    let resumed = ordinary_cut(&mut restored, &frame, upright_body, &room);
    let pose = Pose {
        action: after.action.model(Turn::Ground, Some(after.landed_from)),
        facing: after.facing,
        ..vector.after.pose()
    };
    assert_eq!(samus.pose, pose, "{name}: successor pose");
    assert_eq!(
        outcome.pose_change,
        Some(pose),
        "{name}: successor pose change"
    );
    assert_eq!(
        outcome.recorded_choice,
        Some(pose),
        "{name}: successor recorded choice"
    );
    let travel = down_only(TravelDistance(after.down_travel.value()));
    assert_eq!(outcome.travelled, travel, "{name}: successor travel");
    assert_eq!(
        outcome.floor_response.map(|response| response.kind),
        Some(player::movement::FloorResponseKind::UprightTouchdown),
        "{name}: ordinary landing response"
    );
    check_successor(name, after, &samus);
    assert_eq!(
        (restored, resumed),
        (samus, outcome),
        "{name}: continuation after restore"
    );
}

fn check_getaway_request(
    vector: &GetawayVector,
    frame: &MovementFrame,
    body: impl FnMut(Pose) -> Radius,
) {
    if let Some(attempt) = vector.attempted_x {
        let mut room = vector.room();
        room.enemies.clear();
        let unclipped = ordinary_cut(&mut vector.before.samus(), frame, body, &room);
        let direction = if attempt.value().is_negative() {
            Heading::Left
        } else {
            Heading::Right
        };
        assert_eq!(
            unclipped.travelled[direction],
            TravelDistance(attempt.value()),
            "{}: unclipped request",
            vector.id
        );
    }
}

fn start_body(vector: &GetawayVector, radius: u16, pose: Pose) -> Radius {
    assert_eq!(
        pose,
        vector.before.pose(),
        "{} ({}): only the start body applies",
        vector.id,
        vector.source
    );
    px_pair([5, radius])
}

fn getaway_cut(vector: &GetawayVector, samus: &mut Samus, radius: u16, start: Getaway) -> Outcome {
    let name = format!("{} ({})", vector.id, vector.source);
    let frame = vector.movement_frame(Wrapping(vector.view_left));
    let outcome = ordinary_cut(
        samus,
        &frame,
        |pose| start_body(vector, radius, pose),
        &vector.room(),
    );
    check_getaway_request(vector, &frame, |pose| start_body(vector, radius, pose));
    assert_eq!(
        outcome.pose_change,
        if start == Getaway::Pending {
            Some(samus.pose)
        } else {
            None
        },
        "{name}: pose change"
    );
    assert_eq!(outcome.floor_response, None, "{name}: floor response");
    if start == Getaway::Pending {
        assert_eq!(
            outcome.position_after_moves,
            vector.before.position(),
            "{name}: lift is not travel"
        );
        assert_eq!(
            samus.vertical.speed, vector.before.down,
            "{name}: ordinary motion retained"
        );
    }
    outcome
}

fn check_getaway_motion(vector: &GetawayVector, samus: &Samus, radius: u16, name: &str) {
    let after = &vector.after;
    assert_eq!(samus.position, after.position(), "{name}: position");
    assert_eq!(samus.pose, after.pose(), "{name}: pose");
    assert_eq!(radius, after.radius, "{name}: collision height");
    assert_eq!(samus.getaway, after.side.model(), "{name}: shove state");
    assert_eq!(samus.run.speed, after.speed, "{name}: horizontal speed");
    assert_eq!(
        samus.run.dash,
        after.dash.unwrap_or(ZERO),
        "{name}: retained dash"
    );
    assert_eq!(
        samus.vertical.phase,
        after.vertical_phase.unwrap_or(Phase::Ground),
        "{name}: vertical phase"
    );
}

fn check_getaway_speeds(vector: &GetawayVector, samus: &Samus, name: &str) {
    assert_eq!(
        samus
            .getaway
            .downward_speed()
            .unwrap_or(samus.vertical.speed),
        vector.after.down,
        "{name}: downward speed"
    );
}

fn check_getaway(vector: &GetawayVector) {
    let name = format!("{} ({})", vector.id, vector.source);
    let mut samus = vector.before.samus();
    let mut deferred = vector.before.deferred();
    let mut blast_lift = vector.before.blast_lift;
    let start = samus.getaway;
    let radius = if matches!(start, Getaway::Travelling(_)) {
        21
    } else {
        vector.before.radius
    };
    let travelled = if vector.request == GetawayRequest::Requested {
        samus.request_getaway();
        getaway_travels(vector.travel_before)
    } else {
        let outcome = getaway_cut(vector, &mut samus, radius, start);
        outcome.deferred_motion.discard_pose(&mut deferred);
        outcome.deferred_motion.discard_blast_lift(&mut blast_lift);
        outcome.travelled
    };
    let after = &vector.after;
    check_getaway_motion(vector, &samus, radius, &name);
    assert_eq!(blast_lift, after.blast_lift, "{name}: pending blast lift");
    check_getaway_speeds(vector, &samus, &name);
    assert_eq!(
        travelled,
        getaway_travels(vector.travel_after),
        "{name}: accepted travel"
    );
    assert_eq!(
        deferred,
        after.deferred(),
        "{name}: deferred pose and command"
    );
    check_getaway_release(vector, samus, &name);
}

fn check_getaway_release(vector: &GetawayVector, samus: Samus, name: &str) {
    if let Some(speed) = vector.after.release_speed {
        assert_eq!(
            samus.getaway_release_speed,
            Some(speed),
            "{name}: saved release speed"
        );
    }
    if let Some(successor) = &vector.successor {
        check_getaway_successor(vector, successor, samus);
    }
}

#[test]
fn getaway_release_keeps_the_reduced_speed_through_limit_and_respects_seating() {
    let original = getaway_case("Gm-release-drop");
    let vector = GetawayVector {
        carry: Some(Signed {
            sign: Sign::Negative,
            size: Wrapping(0x0010_8000),
        }),
        attempted_x: Some(Signed {
            sign: Sign::Negative,
            size: Wrapping(0x000F_0000),
        }),
        ..original
    };
    check_getaway(&vector);

    let mut seated = Samus {
        seat: Seat::Seated,
        ..vector.after.samus()
    };
    let frame = getaway_frame();
    let empty = room(&toml::from_str("").unwrap());
    let outcome = ordinary_cut(&mut seated, &frame, upright_body, &empty);
    assert_eq!(
        outcome.travelled[Heading::Down],
        TravelDistance(Wrapping(0x0001_0000))
    );
    assert_eq!(seated.position.y, vector.after.y + Wrapping(0x0001_0000));
    assert_eq!(seated.pose.action, Action::Falling);
    assert_eq!(seated.getaway_release_speed, None);
}

fn getaway_case(id: &str) -> GetawayVector {
    file().getaway.into_iter().find(|v| v.id == id).unwrap()
}

#[test]
fn getaway_retains_non_leap_candidates_and_their_commands() {
    let vector = getaway_case("Gm-damage-choice");
    let mut samus = vector.before.samus();
    let frame = MovementFrame {
        pad: button::LEFT.union(button::JUMP),
        ..getaway_frame()
    };
    let world = vector.room();
    let before = samus.choices;
    let no_choice = ordinary_cut(&mut samus, &frame, upright_body, &world);
    assert_eq!(no_choice.recorded_choice, None);
    assert_eq!(samus.choices, before);
    assert_eq!(samus.pose, before.latest);

    let rules = MovementRules::default();
    let mut moves = samus
        .moves(player::movement::MovementTurn::new(
            &frame,
            upright_body,
            &world,
            &rules,
        ))
        .unwrap();
    let standing = samus.pose;
    let candidate = Pose {
        action: Action::Falling,
        ..standing
    };
    moves.supply_getaway_candidate(Some(player::movement::Choice {
        effects: &[player::movement::Effect::AlongSamusFacing],
        ..player::movement::Choice::instead(candidate)
    }));
    let resolved = samus.react(moves, None, no_cannon_heading).unwrap();
    assert_eq!(resolved.recorded_choice, Some(candidate));
    assert_eq!(samus.pose, candidate);
    assert_eq!(samus.run.way, Side::Right);
    assert_eq!(samus.getaway, Getaway::Travelling(Side::Left));
    assert_eq!(resolved.floor_response, None);
}

#[test]
fn every_getaway_vector() {
    let vectors = file().getaway;
    for vector in &vectors {
        check_getaway(vector);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GetawayHistory {
    id: String,
    source: String,
    entries: Vec<String>,
    start_pose: Option<HistoryPose>,
    prior: HistoryPose,
    older: HistoryPose,
    without_handoff: Option<WithoutHandoff>,
    turns: vector_file::NonEmpty<HistoryTurn>,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
enum HistoryPose {
    Crouching,
    Falling,
    JumpLanding,
    None,
    Recoiling,
    Standing,
}

impl HistoryPose {
    fn model(self) -> Option<Pose> {
        self.action().map(|action| Pose {
            body: Body::Upright,
            action,
            facing: Facing::Right,
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        })
    }

    const fn action(self) -> Option<Action> {
        match self {
            Self::None => None,
            Self::Standing => Some(Action::Still),
            Self::Crouching => Some(Action::Crouching),
            Self::Recoiling => Some(Action::Recoiling),
            Self::Falling => Some(Action::Falling),
            Self::JumpLanding => Some(Action::Landing(LandedFrom::Jump)),
        }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum GetawayTurn {
    Arm,
    Start,
    Travel,
    Release,
    Ordinary,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryTurn {
    turn: GetawayTurn,
    choice: Option<HistoryPose>,
    command: Option<HistoryCommand>,
    visible_pose: Option<HistoryPose>,
    recorded_choice: HistoryPose,
    prior: HistoryPose,
    older: HistoryPose,
    heading: Option<ReleaseHeading>,
    down_speed: Option<Fixed>,
    down_travel: Option<Signed>,
    release_speed: Option<Fixed>,
}

#[derive(Deserialize, Clone, Copy)]
enum HistoryCommand {
    EndDash,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum ReleaseHeading {
    None,
    Down,
}

#[derive(Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct WithoutHandoff {
    visible_pose: HistoryPose,
    heading: ReleaseHeading,
    down_speed: Fixed,
    down_travel: Signed,
    release_speed: Fixed,
}

impl WithoutHandoff {
    fn check(&self, start: Samus, play: impl FnOnce(&mut Samus) -> Outcome, name: &str) {
        assert_ne!(start.getaway_release_speed, None, "{name}: release handoff");
        let mut samus = Samus {
            getaway_release_speed: None,
            ..start
        };
        let out = play(&mut samus);
        let travelled = down_only(TravelDistance(self.down_travel.value()));
        assert_eq!(out.travelled, travelled, "{name}: without handoff travel");
        assert_eq!(
            samus.position.x, start.position.x,
            "{name}: without handoff X"
        );
        assert_eq!(
            samus.position.y,
            start.position.y + self.down_travel.value(),
            "{name}: without handoff Y"
        );
        assert_eq!(
            Some(samus.pose),
            self.visible_pose.model(),
            "{name}: without handoff pose"
        );
        assert_eq!(
            samus.vertical.phase,
            self.heading.phase(),
            "{name}: without handoff heading"
        );
        assert_eq!(
            samus.vertical.speed, self.down_speed,
            "{name}: without handoff speed"
        );
        assert_eq!(
            samus.getaway_release_speed,
            saved_release(self.release_speed),
            "{name}: without handoff saved speed"
        );
    }
}

fn saved_release(speed: Fixed) -> Option<Fixed> {
    Some(speed).filter(|&value| value != ZERO)
}

impl ReleaseHeading {
    fn phase(&self) -> Phase {
        match self {
            Self::None => Phase::Ground,
            Self::Down => Phase::Falling,
        }
    }
}

impl HistoryTurn {
    fn candidate(&self) -> Option<player::movement::Choice> {
        let pose = self.choice?.model()?;
        let effects = match self.command {
            Some(HistoryCommand::EndDash) => std::slice::from_ref(&Effect::LoseDash),
            None => &[],
        };
        Some(player::movement::Choice {
            effects,
            ..player::movement::Choice::instead(pose)
        })
    }

    fn held_room(&self) -> Room {
        let mut world = room(&toml::from_str("floor_top = 160").unwrap());
        if self.turn == GetawayTurn::Release {
            world.enemies.push(Hitbox {
                centre: px_pair([78, 139]),
                radius: px_pair([8, 8]),
            });
        }
        world
    }

    fn vertical_speed(&self) -> Option<Fixed> {
        self.down_speed.or(
            if matches!(self.heading, Some(ReleaseHeading::None))
                || matches!(self.visible_pose, Some(HistoryPose::JumpLanding))
            {
                Some(ZERO)
            } else {
                None
            },
        )
    }

    fn check_motion(&self, samus: &Samus, out: &Outcome, name: &str) {
        if let Some(pose) = self.visible_pose {
            assert_eq!(Some(samus.pose), pose.model(), "{name}: visible pose");
        }
        if let Some(heading) = &self.heading {
            assert_eq!(samus.vertical.phase, heading.phase(), "{name}: heading");
        }
        if let Some(rate) = self.vertical_speed() {
            assert_eq!(samus.vertical.speed, rate, "{name}: vertical speed");
        }
        let down = self
            .down_travel
            .map(|travel| TravelDistance(travel.value()));
        if let Some(downward) = down {
            assert_eq!(
                out.travelled[Heading::Down],
                downward,
                "{name}: down travel"
            );
        }
        if let (Some(vertical_speed), GetawayTurn::Ordinary) = (down, self.turn) {
            let expected = down_only(vertical_speed);
            assert_eq!(out.travelled, expected, "{name}: ordinary accepted travel");
        }
        if let Some(release_speed) = self.release_speed {
            assert_eq!(
                samus.getaway_release_speed,
                saved_release(release_speed),
                "{name}: saved speed"
            );
        }
    }

    fn play(
        &self,
        samus: &mut Samus,
        movement: player::movement::MovementTurn<'_, Room, impl FnMut(Pose) -> Radius>,
    ) -> Outcome {
        let mut moves = samus.moves(movement).unwrap();
        if matches!(self.turn, GetawayTurn::Travel | GetawayTurn::Release) {
            moves.supply_getaway_candidate(self.candidate());
        }
        let out = samus.react(moves, None, no_cannon_heading).unwrap();
        if self.turn == GetawayTurn::Arm {
            let completed = *samus;
            samus.request_getaway();
            assert_eq!(
                samus,
                &Samus {
                    getaway: Getaway::Pending,
                    ..completed
                }
            );
        }
        out
    }
}

fn check_release_motion(samus: &Samus, out: &Outcome, base: &GetawayVector, name: &str) {
    assert_eq!(
        samus.getaway,
        base.after.side.model(),
        "{name}: shove state"
    );
    assert_eq!(
        out.position_after_moves,
        base.after.position(),
        "{name}: stopped position"
    );
    assert_eq!(
        out.travelled,
        getaway_travels(base.travel_after),
        "{name}: shove travel"
    );
    assert_eq!(out.floor_response, None, "{name}: shove floor response");
    assert_eq!(
        samus.run.speed, base.after.speed,
        "{name}: horizontal speed"
    );
    assert_eq!(samus.run.dash, ZERO, "{name}: dash cleared");
    assert_eq!(samus.run.carry, Carry::FollowsPad, "{name}: acceleration");
    assert_eq!(
        samus.getaway_release_speed, base.after.release_speed,
        "{name}: saved release speed"
    );
}

fn history_start(
    vector: &GetawayHistory,
    before: &GetawayTable,
    release: Option<&GetawayVector>,
) -> Samus {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    let initial = match release {
        Some(base) => base.before.samus(),
        None => before.samus(),
    };
    let pose = match vector.start_pose {
        Some(pose) => pose.model().unwrap(),
        None => initial.pose,
    };
    Samus {
        pose,
        choices: Choices {
            latest: vector.prior.model().unwrap(),
            before: vector.older.model(),
        },
        ..initial
    }
}

fn history_before() -> GetawayTable {
    toml::from_str(
        r#"
x = 0x0060_0000
y = 0x008B_FFFF
speed = 0x0000_0000
down = 0x0000_0000
side = "Idle"
facing = "Right"
radius = 21
recoil = "Ordinary"
"#,
    )
    .unwrap()
}

impl GetawayVector {
    fn released_for(&self, history: &GetawayHistory) -> Option<&Self> {
        if history.turns.first().turn == GetawayTurn::Release {
            Some(self)
        } else {
            None
        }
    }
}

fn turn_room(turn: &HistoryTurn, release: Option<&GetawayVector>) -> Room {
    match release {
        Some(released) => released.room(),
        None => turn.held_room(),
    }
}

fn stop_frame(stop: Option<&GetawayVector>) -> MovementFrame {
    match stop {
        Some(base) => base.movement_frame(Wrapping(0)),
        None => getaway_frame(),
    }
}

impl HistoryTurn {
    fn played(&self, player: &mut Samus, release: Option<&GetawayVector>) -> Outcome {
        let world = turn_room(self, release);
        let frame = stop_frame(release.filter(|_| self.turn == GetawayTurn::Release));
        let rules = MovementRules::default();
        self.play(
            player,
            MovementTurn::new(&frame, upright_body, &world, &rules),
        )
    }

    fn check_choices(&self, samus: &Samus, out: &Outcome, name: &str) {
        let label = self.turn;
        assert_eq!(
            out.recorded_choice,
            self.recorded_choice.model(),
            "{name}: {label:?} recorded choice"
        );
        assert_eq!(
            samus.choices.latest,
            self.prior.model().unwrap(),
            "{name}: {label:?} prior pose"
        );
        assert_eq!(
            samus.choices.before,
            self.older.model(),
            "{name}: {label:?} older pose"
        );
    }
}

fn checkpoint_after(label: GetawayTurn, samus: &Samus, name: &str) -> Option<Samus> {
    match label {
        GetawayTurn::Start | GetawayTurn::Release => {
            let reloaded = restored_samus(samus);
            assert_eq!(&reloaded, samus, "{name}: {label:?} checkpoint");
            Some(reloaded)
        }
        GetawayTurn::Arm | GetawayTurn::Travel | GetawayTurn::Ordinary => None,
    }
}

fn without_handoff<'v>(
    restored: Option<&Samus>,
    label: GetawayTurn,
    comparison: &mut Option<&'v WithoutHandoff>,
) -> Option<&'v WithoutHandoff> {
    match (restored, label) {
        (Some(_), GetawayTurn::Ordinary) => comparison.take(),
        (None, _)
        | (
            Some(_),
            GetawayTurn::Arm | GetawayTurn::Start | GetawayTurn::Travel | GetawayTurn::Release,
        ) => None,
    }
}

fn check_getaway_history(vector: &GetawayHistory, release_drop: &GetawayVector) {
    let name = format!("{} ({})", vector.id, vector.source);
    let release = release_drop.released_for(vector);
    let mut samus = history_start(vector, &history_before(), release);
    let mut checkpoint = None;
    let mut comparison = vector.without_handoff.as_ref();
    for turn in &vector.turns {
        let label = turn.turn;
        let stop = release.filter(|_| label == GetawayTurn::Release);
        let out = turn.played(&mut samus, release);
        turn.check_motion(&samus, &out, &format!("{name}: {label:?}"));
        if let Some(base) = stop {
            check_release_motion(&samus, &out, base, &name);
        }
        turn.check_choices(&samus, &out, &name);
        let restored = checkpoint.take();
        if let (Some(restored_state), Some(expected)) = (
            restored,
            without_handoff(restored.as_ref(), label, &mut comparison),
        ) {
            expected.check(restored_state, |player| turn.played(player, release), &name);
        }
        if let Some(mut restored_player) = restored {
            let resumed = turn.played(&mut restored_player, release);
            assert_eq!(
                (restored_player, resumed),
                (samus, out),
                "{name}: replay of {label:?}"
            );
        }
        checkpoint = checkpoint_after(label, &samus, &name);
    }
    assert_eq!(checkpoint, None, "{name}: checkpoint has no continuation");
    assert_eq!(comparison, None, "{name}: missing handoff comparison");
}

fn release_choice(vectors: &VectorFile) -> &HistoryTurn {
    vectors
        .getaway_history
        .iter()
        .find(|v| v.id == "Gm-release-choice")
        .unwrap()
        .turns
        .first()
}

fn fitted_body(pose: Pose) -> Radius {
    match (pose.body, pose.action) {
        (Body::Upright, Action::Falling) => px_pair([5, 27]),
        (Body::Crouched, _) => px_pair([5, 16]),
        _ => px_pair([5, 21]),
    }
}

fn check_crouched(samus: &Samus, out: &Outcome, recoil: Pose) {
    assert_eq!(samus.run.way, Side::Left);
    let crouch = Pose {
        body: Body::Crouched,
        action: Action::Still,
        ..recoil
    };
    assert_eq!(samus.pose, crouch);
    assert_eq!(out.pose_change, Some(crouch));
    assert_eq!(out.recorded_choice, Some(crouch));
    assert_eq!(samus.choices.latest, crouch);
    assert_eq!(samus.choices.before, Some(recoil));
    assert_eq!(samus.vertical.phase, Phase::Ground);
    assert_eq!(samus.vertical.speed, ZERO);
}

fn substituted_release(
    samus: &mut Samus,
    frame: &MovementFrame,
    world: &Room,
    release: &HistoryTurn,
) -> Outcome {
    let rules = MovementRules::default();
    let mut moves = samus
        .moves(player::movement::MovementTurn::new(
            frame,
            fitted_body,
            world,
            &rules,
        ))
        .unwrap();
    moves.supply_getaway_candidate(Some(player::movement::Choice {
        effects: &[
            player::movement::Effect::LoseDash,
            player::movement::Effect::AlongSamusFacing,
        ],
        ..release.candidate().unwrap()
    }));
    samus.react(moves, None, no_cannon_heading).unwrap()
}

#[test]
fn getaway_release_drops_the_command_when_fit_substitutes_a_pose() {
    let vectors = file();
    let base = vectors
        .getaway
        .iter()
        .find(|v| v.id == "Gm-release-drop")
        .unwrap();
    let release = release_choice(&vectors);
    let mut samus = base.before.samus();
    let recoil = samus.pose;
    let world = Room {
        ceiling_bottom: Some(112),
        ..base.room()
    };
    let frame = base.movement_frame(Wrapping(0));
    let out = substituted_release(&mut samus, &frame, &world, release);
    check_release_motion(&samus, &out, base, "substituted release");
    check_crouched(&samus, &out, recoil);

    let mut restored = restored_samus(&samus);
    let ordinary = ordinary_cut(&mut samus, &frame, fitted_body, &world);
    let resumed = ordinary_cut(&mut restored, &frame, fitted_body, &world);
    assert_eq!((restored, resumed), (samus, ordinary));
    assert_eq!(samus.getaway_release_speed, None);
}

#[test]
fn every_getaway_history_vector() {
    let vectors = file();
    let release_drop = vectors
        .getaway
        .iter()
        .find(|v| v.id == "Gm-release-drop")
        .unwrap();
    for vector in &vectors.getaway_history {
        check_getaway_history(vector, release_drop);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreatedVector {
    id: String,
    source: String,
    entries: Vec<String>,
    creation: Creation,
    after: WholeState,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoodVector {
    id: String,
    source: String,
    entries: Vec<String>,
    before: WholeState,
    after: WholeState,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Creation {
    position: [Fixed; 2],
    pose: BodilessPose,
}

impl Creation {
    fn standing_facing(&self) -> Facing {
        let pose = self.pose.without_radius;
        let standing = Pose {
            body: Body::Upright,
            action: Action::Still,
            facing: pose.facing,
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        };
        assert_eq!(pose, standing, "a creation outside `NewlyCreated`'s scope");
        pose.facing
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(try_from = "PoseTable")]
struct BodilessPose {
    without_radius: Pose,
}

#[derive(Debug, thiserror::Error)]
enum BodilessPoseError {
    #[error("a creation's or a stand's pose gives no radius")]
    GivesRadius,
}

impl TryFrom<PoseTable> for BodilessPose {
    type Error = BodilessPoseError;

    fn try_from(table: PoseTable) -> Result<Self, Self::Error> {
        match table.radius {
            Some(_) => Err(BodilessPoseError::GivesRadius),
            None => Ok(Self {
                without_radius: table.pose(),
            }),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WholeState {
    position: [Fixed; 2],
    pose: BodilessPose,
    speed_x: Signed,
    dash: Fixed,
    speed_y: Signed,
    bounces: u8,
    dashing: Dashing,
    falling: VerticalFall,
    motion: MotionName,
    seated: Seat,
    jump_held: u16,
    handover: FrameBefore,
    last_draw_held: JumpButton,
    knockback: KnockbackTable,
    getaway: GetawaySide,
    release_speed: Observation<Fixed>,
    choices: ChoicesTable,
    travelled: DistanceMap,
}

impl WholeState {
    fn expected(&self) -> ExpectedState {
        let [x, y] = self.position;
        ExpectedState {
            x: Some(x),
            y: Some(y),
            pose: Some(self.pose.without_radius),
            speed_x: Some(self.speed_x),
            dash: Some(self.dash),
            speed_y: Some(self.speed_y),
            bounces: Some(self.bounces),
            dashing: Some(self.dashing),
            falling: Some(self.falling),
            motion: Some(self.motion),
            seated: Some(self.seated),
            jump_held: Some(self.jump_held),
            handover: Some(self.handover),
            knockback_time: Some(self.knockback.time),
            knockback_side: Some(self.knockback.side),
            knockback_push: Some(self.knockback.push),
            getaway: Some(self.getaway),
            release_speed: Some(self.release_speed),
            latest_choice: Some(self.choices.latest.without_radius),
            choice_before: Some(self.choices.before),
        }
    }

    fn samus(&self) -> Samus {
        let before = Before {
            position: self.position,
            speed_x: Some(self.speed_x),
            dash: Some(self.dash),
            speed_y: Some(self.speed_y),
            bounces: self.bounces,
            falling: Some(self.falling),
            jump_held: self.jump_held,
            handover: Some(self.handover),
            dashing: Some(self.dashing),
            knockback: Some(self.knockback),
            motion: Some(self.motion),
            vertical_motion: Some(VerticalPermission::MayMove),
        };
        Samus {
            seat: self.seated,
            getaway: self.getaway.model(),
            getaway_release_speed: self.release_speed.into(),
            pending_proposal: None,
            choices: Choices {
                latest: self.choices.latest.without_radius,
                before: self.choices.before.pose(),
            },
            ..start(&before, self.pose.without_radius)
        }
    }

    const fn last_draw(&self) -> JumpButton {
        self.last_draw_held
    }

    fn travels(&self) -> TravelledDistances {
        TravelledDistances {
            travels: self.travelled.model(),
        }
    }

    fn compared(
        &self,
        samus: &Samus,
        last_draw: JumpButton,
        travels: &TravelledDistances,
    ) -> Vec<Compared> {
        let mut fields = state_fields(&self.expected(), samus);
        fields.push(part(
            "last_draw_held",
            Some(self.last_draw_held),
            last_draw,
            debug_value,
        ));
        fields.extend(compared_travels(Some(&self.travelled), &travels.travels));
        fields
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChoicesTable {
    latest: BodilessPose,
    before: EarlierChoice,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(untagged)]
enum EarlierChoice {
    None(NoChoice),
    Chosen(BodilessPose),
}

#[derive(Deserialize, Clone, Copy)]
enum NoChoice {
    None,
}

impl EarlierChoice {
    const fn pose(self) -> Option<Pose> {
        match self {
            Self::None(NoChoice::None) => None,
            Self::Chosen(pose) => Some(pose.without_radius),
        }
    }
}

fn failing(id: &str, source: &str, fields: Vec<Compared>) -> Option<String> {
    let differ: Vec<String> = fields
        .into_iter()
        .filter_map(|comparison| comparison.mismatch(None))
        .collect();
    if differ.is_empty() {
        None
    } else {
        Some(format!("{id} ({source}): {}", differ.join("; ")))
    }
}

fn failed_creation(vector: &CreatedVector) -> Option<String> {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    let [x, y] = vector.creation.position;
    let place = Position { x, y };
    let made = Samus::appears(place, vector.creation.standing_facing());
    let fields = vector
        .after
        .compared(&made.samus, made.last_draw, &made.travelled);
    failing(&vector.id, &vector.source, fields)
}

fn failed_stand(vector: &StoodVector) -> Option<String> {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    let mut samus = vector.before.samus();
    samus.stand_facing_left();
    let fields = vector
        .after
        .compared(&samus, vector.before.last_draw(), &vector.before.travels());
    failing(&vector.id, &vector.source, fields)
}

#[test]
fn every_creation() {
    let creations = file().created;
    let failed: Vec<String> = creations.iter().filter_map(failed_creation).collect();
    assert_eq!(
        failed.len(),
        0,
        "{} of {} creations fail:\n{}",
        failed.len(),
        creations.len(),
        failed.join("\n")
    );
}

#[test]
fn every_stand() {
    let stands = file().stood;
    let failed: Vec<String> = stands.iter().filter_map(failed_stand).collect();
    assert_eq!(
        failed.len(),
        0,
        "{} of {} stands fail:\n{}",
        failed.len(),
        stands.len(),
        failed.join("\n")
    );
}

fn marked_state(first: usize) -> String {
    let m = |n: usize| format!("%{}%", first.wrapping_add(n));
    format!(
        r#"{{ position = [0x0000_0000, 0x0000_0000], pose = {{ body = "Upright", action = "Still", facing = "Right"{} }}, speed_x = {{ sign = "Positive", size = 0x0000_0000 }}, dash = 0x0000_0000, speed_y = {{ sign = "Positive", size = 0x0000_0000 }}, bounces = 0, dashing = "Off", falling = "Steady", motion = "Follows", seated = "Unseated", jump_held = 0, handover = "Other", last_draw_held = "Up", knockback = {{ time = 0, side = "Left", push = "None"{} }}, getaway = "Idle", release_speed = "Absent", choices = {{ latest = {{ body = "Upright", action = "Still", facing = "Right"{} }}, before = {{ body = "Upright", action = "Still", facing = "Left"{} }}{} }}, travelled = {{ left = {{ sign = "Positive", size = 0x0000_0000 }}, right = {{ sign = "Positive", size = 0x0000_0000 }}, up = {{ sign = "Positive", size = 0x0000_0000 }}, down = {{ sign = "Positive", size = 0x0000_0000 }}{} }}{} }}"#,
        m(0),
        m(1),
        m(2),
        m(3),
        m(4),
        m(5),
        m(6)
    )
}

const STATE_MARKS: usize = 7;

fn created_tables() -> String {
    format!(
        r#"
id = "created-tables"
source = "constructed"
entries = ["NewlyCreated"]
creation = {{ position = [0x0000_0000, 0x0000_0000], pose = {{ body = "Upright", action = "Still", facing = "Right"%0% }}%1% }}
after = {}
"#,
        marked_state(2)
    )
}

const CREATED_MARKS: usize = 2 + STATE_MARKS;

fn stood_tables() -> String {
    format!(
        r#"
id = "stood-tables"
source = "constructed"
entries = ["TheIntroStandsSamusLeft"]
before = {}
after = {}
"#,
        marked_state(0),
        marked_state(STATE_MARKS)
    )
}

const STOOD_MARKS: usize = 2 * STATE_MARKS;

const REFUSED_CREATION_EDITS: &[TextEdit] = &[
    TextEdit {
        from: "getaway = \"Idle\"",
        to: "getaway = \"Resting\"",
    },
    TextEdit {
        from: "getaway = \"Idle\"",
        to: "getaway = \"Travelling\"",
    },
    TextEdit {
        from: "release_speed = \"Absent\"",
        to: "release_speed = \"None\"",
    },
    TextEdit {
        from: "motion = \"Follows\"",
        to: "motion = \"Follow\"",
    },
    TextEdit {
        from: "facing = \"Right\" }, speed_x",
        to: "facing = \"Right\", radius = [5, 21] }, speed_x",
    },
    TextEdit {
        from: "facing = \"Right\" } }",
        to: "facing = \"Right\", radius = [5, 21] } }",
    },
    TextEdit {
        from: ", last_draw_held = \"Up\"",
        to: "",
    },
    TextEdit {
        from: ", seated = \"Unseated\"",
        to: "",
    },
];

const ACCEPTED_CREATION_EDITS: &[TextEdit] = &[
    TextEdit {
        from: "getaway = \"Idle\"",
        to: "getaway = \"Left\"",
    },
    TextEdit {
        from: "release_speed = \"Absent\"",
        to: "release_speed = { Present = 0x0001_8000 }",
    },
];

#[test]
fn a_creation_or_a_stand_refuses_unknown_or_missing_parts() {
    let created = created_tables();
    assert_eq!(
        misread_keys::<CreatedVector>(&created, CREATED_MARKS),
        Vec::<String>::new()
    );
    let stood = stood_tables();
    assert_eq!(
        misread_keys::<StoodVector>(&stood, STOOD_MARKS),
        Vec::<String>::new()
    );
    let known = with_unknown_key(&created, CREATED_MARKS, None);
    for &TextEdit { from, to } in REFUSED_CREATION_EDITS {
        let unknown = known.replacen(from, to, 1);
        assert_ne!(unknown, known, "{from} is in the creation");
        assert_ne!(
            toml::from_str::<CreatedVector>(&unknown).err(),
            None,
            "{unknown}"
        );
    }
    for &TextEdit { from, to } in ACCEPTED_CREATION_EDITS {
        let other = known.replacen(from, to, 1);
        assert_eq!(
            toml::from_str::<CreatedVector>(&other).err(),
            None,
            "{other}"
        );
    }
    let made: CreatedVector = toml::from_str(&known).unwrap();
    assert_ne!(
        made.after.choices.before.pose(),
        None,
        "an earlier pose read"
    );
}

mod spin_end_offers {
    use super::{ActionName, ButtonName, PoseTable, Vector, WorldTable, file, receipt};
    use enum_map::EnumMap;
    use player::appearance::{
        Appearance, AppearanceContent, AppearanceFrame, AppearanceRules, BoostSound, ButtonHold,
        Charge, Dash, DrawVerticalHeading, Figure, FramePart, Inputs, Liquid, Pace, Paces,
        PaletteOpportunity, PulseColours, update,
    };
    use player::pose::{Action, Gun, Sprite};
    use render::RowColours;
    use sound::{
        CueAllowance, CueId, CueQueue, EffectBank, EffectBankRow, EffectDisposition,
        EffectOccasion, EffectOffer, EffectSender, OfferCurrent, OfferPermission, SenderCheckpoint,
        SoundGroup, SoundsWaiting,
    };
    use std::collections::VecDeque;
    use types::{Set, WholeEnergy, ZERO, set_of};

    const TOUCHDOWN_END: EffectOffer =
        EffectOffer::new(CueId::SpinEnded, EffectOccasion::Touchdown);
    const DRAW_END: EffectOffer = EffectOffer::usual(CueId::SpinEnded);
    const LAND: EffectOffer = EffectOffer::usual(CueId::Land);
    const SCREW_END: EffectOffer = EffectOffer::usual(CueId::ScrewAttackEnded);

    const SPIN_ROWS: [EffectBankRow; 5] = [
        EffectBankRow::new(
            CueId::PlainSpin,
            SoundGroup::Action,
            EffectOccasion::Usual,
            CueAllowance::Six,
        ),
        EffectBankRow::new(
            CueId::SpinEnded,
            SoundGroup::Action,
            EffectOccasion::Touchdown,
            CueAllowance::Six,
        ),
        EffectBankRow::new(
            CueId::SpinEnded,
            SoundGroup::Action,
            EffectOccasion::Usual,
            CueAllowance::Fifteen,
        ),
        EffectBankRow::new(
            CueId::ScrewAttackEnded,
            SoundGroup::Action,
            EffectOccasion::Usual,
            CueAllowance::Six,
        ),
        EffectBankRow::new(
            CueId::Land,
            SoundGroup::Contact,
            EffectOccasion::Usual,
            CueAllowance::Six,
        ),
    ];

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Admission {
        offer: EffectOffer,
        queue: SoundGroup,
        allowance: CueAllowance,
        waiting: u8,
        result: EffectDisposition,
    }

    impl Admission {
        const fn joined(
            offer: EffectOffer,
            queue: SoundGroup,
            allowance: CueAllowance,
            waiting: u8,
        ) -> Self {
            Self {
                offer,
                queue,
                allowance,
                waiting,
                result: EffectDisposition::Joined,
            }
        }

        const fn at_limit(offer: EffectOffer, allowance: CueAllowance, waiting: u8) -> Self {
            Self {
                offer,
                queue: SoundGroup::Action,
                allowance,
                waiting,
                result: EffectDisposition::AtLimit,
            }
        }
    }

    fn landing_offers(frame: &Vector, sprite: Sprite) -> Vec<EffectOffer> {
        let before = Figure {
            pose: frame.pose.pose(),
            sprite,
        };
        let moved = receipt(frame);
        assert_ne!(moved.outcome.floor_response, None);
        let after = Figure {
            pose: moved.state.pose,
            sprite: moved.outcome.sprite,
        };
        let mut offers = moved.outcome.touchdown_requests;
        offers.extend(drawing(before, after));
        offers
    }

    #[test]
    fn accepted_touchdown_and_drawing_have_distinct_ordered_offers() {
        let movement = file();
        for (id, sprite, expected) in [
            (
                "C-output-spin-soft",
                Sprite::Plain,
                [TOUCHDOWN_END, LAND, DRAW_END],
            ),
            (
                "C-output-spin-soft",
                Sprite::ScrewAttack,
                [SCREW_END, LAND, DRAW_END],
            ),
        ] {
            let vector = movement.vector.iter().find(|row| row.id == id).unwrap();
            let frame = Vector {
                sprite_before_movement: Some(sprite),
                ..vector.clone()
            };
            let offers = landing_offers(&frame, sprite);
            assert_eq!(offers, expected);
            assert_admission(
                &offers,
                5,
                &[
                    Admission::joined(expected[0], SoundGroup::Action, CueAllowance::Six, 5),
                    Admission::joined(LAND, SoundGroup::Contact, CueAllowance::Six, 0),
                    Admission::joined(DRAW_END, SoundGroup::Action, CueAllowance::Fifteen, 6),
                ],
            );
        }
    }

    #[test]
    fn accepted_touchdown_and_drawing_use_their_own_limits() {
        let frame = file()
            .vector
            .into_iter()
            .find(|row| row.id == "C-output-spin-end")
            .unwrap();
        let offers = landing_offers(&frame, Sprite::Plain);
        assert_eq!(offers, [TOUCHDOWN_END, DRAW_END]);
        for (waiting, drawing) in [
            (
                6,
                Admission::joined(DRAW_END, SoundGroup::Action, CueAllowance::Fifteen, 6),
            ),
            (
                14,
                Admission::joined(DRAW_END, SoundGroup::Action, CueAllowance::Fifteen, 14),
            ),
            (15, Admission::at_limit(DRAW_END, CueAllowance::Fifteen, 15)),
        ] {
            assert_admission(
                &offers,
                waiting,
                &[
                    Admission::at_limit(TOUCHDOWN_END, CueAllowance::Six, waiting),
                    drawing,
                ],
            );
        }
    }

    #[test]
    fn ending_a_spin_in_the_air_only_offers_at_drawing() {
        let air = airborne_spin_end();
        let before = Figure {
            pose: air.pose.pose(),
            sprite: Sprite::Plain,
        };
        let moved = receipt(&air);
        assert_eq!(moved.outcome.floor_response, None);
        assert_eq!(moved.outcome.touchdown_requests, []);
        assert_eq!(moved.state.pose.action, Action::Jumping);
        let after = Figure {
            pose: moved.state.pose,
            sprite: moved.outcome.sprite,
        };
        let offers = drawing(before, after);
        assert_eq!(offers, [DRAW_END]);
        assert_admission(
            &offers,
            6,
            &[Admission::joined(
                DRAW_END,
                SoundGroup::Action,
                CueAllowance::Fifteen,
                6,
            )],
        );
    }

    fn airborne_spin_end() -> Vector {
        let original = file()
            .vector
            .into_iter()
            .find(|row| row.id == "C-output-spin-end")
            .unwrap();
        let next = PoseTable {
            action: ActionName::Jumping,
            radius: Some([5, 19]),
            gun: Some(Gun::Drawn),
            landed_from: None,
            ..original.next_pose.unwrap()
        };
        let ground = original.world;
        Vector {
            world: WorldTable {
                floor_top: None,
                ..ground
            },
            next_pose: Some(next),
            pad: Vec::from([ButtonName::Shoot]),
            pressed: Vec::from([ButtonName::Shoot]),
            ..original
        }
    }

    fn assert_admission(offers: &[EffectOffer], waiting: u8, expected: &[Admission]) {
        let bank = EffectBank::new(&SPIN_ROWS).unwrap();
        let initial = std::iter::repeat_n(CueId::PlainSpin, usize::from(waiting))
            .collect::<VecDeque<CueId>>();
        let queue = CueQueue::try_from(initial).unwrap();
        let defaults = SenderCheckpoint::new(OfferCurrent::ENABLED);
        let seed = SenderCheckpoint {
            senders: defaults.senders.map(|group, sender| match group {
                SoundGroup::Action => sound::sender::SenderState {
                    queue: queue.clone(),
                    ..sender
                },
                SoundGroup::Ambient | SoundGroup::Contact => sender,
            }),
            ..defaults
        };
        let mut sender = EffectSender::restore(&bank, seed.clone()).unwrap();
        let actual: Vec<Admission> = offers
            .iter()
            .map(|&offer| admitted(&mut sender, offer))
            .collect();
        assert_eq!(actual, expected);
        assert_final_queues(&seed, sender.state(), expected);
    }

    fn admitted(sender: &mut EffectSender, offer: EffectOffer) -> Admission {
        let report = sender.offer(offer).unwrap();
        assert_eq!(EffectOffer::new(report.cue, report.occasion), offer);
        assert_eq!(report.permission, OfferPermission::Enabled);
        Admission {
            offer,
            queue: report.queue,
            allowance: report.allowance,
            waiting: report.waiting.get(),
            result: report.result,
        }
    }

    fn assert_final_queues(
        before: &SenderCheckpoint,
        after: &SenderCheckpoint,
        expected: &[Admission],
    ) {
        assert_eq!(after.request_lines, before.request_lines);
        assert_eq!(after.current, before.current);
        for (group, sender) in &after.senders {
            assert_eq!(sender.progress, before.senders[group].progress);
            let joined = joined_offers(group, expected);
            let expected_queue = before.senders[group]
                .queue
                .cues()
                .iter()
                .copied()
                .chain(joined)
                .collect::<VecDeque<CueId>>();
            assert_eq!(sender.queue.cues(), &expected_queue);
        }
    }

    fn joined_offers(group: SoundGroup, expected: &[Admission]) -> Vec<CueId> {
        expected
            .iter()
            .filter(|admission| admission.queue == group)
            .filter(|admission| admission.result == EffectDisposition::Joined)
            .map(|admission| admission.offer.cue)
            .collect()
    }

    fn drawing(figure: Figure, figure_after: Figure) -> Vec<sound::EffectOffer> {
        let black = RowColours::BLACK;
        let colours = PulseColours {
            hurt: black,
            suits: EnumMap::from_array(std::array::repeat(black)),
            cinematic_grey: black,
        };
        let paces = Paces {
            plain: Pace(Vec::new()),
            boosted: EnumMap::from_array(std::array::repeat(Pace(Vec::new()))),
        };
        let frame = drawing_frame(figure, figure_after);
        let updated = update(
            Appearance::initialized(WholeEnergy::ZERO),
            &frame,
            BoostSound::Observed(SoundsWaiting::NONE),
            &player::appearance::AppearanceModel {
                content: AppearanceContent {
                    clips: &[],
                    paces: &paces,
                    pulse_colours: &colours,
                },
                rules: &AppearanceRules::VANILLA,
            },
        )
        .unwrap();
        updated.outputs.offers().collect::<Vec<EffectOffer>>()
    }

    fn drawing_frame(figure: Figure, figure_after: Figure) -> AppearanceFrame {
        AppearanceFrame {
            inputs: Inputs {
                figure,
                figure_after,
                moves: Set::default(),
                dash: Dash::Off,
                run_held: ButtonHold::Released,
                heading_down: DrawVerticalHeading::NotDown,
                vertical_speed: ZERO,
                energy: WholeEnergy::ZERO,
                items: Set::default().into(),
                liquid: Liquid::NONE,
                activities: Set::default(),
                shoot_held: ButtonHold::Released,
                charge: Charge::new(0).unwrap(),
            },
            parts: set_of([FramePart::Preparation, FramePart::Drawing]),
            item_controls: types::item_controls::ItemControlOutcome::Skipped,
            palette: PaletteOpportunity::Absent,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PhysicalButtons {
    held: Vec<ControllerButton>,
    fresh: Vec<ControllerButton>,
}

impl PhysicalButtons {
    fn sample(&self) -> ControllerSample {
        ControllerSample {
            held: Set::from_fn(|button| self.held.contains(&button)),
            pressed: Set::from_fn(|button| self.fresh.contains(&button)),
        }
    }
}

#[derive(Deserialize)]
enum DrawVisit {
    Drawn,
    Skipped,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
enum HeldShoot {
    Held,
    Up,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
enum FreshShoot {
    New,
    None,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct ShootRead {
    held: HeldShoot,
    fresh: FreshShoot,
    prior_fresh: FreshShoot,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
enum RestoreControls {
    Restore,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum VectorSource {
    Constructed,
    Recorded,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawnControlsStep {
    id: Option<String>,
    entries: Option<Vec<String>>,
    source: Option<VectorSource>,
    before: Option<PhysicalButtons>,
    draw: DrawVisit,
    held: Vec<ControllerButton>,
    fresh: Vec<ControllerButton>,
    after: PhysicalButtons,
    shoot: Option<ControllerButton>,
    previous_binding: Option<ControllerButton>,
    reader: Option<ShootRead>,
    restore: Option<RestoreControls>,
    checkpoint: Option<PhysicalButtons>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawnControlsSequence {
    id: String,
    entries: Vec<String>,
    source: VectorSource,
    initial: PhysicalButtons,
    steps: Vec<DrawnControlsStep>,
}

fn shoot_read(
    state: &player::State,
    current: &ControllerSample,
    bindings: &ControlBindings,
) -> ShootRead {
    let actions = state
        .drawn_controls
        .shoot_actions(current, bindings)
        .unwrap();
    let fresh = |buttons: types::Buttons| {
        if buttons.has_any(button::SHOOT) {
            FreshShoot::New
        } else {
            FreshShoot::None
        }
    };
    ShootRead {
        held: if actions.current.held.has_any(button::SHOOT) {
            HeldShoot::Held
        } else {
            HeldShoot::Up
        },
        fresh: fresh(actions.current.pressed),
        prior_fresh: fresh(actions.previous_pressed),
    }
}

struct ControlsFixture {
    state: player::State,
    bindings: ControlBindings,
}

impl ControlsFixture {
    fn new(initial: &PhysicalButtons) -> Self {
        Self::with_sample(initial.sample())
    }

    fn with_sample(sample: ControllerSample) -> Self {
        let mut state = player::State::appears(
            Pair { x: ZERO, y: ZERO },
            Facing::Right,
            types::WholeEnergy::new(99).unwrap(),
        );
        state.drawn_controls.draw(sample);
        Self {
            state,
            bindings: default_controls(),
        }
    }

    fn bind_shoot(&mut self, shoot: ControllerButton) {
        self.bindings[Control::Shoot] = Binding::Button(shoot);
    }

    fn restore(&mut self, checkpoint: &PhysicalButtons, id: &str) {
        let saved = toml::to_string(&self.state).unwrap();
        self.state = toml::from_str(&saved).unwrap();
        let expected = checkpoint.sample();
        assert_eq!(self.state.drawn_controls.sample.held, expected.held, "{id}");
        assert_eq!(
            self.state.drawn_controls.sample.pressed, expected.pressed,
            "{id}"
        );
    }

    fn check(&mut self, step: DrawnControlsStep, id: &str) {
        if let Some(before) = step.before {
            assert_eq!(self.state.drawn_controls.sample, before.sample(), "{id}");
        }
        let current = PhysicalButtons {
            held: step.held,
            fresh: step.fresh,
        }
        .sample();
        if let Some(previous) = step.previous_binding {
            self.bind_shoot(previous);
            let read = shoot_read(&self.state, &current, &self.bindings);
            assert_eq!(read.prior_fresh, FreshShoot::None, "{id}");
        }
        if let Some(shoot) = step.shoot {
            self.bind_shoot(shoot);
        }
        match step.checkpoint {
            Some(checkpoint) => self.restore(&checkpoint, id),
            None => assert_eq!(step.restore, None, "{id}"),
        }
        if let Some(expected) = step.reader {
            assert_eq!(
                shoot_read(&self.state, &current, &self.bindings),
                expected,
                "{id}"
            );
        }
        if matches!(step.draw, DrawVisit::Drawn) {
            let _jump = self.state.draw_controls(current, &self.bindings).unwrap();
        }
        assert_eq!(
            self.state.drawn_controls.sample,
            step.after.sample(),
            "{id}"
        );
    }
}

#[test]
fn drawn_controls_read_carried_physical_samples_before_the_next_draw() {
    let vectors = file();
    assert_eq!(vectors.drawn_controls.len(), 8);
    assert_eq!(vectors.drawn_controls_sequence.len(), 3);
    for row in vectors.drawn_controls {
        let id = row.id.clone().unwrap();
        assert_eq!(row.entries.as_deref().unwrap(), ["DrawnControls"]);
        assert_ne!(row.source, None, "{id}");
        let mut fixture = ControlsFixture::new(row.before.as_ref().unwrap());
        fixture.check(row, &id);
    }
    for row in vectors.drawn_controls_sequence {
        assert_eq!(row.entries, ["DrawnControls"]);
        assert_eq!(row.source, VectorSource::Constructed);
        let mut fixture = ControlsFixture::new(&row.initial);
        for step in row.steps {
            fixture.check(step, &row.id);
        }
    }
}

#[test]
fn cannon_controls_refuse_the_first_unsupported_movement_binding() {
    let mut bindings = default_controls();
    for control in [Control::AimDown, Control::Shoot, Control::Run] {
        bindings[control] = Binding::Unrecognized(types::save_files::OpaqueValue::Word(0));
    }
    let drawn = player::controls::DrawnControls::default();
    assert_eq!(
        drawn.shoot_actions(&ControllerSample::default(), &bindings),
        Err(Control::Run)
    );
}

fn selected_control_fixture() -> ControlsFixture {
    let initial = ControllerSample {
        held: types::set_of([ControllerButton::Left]),
        pressed: types::set_of([ControllerButton::Right]),
    };
    let mut fixture = ControlsFixture::with_sample(initial);
    fixture.bind(Control::Jump, Binding::Button(ControllerButton::A));
    fixture
}

fn elevator_control_report(state: &player::State) -> player::PlayerReport {
    let elevator = file()
        .vector
        .into_iter()
        .find(|vector| vector.id == "C-elevator")
        .unwrap();
    let moved = receipt(&elevator);
    player::PlayerReport {
        samus: moved.state,
        outcome: Some(moved.outcome),
        ..state.held()
    }
}

impl ControlsFixture {
    fn bind(&mut self, control: Control, binding: Binding) {
        self.bindings[control] = binding;
    }

    fn check_control_draw(
        &mut self,
        report: &player::PlayerReport,
        sample: ControllerSample,
        invalid: &ControlBindings,
    ) {
        let before = self.state;
        let selected = before.movement;
        assert_ne!(selected, report.samus);
        assert_eq!(
            self.state.played_controls(
                selected,
                report,
                player::ControlDraw {
                    sample,
                    bindings: invalid
                },
            ),
            Err(Control::Run)
        );
        assert_eq!(self.state, before);

        self.state
            .played_controls(
                selected,
                report,
                player::ControlDraw {
                    sample,
                    bindings: &self.bindings,
                },
            )
            .unwrap();
        assert_eq!(self.state.movement, selected);
        assert_eq!(self.state.drawn_controls.sample, sample);
        assert_eq!(self.state.last_draw_jump, JumpButton::Held);
        let travelled = TravelledDistances {
            travels: report.outcome.as_ref().unwrap().travelled,
        };
        assert_eq!(self.state.travelled, travelled);
    }

    fn check_held_controls(&mut self, selected: Samus, invalid: &ControlBindings) {
        let after_draw = self.state;
        let held = after_draw.held();
        self.state
            .played_controls(
                selected,
                &held,
                player::ControlDraw {
                    sample: ControllerSample::default(),
                    bindings: invalid,
                },
            )
            .unwrap();
        assert_eq!(
            self.state,
            player::State {
                movement: selected,
                ..after_draw
            }
        );
    }
}

#[test]
fn played_control_selection() {
    let mut fixture = selected_control_fixture();
    let report = elevator_control_report(&fixture.state);
    let sample = ControllerSample {
        held: types::set_of([ControllerButton::A]),
        pressed: types::set_of([ControllerButton::B]),
    };
    let invalid = ControlBindings::from_fn(|control| {
        if control == Control::Run {
            Binding::Unrecognized(types::save_files::OpaqueValue::Word(0))
        } else {
            fixture.bindings[control]
        }
    });
    fixture.check_control_draw(&report, sample, &invalid);
    fixture.check_held_controls(report.samus, &invalid);
}
