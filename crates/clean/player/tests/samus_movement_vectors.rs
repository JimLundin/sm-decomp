#![cfg(test)]

use core::num::Wrapping;
use player::appearance::TouchdownGraphics;
use player::controls::{ControllerSample, MovementActions};
use player::movement::{
    AimStep, AnimationHandover, Bounces, Carry, Choices, Dashing, Direction, DirectionalTravels,
    DrawnJumpHistory, Effect, FrameBefore, Getaway, Hit, JumpButton, JumpHeld, Knockback, Met,
    Moment, MovementFrame, MovementRules, Outcome, Phase, PoseSupport, Push, PushFrames, PushStart,
    Question, Refused, Run, Samus, Seat, SpeedCap, TravelDistance, TravelKind, TravelledDistances,
    Unmoved, Vertical, WallTest,
};
use player::pose::{Action, Aim, Body, ClipEnd, Gun, LandedFrom, Legs, Pose, Sprite, Turn};
use serde::Deserialize;
use sound::{CueId, EffectOccasion, EffectOffer};
use types::save_files::{Binding, Control, default_controls};
use types::{
    Block, Buttons, Cell, ControllerButton, Facing, Fixed, GridCell, Heading, Hitbox, InsidePoint,
    Item, Pair, Parity, Parts, Position, Px, Radius, Set, Side, Slope, SlopeFaces, Span, SpanCell,
    SpanWay, Touch, Way, World, ZERO, button, fixed,
};

fn receipt(vector: &Vector) -> (Samus, Outcome) {
    assert!(vector.lead_in.is_empty());
    let step = step_of(&vector.checked());
    let end = vector.next_pose.as_ref().map(PoseTable::sized);
    let mut known = Vec::from([vector.pose.sized()]);
    known.extend(end);
    known.extend(ending(vector));
    let mut body = |pose| body_size(pose, step, end, &known).unwrap();
    let world = room(&vector.world);
    let frame = vector.movement_frame(step);
    let mut samus = start(&vector.before, step.pose);
    let rules = applied_rules(vector);
    let moves = samus
        .moves(player::movement::MovementTurn::new(
            &frame, &mut body, &world, &rules,
        ))
        .unwrap();
    let outcome = samus.react(moves, step.hit).unwrap();
    (samus, outcome)
}

#[test]
fn equipped_suits_choose_the_front_facing_figure() {
    let mut elevator = file()
        .vector
        .into_iter()
        .find(|vector| vector.id == "C-elevator")
        .unwrap();
    let (baseline, plain) = receipt(&elevator);
    assert_eq!(baseline.pose.facing, Facing::Screen);
    assert_eq!(plain.sprite, Sprite::Plain);

    for (items, sprite) in [
        (vec![ItemName::SpaceJump], Sprite::Plain),
        (
            vec![ItemName::VariaSuit, ItemName::ScrewAttack],
            Sprite::OtherSuit,
        ),
        (
            vec![ItemName::GravitySuit, ItemName::SpaceJump],
            Sprite::OtherSuit,
        ),
    ] {
        elevator.items = items;
        let (samus, outcome) = receipt(&elevator);
        assert_eq!(samus, baseline);
        assert_eq!(
            outcome,
            Outcome {
                sprite,
                ..plain.clone()
            }
        );
    }
}

#[test]
fn animation_handover_bypasses_fit_at_every_supplied_target_height() {
    let mut vectors = file().vector;
    let vector = vectors
        .iter_mut()
        .find(|v| v.id == "C-attempt-taller-animation-handover")
        .unwrap();
    assert_eq!(run(vector), Vec::<String>::new());
    let (expected_state, expected_outcome) = receipt(vector);
    assert_eq!(expected_outcome.handed_over, AnimationHandover::HandedOver);
    assert_eq!(expected_outcome.placed, None);
    for radius in [[0, 0], [5, 19], [5, 21], [u16::MAX, u16::MAX]] {
        vector.next_pose.as_mut().unwrap().radius = Some(radius);
        let (state, outcome) = receipt(vector);
        assert_eq!(state, expected_state);
        assert_eq!(outcome, expected_outcome);
    }
}

#[test]
fn position_after_moves_is_compared_apart_from_the_step() {
    let mut vectors = file().vector;
    let given = vectors
        .iter()
        .filter(|v| v.after.position_after_moves.is_some())
        .count();
    assert!(given > 0, "no vector gives position_after_moves");
    let vector = vectors
        .iter_mut()
        .find(|v| v.id == "C-after-moves-screen-edge")
        .unwrap();
    assert_eq!(run(vector), Vec::<String>::new());
    let (samus, outcome) = receipt(vector);
    assert_ne!(outcome.position_after_moves, samus.position);
    vector.after.position_after_moves = vector.after.position;
    assert!(
        run(vector)
            .iter()
            .any(|m| m.contains("position_after_moves")),
        "her final position passed as her position after her moves"
    );
}

#[test]
fn the_first_enemy_in_order_decides() {
    let vectors = file().vector;
    let find = |id: &str| vectors.iter().find(|v| v.id == id).unwrap();
    let (gap_first, touch_first) = (
        find("C-attempt-running-gap-touch"),
        find("C-attempt-running-touch-gap"),
    );
    for vector in [gap_first, touch_first] {
        assert_eq!(run(vector), Vec::<String>::new());
    }
    let (gap_state, _) = receipt(gap_first);
    let (touch_state, _) = receipt(touch_first);
    assert_ne!(gap_state.position, touch_state.position);
}

#[test]
fn push_started_is_reported_where_a_push_starts() {
    let vectors = file().vector;
    let mut started = 0_usize;
    for vector in vectors
        .iter()
        .filter(|v| v.lead_in.is_empty() && v.after.refused.is_none())
    {
        let before = start(&vector.before, vector.pose.pose()).knockback.push;
        let (samus, outcome) = receipt(vector);
        let expected = if before.is_none() && samus.knockback.push.is_some() {
            started += 1;
            PushStart::Started
        } else {
            PushStart::NoPush
        };
        assert_eq!(outcome.push_started, expected, "{}", vector.id);
    }
    assert!(started > 0, "no vector starts a push");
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
enum VerticalFall {
    #[default]
    Steady,
    Falling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
enum VerticalPermission {
    #[default]
    MayMove,
    NoMotion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum TravelRefresh {
    Kept,
    Refreshed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
enum GetawayRequest {
    #[default]
    Idle,
    Requested,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
enum GetawayPose {
    #[default]
    Ordinary,
    Recoil,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
    distance_history: Vec<DistanceHistory>,
    jump_history: Vec<JumpHistory>,
    pose_step: Vec<PoseStep>,
    getaway: Vec<GetawayVector>,
    getaway_history: Vec<GetawayHistory>,
    created: Vec<CreatedVector>,
    stood: Vec<StoodVector>,
    #[serde(default)]
    ring_push: Vec<RingPushVector>,
    bound_actions: Vec<BoundActionsVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoundActionsVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(default)]
    bindings: Vec<(Control, Binding)>,
    held: Vec<ControllerButton>,
    pressed: Vec<ControllerButton>,
    movement: Option<Vec<ButtonName>>,
    starts: Option<Vec<ButtonName>>,
    refused: Option<Control>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RingPushVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: Before,
    pose: PoseTable,
    grant: RingGrant,
    after: KnockbackTable,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RingGrant {
    Offered(HitTable),
    Absent(EmptyGrant),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmptyGrant {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JumpHistory {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: HistoryTable,
    input: DrawInput,
    after: HistoryTable,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryTable {
    frames: u16,
    last_draw_held: JumpButton,
    landed_or_ended: FrameBefore,
}

impl HistoryTable {
    const fn model(&self) -> DrawnJumpHistory {
        DrawnJumpHistory {
            jump_held: JumpHeld {
                frames: Wrapping(self.frames),
                before: self.landed_or_ended,
            },
            last_draw: self.last_draw_held,
        }
    }
}

const fn no_handover() -> FrameBefore {
    FrameBefore::Other
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawInput {
    drawn: DrawFrame,
    held: JumpButton,
    pressed: Option<JumpPress>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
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
    #[serde(default)]
    cinematic_active: player::movement::MovementCinematic,
    #[serde(default)]
    frame: ParityName,
    pad: Vec<ButtonName>,
    jump_pressed: JumpPress,
    #[serde(default)]
    pressed: Vec<ButtonName>,
    animation_ends: Option<EndName>,
    #[serde(default)]
    spin_turned_far: player::appearance::SpinTurn,
    cannon_heading: Option<types::weapons::FiringDirection>,
    previous_cannon_heading: Option<types::weapons::FiringDirection>,
    hit: Option<HitTable>,
    after: After,
}

impl Vector {
    fn movement_frame(&self, step: Step) -> MovementFrame<'_> {
        let items: Set<Item> = self.items.iter().map(|item| item.model()).collect();
        MovementFrame {
            view_left: Wrapping(0),
            getaway_slowdown: player::movement::GetawaySlowdown::NONE,
            getaway_carry: ZERO,
            sprite_before_movement: self.sprite_before_movement.unwrap_or(Sprite::Plain),
            cinematic: self.cinematic_active,
            pad: step.pad,
            pressed: step.pressed,
            items: items.into(),
            spin_turn: step.spin_turned_far,
            elevator: self.world.elevator_moving,
            parity: self.frame.model(),
            animation_ends: step.animation_ends,
            cannon_heading: &|_| None,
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
    side: SideName,
    time: PushTime,
}

impl HitTable {
    const fn model(self) -> Hit {
        Hit {
            side: self.side.model(),
            push: self.time.0,
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(try_from = "u8")]
struct PushTime(PushFrames);

impl TryFrom<u8> for PushTime {
    type Error = String;

    fn try_from(frames: u8) -> Result<Self, String> {
        PushFrames::new(frames)
            .map(Self)
            .ok_or_else(|| format!("a push time of {frames} frames, past 45"))
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct KnockbackTable {
    time: PushTime,
    side: SideName,
    push: PushName,
}

impl KnockbackTable {
    fn model(self) -> Knockback {
        Knockback {
            time_left: self.time.0,
            side: self.side.model(),
            push: self.push.model(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AfterKnockback {
    time: Option<PushTime>,
    side: Option<SideName>,
    push: Option<PushName>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameTable {
    pose: PoseTable,
    pad: Vec<ButtonName>,
    jump_pressed: JumpPress,
    #[serde(default)]
    pressed: Vec<ButtonName>,
    animation_ends: Option<EndName>,
    #[serde(default)]
    spin_turned_far: player::appearance::SpinTurn,
    cannon_heading: Option<types::weapons::FiringDirection>,
    previous_cannon_heading: Option<types::weapons::FiringDirection>,
    hit: Option<HitTable>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PoseStep {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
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

impl OrdinaryTable {
    fn expected(&self) -> Option<(Pose, Vec<Effect>, AimStep)> {
        let pose = self.pose.as_ref()?.pose();
        let effects = self.effects.clone().expect("a proposal lists its effects");
        let aim_step = self.aim_step.expect("a proposal gives its aim step");
        Some((pose, effects, aim_step))
    }
}

impl PoseStep {
    fn support(&self, met: Option<Met>) -> PoseSupport {
        if let Some(support) = self.support {
            return support;
        }
        let in_air_pose = matches!(
            self.pose.action,
            ActionName::Jumping
                | ActionName::Spinning
                | ActionName::Falling
                | ActionName::WallJumping
        );
        if met == Some(Met::NoFloor) || met != Some(Met::Floor) && in_air_pose {
            PoseSupport::Airborne
        } else {
            PoseSupport::Grounded
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StepAfter {
    pose: PoseTable,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesTable {
    speed_cap: Option<SpeedCapName>,
    dash_gain: Option<Quantity>,
    aim_step: Option<Quantity>,
    elevator_descent: Option<Quantity>,
    jump_speed: Option<Quantity>,
    ground_pull: Option<Quantity>,
    crouch_lowers: Option<Quantity>,
    gravity: Option<GravityQuantity>,
    wall_reach: Option<Quantity>,
    small_body: Option<u16>,
    bounce_threshold: Option<u16>,
    move_limit: Option<u16>,
    push_rise: Option<Quantity>,
    push_gain: Option<Quantity>,
    push_brake: Option<Quantity>,
    push_top: Option<Quantity>,
    leap_gain: Option<Quantity>,
    leap_top: Option<Quantity>,
}

impl RulesTable {
    fn applied(&self, mut rules: MovementRules) -> MovementRules {
        set(&mut rules.dash_gain, self.dash_gain);
        set(&mut rules.aim_step, self.aim_step);
        set(&mut rules.elevator_descent, self.elevator_descent);
        set(&mut rules.jump.without, self.jump_speed);
        set(&mut rules.ground_pull, self.ground_pull);
        set(&mut rules.crouch_lowers, self.crouch_lowers);
        set(&mut rules.gravity, self.gravity.map(|g| Quantity(g.0)));
        set(&mut rules.wall_reach, self.wall_reach);
        set(&mut rules.push_rise, self.push_rise);
        set(&mut rules.push.step, self.push_gain);
        set(&mut rules.push_brake, self.push_brake);
        set(&mut rules.push.top, self.push_top);
        set(&mut rules.leap.step, self.leap_gain);
        set(&mut rules.leap.top, self.leap_top);
        set_px(&mut rules.small_body, self.small_body);
        set_px(&mut rules.bounce_threshold, self.bounce_threshold);
        set_px(&mut rules.move_limit, self.move_limit);
        if let Some(cap) = self.speed_cap {
            rules.speed_cap = cap.model();
        }
        rules
    }
}

const fn set(value: &mut Fixed, q: Option<Quantity>) {
    if let Some(q) = q {
        *value = q.0;
    }
}

const fn set_px(value: &mut Px, n: Option<u16>) {
    if let Some(n) = n {
        *value = Wrapping(n);
    }
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct PoseTable {
    body: BodyName,
    action: ActionName,
    facing: FacingName,
    radius: Option<[u16; 2]>,
    #[serde(default)]
    aim: AimName,
    #[serde(default)]
    gun: GunName,
    #[serde(default)]
    turn: TurnName,
    landed_from: Option<LandedFromName>,
    #[serde(default)]
    legs: LegsName,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorldTable {
    floor_top: Option<u32>,
    wall_right: Option<u32>,
    ceiling_bottom: Option<u32>,
    slope_floor: Option<OneOrMore<SlopeTable>>,
    slope_ceiling: Option<SlopeTable>,
    solid_block: Option<[u16; 2]>,
    stepped: Option<SteppedTable>,
    enemy: Option<EnemyTable>,
    #[serde(default)]
    enemies: Vec<EnemyTable>,
    #[serde(default)]
    elevator_moving: player::movement::ElevatorMotion,
    #[serde(default)]
    cells: Vec<CellTable>,
    #[serde(default)]
    refused: Vec<[u16; 2]>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMore<T> {
    One(T),
    More(Vec<T>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SlopeTable {
    block: [u16; 2],
    surface: [u16; 16],
    factor: Option<Factor>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SteppedTable {
    block: [u16; 2],
    quarters: [QuarterRow; 2],
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(try_from = "String")]
struct QuarterRow([types::Quarter; 2]);

impl TryFrom<String> for QuarterRow {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let quarter = |c: char| match c {
            '#' => Ok(types::Quarter::Solid),
            '.' => Ok(types::Quarter::Open),
            other => Err(format!("{text:?}: {other:?} is neither \"#\" nor \".\"")),
        };
        let solid = text.chars().map(quarter).collect::<Result<Vec<_>, _>>()?;
        match solid[..] {
            [left, right] => Ok(Self([left, right])),
            _ => Err(format!("{text:?} is no row of two quarters")),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EnemyTable {
    centre: [u16; 2],
    radius: [u16; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CellTable {
    block: [u16; 2],
    kind: CellKind,
    #[serde(default)]
    answer: AnswerName,
    names: Option<[u16; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    position: [Quantity; 2],
    speed_x: Option<Signed>,
    dash: Option<Quantity>,
    speed_y: Option<Signed>,
    #[serde(default)]
    bounces: u8,
    #[serde(default)]
    falling: VerticalFall,
    #[serde(default)]
    jump_held: u16,
    #[serde(default = "no_handover")]
    landed_or_ended: FrameBefore,
    #[serde(default = "dash_off")]
    dashing: Dashing,
    knockback: Option<KnockbackTable>,
    motion: Option<MotionName>,
    #[serde(default)]
    vertical_motion: VerticalPermission,
}

const fn dash_off() -> Dashing {
    Dashing::Off
}

impl Before {
    fn knockback(&self) -> Knockback {
        let Some(table) = self.knockback else {
            return Knockback::spent(Side::Right);
        };
        table.model()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    seated: Option<Seat>,
    floor_response: Option<ExpectedFloor>,
    touchdown_requests: Option<Vec<TouchdownCueName>>,
    touchdown_graphics: Option<TouchdownGraphics>,
    pending_aim: Option<PendingAim>,
    position: Option<[Quantity; 2]>,
    position_after_moves: Option<[Quantity; 2]>,
    travelled: Option<DistanceMap>,
    position_x: Option<Quantity>,
    speed_x: Option<Signed>,
    speed_y: Option<Signed>,
    dash: Option<Quantity>,
    bounces: Option<u8>,
    pose: Option<PoseTable>,
    jump_held: Option<u16>,
    landed_or_ended: Option<FrameBefore>,
    placed: Option<Placed>,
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
    speed_y_after_moves: Option<Signed>,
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
            landed_or_ended: self.landed_or_ended,
            knockback_time: k.and_then(|k| k.time),
            knockback_side: k.and_then(|k| k.side),
            knockback_push: k.and_then(|k| k.push),
            ..ExpectedState::default()
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RefusedTable {
    Span(RefusedSpan),
    Touch(RefusedTouch),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RefusedSpan {
    span: SpanTable,
    cell: [u16; 2],
    reason: Refusal,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpanTable {
    first: [u16; 2],
    way: SpanWayName,
    length: u16,
}

#[derive(Deserialize)]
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

#[derive(Deserialize)]
#[serde(untagged)]
enum ExpectedFloor {
    None(NoFloorResponse),
    Response(FloorTable),
}

#[derive(Deserialize)]
enum NoFloorResponse {
    None,
}

#[derive(Deserialize, Debug)]
enum FloorKindName {
    UprightTouchdown,
    BallSettles,
    SpringHop,
    Rebound,
    ChangingBodyStops,
    TurningStops,
    GroundedBallStops,
}

#[derive(Deserialize)]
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
    let Some(r) = response else {
        return "None".to_owned();
    };
    let (kind, count) = match r.kind {
        player::movement::FloorResponseKind::UprightTouchdown => {
            (FloorKindName::UprightTouchdown, None)
        }
        player::movement::FloorResponseKind::BallSettles => (FloorKindName::BallSettles, None),
        player::movement::FloorResponseKind::SpringHop => (FloorKindName::SpringHop, None),
        player::movement::FloorResponseKind::Rebound(b) => {
            (FloorKindName::Rebound, Some(bounces(b)))
        }
        player::movement::FloorResponseKind::ChangingBodyStops => {
            (FloorKindName::ChangingBodyStops, None)
        }
        player::movement::FloorResponseKind::TurningStops => (FloorKindName::TurningStops, None),
        player::movement::FloorResponseKind::GroundedBallStops => {
            (FloorKindName::GroundedBallStops, None)
        }
    };
    format!("{kind:?} {count:?} {}", speed_y(r.speed.0).show())
}

#[derive(Clone, Copy, Deserialize)]
enum TouchdownCueName {
    SpinEnded,
    ScrewAttackEnded,
    SamusLandedOrWallJumped,
    SamusLandedHard,
}

fn expected_sound(identity: TouchdownCueName) -> EffectOffer {
    match identity {
        TouchdownCueName::SpinEnded => {
            EffectOffer::new(CueId::SpinEnded, EffectOccasion::Touchdown)
        }
        TouchdownCueName::ScrewAttackEnded => EffectOffer::usual(CueId::ScrewAttackEnded),
        TouchdownCueName::SamusLandedOrWallJumped => EffectOffer::usual(CueId::Land),
        TouchdownCueName::SamusLandedHard => EffectOffer::usual(CueId::HardLand),
    }
}

fn compared_new_outputs(after: &After, outcome: &Outcome) -> Vec<Compared> {
    Vec::from([
        (
            "floor_response",
            after.floor_response.as_ref().map(ExpectedFloor::show),
            show_floor(outcome.floor_response),
        ),
        (
            "touchdown_requests",
            after.touchdown_requests.as_ref().map(|list| {
                format!(
                    "{:?}",
                    list.iter().copied().map(expected_sound).collect::<Vec<_>>()
                )
            }),
            format!("{:?}", outcome.touchdown_requests),
        ),
        (
            "touchdown_graphics",
            after.touchdown_graphics.map(|choice| format!("{choice:?}")),
            format!("{:?}", outcome.touchdown_graphics),
        ),
    ])
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TouchTable {
    cell: [u16; 2],
    way: WayName,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InsideTable {
    cell: [u16; 2],
    point: InsidePoint,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DistanceMap {
    left: Signed,
    right: Signed,
    up: Signed,
    down: Signed,
}

impl DistanceMap {
    fn model(&self) -> DirectionalTravels {
        [
            (Direction::Left, self.left),
            (Direction::Right, self.right),
            (Direction::Up, self.up),
            (Direction::Down, self.down),
        ]
        .into_iter()
        .map(|(d, s)| (d, TravelDistance(s.value())))
        .collect()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DistanceHistory {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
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
    fn model(&self) -> Direction {
        match self {
            Self::Down => Direction::Down,
            Self::Left => Direction::Left,
            Self::Right => Direction::Right,
            Self::Up => Direction::Up,
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(try_from = "String")]
struct Quantity(Fixed);

impl TryFrom<String> for Quantity {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let (pixel, sub) = text
            .split_once('.')
            .ok_or_else(|| format!("{text:?} is no P.S quantity"))?;
        let part = |p: &str| u16::from_str_radix(p, 16).map_err(|e| format!("{text:?}: {e}"));
        Ok(Self(fixed(Wrapping(part(pixel)?), part(sub)?)))
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(try_from = "String")]
struct GravityQuantity(Fixed);

impl TryFrom<String> for GravityQuantity {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        if text.starts_with(['+', '-']) {
            Signed::try_from(text).map(|s| Self(s.value()))
        } else {
            Quantity::try_from(text).map(|q| Self(q.0))
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sign {
    Positive,
    Negative,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(try_from = "String")]
struct Signed {
    sign: Sign,
    size: Fixed,
}

const STILL: Signed = Signed {
    sign: Sign::Positive,
    size: ZERO,
};

impl TryFrom<String> for Signed {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let (sign, size) = match text.split_at_checked(1) {
            Some(("+", size)) => (Sign::Positive, size),
            Some(("-", size)) => (Sign::Negative, size),
            _ => return Err(format!("{text:?} has no sign")),
        };
        let size = Quantity::try_from(size.to_owned())?.0;
        Ok(Self { sign, size })
    }
}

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

#[derive(Deserialize)]
#[serde(try_from = "String")]
struct PendingAim(Option<types::weapons::FiringDirection>);

impl TryFrom<String> for PendingAim {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        if text == "None" {
            return Ok(Self(None));
        }
        toml::from_str::<AimCheckpoint>(&format!("aim = {text:?}"))
            .map(|value| Self(value.aim))
            .map_err(|error| error.to_string())
    }
}

#[derive(serde::Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct AimCheckpoint {
    aim: Option<types::weapons::FiringDirection>,
}

fn show_aim(aim: Option<types::weapons::FiringDirection>) -> String {
    let Some(aim) = aim else {
        return "None".to_owned();
    };
    format!("{aim:?}")
}

#[derive(Deserialize, Clone, Copy)]
#[serde(try_from = "String")]
struct Placed(Option<Fixed>);

impl TryFrom<String> for Placed {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        if text == "none" {
            Ok(Self(None))
        } else {
            Quantity::try_from(text).map(|y| Self(Some(y.0)))
        }
    }
}

#[derive(Deserialize)]
#[serde(try_from = "String")]
struct Factor(Fixed);

impl TryFrom<String> for Factor {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        match text.split_once('.') {
            Some((pixel, sub)) if sub.len() == 2 => {
                u32::from_str_radix(&format!("{pixel}{sub}"), 16)
                    .map(|f| Self(Wrapping(f)))
                    .map_err(|e| format!("{text:?}: {e}"))
            }
            _ => Err(format!("{text:?} is no P.SS factor")),
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
enum BodyName {
    Upright,
    Crouched,
    Ball,
    SpringBall,
}

impl BodyName {
    const fn model(self) -> Body {
        match self {
            Self::Upright => Body::Upright,
            Self::Crouched => Body::Crouched,
            Self::Ball => Body::Ball,
            Self::SpringBall => Body::SpringBall,
        }
    }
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

#[derive(Deserialize, Clone, Copy)]
enum FacingName {
    Left,
    Right,
    Screen,
}

impl FacingName {
    const fn model(self) -> Facing {
        match self {
            Self::Left => Facing::Left,
            Self::Right => Facing::Right,
            Self::Screen => Facing::Screen,
        }
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum SideName {
    Left,
    Right,
}

impl SideName {
    const fn model(self) -> Side {
        match self {
            Self::Left => Side::Left,
            Self::Right => Side::Right,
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

impl MotionName {
    fn model(self, ahead: Side) -> (Side, Carry) {
        let behind = match ahead {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        };
        match self {
            Self::Follows => (ahead, Carry::FollowsPad),
            Self::CarriesOn => (ahead, Carry::CarriesOn),
            Self::Skids => (behind, Carry::CarriesOn),
        }
    }

    fn of(run: &Run, ahead: Side) -> Self {
        match (run.carry, run.way == ahead) {
            (Carry::FollowsPad, _) => Self::Follows,
            (Carry::CarriesOn, true) => Self::CarriesOn,
            (Carry::CarriesOn, false) => Self::Skids,
        }
    }
}

#[derive(Deserialize, Clone, Copy, Default)]
enum AimName {
    #[default]
    Forward,
    Up,
    UpForward,
    DownForward,
    Down,
}

impl AimName {
    const fn model(self) -> Aim {
        match self {
            Self::Forward => Aim::Forward,
            Self::Up => Aim::Up,
            Self::UpForward => Aim::UpForward,
            Self::DownForward => Aim::DownForward,
            Self::Down => Aim::Down,
        }
    }
}

#[derive(Deserialize, Clone, Copy, Default)]
enum GunName {
    Drawn,
    #[default]
    Stowed,
}

impl GunName {
    const fn model(self) -> Gun {
        match self {
            Self::Drawn => Gun::Drawn,
            Self::Stowed => Gun::Stowed,
        }
    }
}

#[derive(Deserialize, Clone, Copy, Default)]
enum TurnName {
    Fall,
    #[default]
    Ground,
    Jump,
    MoonwalkJump,
}

impl TurnName {
    const fn model(self) -> Turn {
        match self {
            Self::Fall => Turn::Fall,
            Self::Ground => Turn::Ground,
            Self::Jump => Turn::Jump,
            Self::MoonwalkJump => Turn::MoonwalkJump,
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
enum LandedFromName {
    Jump,
    Spin,
}

impl LandedFromName {
    const fn model(self) -> LandedFrom {
        match self {
            Self::Jump => LandedFrom::Jump,
            Self::Spin => LandedFrom::Spin,
        }
    }
}

#[derive(Deserialize, Clone, Copy, Default)]
enum LegsName {
    Striding,
    #[default]
    Together,
}

impl LegsName {
    const fn model(self) -> Legs {
        match self {
            Self::Striding => Legs::Striding,
            Self::Together => Legs::Together,
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum ButtonName {
    #[serde(alias = "AimDown")]
    AimDown,
    #[serde(alias = "AimUp")]
    AimUp,
    #[serde(alias = "Down")]
    Down,
    #[serde(alias = "Jump")]
    Jump,
    #[serde(alias = "Left")]
    Left,
    #[serde(alias = "Right")]
    Right,
    #[serde(alias = "Run")]
    Run,
    #[serde(alias = "Shoot")]
    Shoot,
    #[serde(alias = "Up")]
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

#[derive(Deserialize, Clone, Copy, Default)]
enum ParityName {
    #[default]
    Even,
    Odd,
}

impl ParityName {
    const fn model(self) -> Parity {
        match self {
            Self::Even => Parity::Even,
            Self::Odd => Parity::Odd,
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
    AirShotsActOn,
    BreaksToBombs,
    AirBombsActOn,
    ReactingBlock,
    ReactingAir,
    StandIn,
}

impl CellKind {
    const fn model(self, names: Option<GridCell>) -> Block {
        match self {
            Self::DoorToRoom
            | Self::AirWithSpikes
            | Self::AirShotsActOn
            | Self::AirBombsActOn
            | Self::ReactingAir => Block::Air,
            Self::DoorToNowhere | Self::Spikes | Self::BreaksToShots | Self::HoldsGrapple => {
                Block::Solid
            }
            Self::BreaksToBombs | Self::ReactingBlock => Block::Answered,
            Self::StandIn => Block::StandsFor(names),
        }
    }
}

#[derive(Deserialize, Clone, Copy, Default, PartialEq, Eq)]
enum AnswerName {
    #[default]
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
    AnimationEndUnlessJump,
    Floor,
    NoFloor,
    Nothing,
    Wall,
    WallKick,
}

impl MetName {
    const fn model(self) -> (Option<Met>, Option<ClipEnd>) {
        match self {
            Self::AnimationEnd => (None, Some(ClipEnd::End)),
            Self::AnimationEndUnlessJump => (None, Some(ClipEnd::EndUnlessJump)),
            Self::Floor => (Some(Met::Floor), None),
            Self::NoFloor => (Some(Met::NoFloor), None),
            Self::Nothing => (None, None),
            Self::Wall => (Some(Met::Wall), None),
            Self::WallKick => (Some(Met::WallKick), None),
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
        .fold(Buttons::default(), |pad, b| Buttons(pad.0 | b.model().0))
}

const fn px_pair([x, y]: [u16; 2]) -> Pair<Px> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

type SizedPose = (Pose, Radius);

impl PoseTable {
    fn pose(&self) -> Pose {
        let landed_from = self.landed_from.map(LandedFromName::model);
        Pose {
            body: self.body.model(),
            action: self.action.model(self.turn.model(), landed_from),
            facing: self.facing.model(),
            aim: self.aim.model(),
            gun: self.gun.model(),
            legs: self.legs.model(),
        }
    }

    fn sized(&self) -> SizedPose {
        let radius = self.radius.expect("a vector's pose gives its radius");
        (self.pose(), px_pair(radius))
    }
}

struct Room {
    floor_top: Option<u32>,
    wall_right: Option<u32>,
    ceiling_bottom: Option<u32>,
    blocks: Vec<((u16, u16), Block)>,
    through: Vec<(u16, u16)>,
    refused: Vec<(u16, u16)>,
    unanswered: Vec<(u16, u16)>,
    enemies: Vec<Hitbox>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum Refusal {
    Outside,
    Unanswered,
}

impl Room {
    fn answer(&self, cell: GridCell) -> Result<Block, Refusal> {
        let (column, row) = (cell.x(), cell.y());
        if self.refused.contains(&(column, row)) {
            return Err(Refusal::Outside);
        }
        if let Some(&(_, block)) = self.blocks.iter().find(|(at, _)| *at == (column, row)) {
            return Ok(block);
        }
        let from = |cell: u16, face: Option<u32>| matches!(face, Some(face) if u32::from(cell).wrapping_mul(16) >= face);
        let above = |cell: u16, face: Option<u32>| matches!(face, Some(face) if u32::from(cell).wrapping_add(1).wrapping_mul(16) <= face);
        Ok(
            if from(row, self.floor_top)
                || from(column, self.wall_right)
                || above(row, self.ceiling_bottom)
            {
                Block::Solid
            } else {
                Block::Air
            },
        )
    }
}

impl World for Room {
    type Reason = Refusal;

    fn span(&self, span: Span) -> impl FnMut() -> Result<SpanCell, Refusal> {
        let mut cells = span.geometric_cells();
        move || {
            let cell = cells.next().unwrap();
            self.answer(cell).map(|block| SpanCell {
                cell: cell.into(),
                block,
            })
        }
    }
    fn lets_through(&self, cell: Cell, _: Way) -> Result<types::TouchPassage, Refusal> {
        if self.unanswered.contains(&(cell.x, cell.y)) {
            return Err(Refusal::Unanswered);
        }
        Ok(if self.through.contains(&(cell.x, cell.y)) {
            types::TouchPassage::Open
        } else {
            types::TouchPassage::Blocked
        })
    }
    fn solid_enemies(&self) -> &[Hitbox] {
        &self.enemies
    }
}

const fn corner([x, y]: [u16; 2]) -> (u16, u16) {
    (x / 16, y / 16)
}

fn slope(table: &SlopeTable, faces: SlopeFaces) -> ((u16, u16), Block) {
    let depth = table.surface.map(|n| {
        assert!(n <= 17, "surface row {n}");
        Wrapping(if faces == SlopeFaces::Ceiling && n <= 15 {
            15_u16.saturating_sub(n)
        } else {
            n
        })
    });
    let factor = slope_factor(table.factor.as_ref());
    (
        corner(table.block),
        Block::Slope(Slope {
            faces,
            depth,
            factor,
        }),
    )
}

fn slope_factor(factor: Option<&Factor>) -> types::SlopeFactor {
    let Some(f) = factor else {
        return types::SlopeFactor(0x100);
    };
    types::SlopeFactor(u16::try_from(f.0.0).expect("dimensionless factor"))
}

fn stepped(table: &SteppedTable) -> ((u16, u16), Block) {
    (
        corner(table.block),
        Block::Stepped(table.quarters.map(|row| row.0)),
    )
}

fn room(world: &WorldTable) -> Room {
    let cells = world.cells.iter().map(|c| {
        let names = c.names.map(|n| GridCell::holding(px_pair(n)));
        (corner(c.block), c.kind.model(names))
    });
    let floors: Vec<&SlopeTable> = match &world.slope_floor {
        Some(OneOrMore::One(one)) => Vec::from([one]),
        Some(OneOrMore::More(more)) => more.iter().collect(),
        None => Vec::new(),
    };
    let blocks = cells
        .chain(floors.into_iter().map(|s| slope(s, SlopeFaces::Floor)))
        .chain(
            world
                .slope_ceiling
                .iter()
                .map(|s| slope(s, SlopeFaces::Ceiling)),
        )
        .chain(world.solid_block.map(|b| (corner(b), Block::Solid)))
        .chain(world.stepped.iter().map(stepped))
        .collect();
    let answering = |answer: AnswerName| {
        world
            .cells
            .iter()
            .filter(move |c| c.answer == answer)
            .map(|c| corner(c.block))
            .collect()
    };
    let enemies = world
        .enemy
        .iter()
        .chain(&world.enemies)
        .map(|e| Hitbox {
            centre: px_pair(e.centre),
            radius: px_pair(e.radius),
        })
        .collect();
    Room {
        floor_top: world.floor_top,
        wall_right: world.wall_right,
        ceiling_bottom: world.ceiling_bottom,
        blocks,
        through: answering(AnswerName::Air),
        refused: world.refused.iter().map(|&cell| corner(cell)).collect(),
        unanswered: answering(AnswerName::Refused),
        enemies,
    }
}

fn start(before: &Before, pose: Pose) -> Samus {
    let (speed_x, speed_y) = (
        before.speed_x.unwrap_or(STILL),
        before.speed_y.unwrap_or(STILL),
    );
    let dash = before.dash.unwrap_or(Quantity(ZERO)).0;
    let [x, y] = before.position;
    let bounces = model_bounces(before.bounces);
    let facing = Side::of(pose.facing);
    let knockback = before.knockback();
    let pushed = pushes(pose, knockback);
    if let Some(points) = pushed.filter(|_| speed_x.size != ZERO) {
        assert_eq!(
            speed_x.sign == Sign::Negative,
            points == Side::Left,
            "a push's pose: speed_x points its side"
        );
    }
    let (way, carry) = match (before.motion, pushed) {
        (Some(motion), _) => motion.model(facing),
        (None, Some(_)) => MotionName::Follows.model(facing),
        (None, None) => {
            let way = if speed_x.size == ZERO {
                facing
            } else if speed_x.sign == Sign::Negative {
                Side::Left
            } else {
                Side::Right
            };
            let carry = if way == facing {
                Carry::FollowsPad
            } else {
                Carry::CarriesOn
            };
            (way, carry)
        }
    };
    let airborne = matches!(
        pose.action,
        Action::TakingOff
            | Action::Jumping
            | Action::Spinning
            | Action::Falling
            | Action::WallJumping
            | Action::Leaping
            | Action::Turning(Turn::Jump | Turn::Fall)
    );
    let phase = if speed_y.sign == Sign::Negative && (airborne || pose.action == Action::Recoiling)
    {
        Phase::Rising
    } else if before.vertical_motion == VerticalPermission::NoMotion {
        Phase::Ground
    } else if airborne {
        Phase::Falling
    } else if before.falling == VerticalFall::Falling {
        Phase::GroundFalling
    } else {
        Phase::Ground
    };
    let jump_held = JumpHeld {
        frames: Wrapping(before.jump_held),
        before: before.landed_or_ended,
    };
    Samus {
        position: Position { x: x.0, y: y.0 },
        run: Run {
            speed: speed_x.size,
            way,
            carry,
            dash,
            dashing: before.dashing,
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

fn model_bounces(count: u8) -> Bounces {
    match count {
        0 => Bounces::None,
        1 => Bounces::Once,
        2 => Bounces::Twice,
        n => panic!("bounces {n}, past 2"),
    }
}

fn pushes(pose: Pose, knockback: Knockback) -> Option<Side> {
    if pose.action == Action::Recoiling {
        Some(knockback.side)
    } else if pose.action == Action::Leaping {
        Some(Side::of(pose.facing.back()))
    } else {
        None
    }
}

#[derive(Clone, Copy)]
struct Step {
    pose: Pose,
    radius: Radius,
    pad: Buttons,
    pressed: Buttons,
    animation_ends: Option<ClipEnd>,
    spin_turned_far: player::appearance::SpinTurn,
    hit: Option<Hit>,
}

fn step_of(f: &FrameTable) -> Step {
    let (pose, radius) = f.pose.sized();
    let jump = if f.jump_pressed == JumpPress::Pressed {
        button::JUMP
    } else {
        Buttons::default()
    };
    Step {
        pose,
        radius,
        pad: buttons(&f.pad),
        pressed: Buttons(buttons(&f.pressed).0 | jump.0),
        animation_ends: f.animation_ends.map(EndName::model),
        spin_turned_far: f.spin_turned_far,
        hit: f.hit.map(HitTable::model),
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

fn body_size(p: Pose, step: Step, end: Option<SizedPose>, known: &[SizedPose]) -> Option<Radius> {
    Some((step.pose, step.radius))
        .filter(|s| s.0 == p)
        .or_else(|| end.filter(|e| e.0 == p))
        .or_else(|| known.iter().find(|k| k.0 == p).copied())
        .map(|k| k.1)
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

fn given_body(given: Option<Radius>, p: Pose, fallback: Radius, ungiven: &mut Vec<Pose>) -> Radius {
    let Some(radius) = given else {
        ungiven.push(p);
        return fallback;
    };
    radius
}

fn given_heading(
    p: Pose,
    step: Step,
    end: Option<SizedPose>,
    content: &FrameTable,
) -> Option<types::weapons::FiringDirection> {
    if p == step.pose {
        content.previous_cannon_heading
    } else {
        end.filter(|e| e.0 == p).and(content.cannon_heading)
    }
}

fn run(vector: &Vector) -> Vec<String> {
    let name = format!("{} ({})", vector.id, vector.source);
    let rules = applied_rules(vector);
    let room = room(&vector.world);
    let checked = vector.checked();
    let frames: Vec<_> = vector
        .lead_in
        .iter()
        .chain([&checked])
        .map(|row| (row, step_of(row)))
        .collect();
    let mut samus = start(&vector.before, frames[0].1.pose);
    let last_next = vector.next_pose.as_ref().map(PoseTable::sized);
    let after_pose = vector.after.pose.as_ref().map(PoseTable::sized);
    let mut known: Vec<SizedPose> = frames
        .iter()
        .map(|(_, step)| (step.pose, step.radius))
        .collect();
    known.extend(last_next);
    known.extend(ending(vector));
    let mut parity = first_parity(vector.frame.model(), frames.len());
    let mut misses = Vec::new();
    let mut outcome = None;
    let mut refusal = None;
    let mut frames = frames.into_iter().enumerate().peekable();
    while let Some((n, (content, step))) = frames.next() {
        let last = frames.peek().is_none();
        let end = match frames.peek() {
            Some((_, (_, next))) => Some((next.pose, next.radius)),
            None => last_next,
        };
        let mut ungiven = Vec::new();
        let mut body = |p: Pose| {
            given_body(
                body_size(p, step, end, &known),
                p,
                step.radius,
                &mut ungiven,
            )
        };
        let cannon_heading = |p: Pose| given_heading(p, step, end, content);
        let frame = MovementFrame {
            parity,
            cannon_heading: &cannon_heading,
            ..vector.movement_frame(step)
        };
        parity = other(parity);
        let stepped = samus
            .moves(player::movement::MovementTurn::new(
                &frame, &mut body, &room, &rules,
            ))
            .and_then(|moves| samus.react(moves, step.hit).map_err(Unmoved::Refused));
        if let Some(p) = ungiven.first() {
            misses.push(format!(
                "{name}: frame {n} reads the body of {p:?}, not given"
            ));
            return misses;
        }
        match stepped {
            Ok(frame_outcome) => outcome = Some(frame_outcome),
            Err(Unmoved::Refused(refused)) if last => refusal = Some(refused),
            Err(Unmoved::Refused(refused)) => {
                let refused = show_refused(&refused);
                misses.push(format!("{name}: frame {n} refused: {refused}"));
                return misses;
            }
            Err(Unmoved::UnknownPose(unknown)) => {
                misses.push(format!("{name}: frame {n} starts in {unknown:?}"));
                return misses;
            }
        }
        let expected = if last && (after_pose.is_some() || refusal.is_some()) {
            None
        } else {
            end.map(|e| e.0)
        };
        if misses.is_empty() && matches!(expected, Some(e) if e != samus.pose) {
            misses.push(format!(
                "{name}: frame {n} ends in pose {:?}, expected {expected:?}",
                samus.pose
            ));
        }
    }
    let played = played(refusal.as_ref(), outcome.as_ref());
    misses.extend(mismatches(&name, &vector.after, &samus, played));
    misses
}

fn played<'a>(
    refusal: Option<&'a Refused<Refusal>>,
    outcome: Option<&'a Outcome>,
) -> Result<&'a Outcome, &'a Refused<Refusal>> {
    if let Some(refused) = refusal {
        return Err(refused);
    }
    Ok(outcome.expect("a checked frame"))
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
    fields.push((
        "refused",
        after.refused.as_ref().map(RefusedTable::show),
        show_played(played),
    ));
    if let Ok(outcome) = played {
        fields.extend(frame_outputs(after, outcome));
    }
    fields
        .into_iter()
        .filter_map(|(field, expected, actual)| {
            let expected = expected.filter(|e| *e != actual)?;
            Some(format!(
                "{name}: {field} expected {expected}, actual {actual}"
            ))
        })
        .collect()
}

fn run_pose_step(step: &PoseStep) -> Option<String> {
    let id = &step.id;
    if [&step.pose, &step.after.pose]
        .iter()
        .any(|p| p.radius.is_some())
    {
        return Some(format!("{id}: a pose step's poses give no radius"));
    }
    let start = step.pose.pose();
    let held = buttons(&step.pad);
    let jump = if step.jump_pressed == JumpPress::Pressed {
        button::JUMP
    } else {
        Buttons::default()
    };
    let pressed = Buttons(buttons(&step.pressed).0 | jump.0);
    let (met, animation_ends) = step.met.model();
    let items: Set<Item> = step.items.iter().map(|i| i.model()).collect();
    let moment = Moment {
        pad: held,
        pressed,
        items,
        animation_ends,
        speed: step.speed_x.unwrap_or(STILL).size,
        support: step.support(met),
        met,
    };
    let mut misses = Vec::new();
    if let Some(ordinary) = &step.ordinary {
        let formed = moment.ordinary_proposal(start).map(|p| p.map(proposed));
        let expected = Ok(ordinary.expected());
        if formed != expected {
            misses.push(format!(
                "{id} ({}): ordinary proposal expected {expected:?}, actual {formed:?}",
                step.source
            ));
        }
    }
    let chosen = moment.next_pose(start);
    let expected = Ok(step.after.pose.pose());
    if chosen != expected {
        misses.push(format!(
            "{id} ({}): pose expected {expected:?}, actual {chosen:?}",
            step.source
        ));
    }
    if misses.is_empty() {
        return None;
    }
    Some(misses.join("; "))
}

fn proposed(c: player::movement::Choice) -> (Pose, Vec<Effect>, AimStep) {
    (c.pose, c.effects.to_vec(), c.aim_step)
}

#[test]
fn the_discovery_release_keeps_the_ordinary_proposal_pending() {
    let steps = file().pose_step;
    let step = steps
        .iter()
        .find(|s| s.id == "R-discovery-ordinary-pose")
        .expect("the discovery release's pose step");
    assert!(
        step.pad.is_empty()
            && step.pressed.is_empty()
            && step.jump_pressed == JumpPress::NotPressed,
        "the release reads a neutral pad"
    );
    let (met, _) = step.met.model();
    assert_eq!(
        step.support(met),
        PoseSupport::Grounded,
        "she is released on the ground"
    );
    let expected = step.ordinary.as_ref().expect("a proposal").expected();
    let pose = step.pose.pose();
    let speed = step.speed_x.expect("her running speed");
    let fresh = Samus::appears(Position { x: ZERO, y: ZERO }, pose.facing).samus;
    assert_eq!(
        fresh.pending_proposal, None,
        "a new actor holds no proposal"
    );
    let mut samus = Samus {
        pose,
        run: Run {
            speed: speed.size,
            way: if speed.sign == Sign::Negative {
                Side::Left
            } else {
                Side::Right
            },
            ..fresh.run
        },
        choices: Choices {
            latest: pose,
            before: Some(Pose {
                action: Action::Still,
                ..pose
            }),
        },
        ..fresh
    };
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

    let restored = restored_samus(&samus);
    assert_eq!(restored, samus, "the held State restores whole");
    let kept = restored.pending_proposal.expect("the restored proposal");
    assert_eq!(kept.entry(), entered.pose);
    assert_eq!(kept.proposal().map(|p| p.map(proposed)), Ok(expected));

    let earlier = toml::to_string(&entered).unwrap();
    assert!(!earlier.contains("pending_proposal"), "{earlier}");
    assert_eq!(
        restored_samus(&entered),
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
    items.iter().map(show).collect::<Vec<_>>().join("; ")
}

fn show(f: Fixed) -> String {
    format!("{:04X}.{:04X}", f.pixel(), f.sub())
}

fn show_placed(placed: Option<Fixed>) -> String {
    let Some(placed) = placed else {
        return "none".to_owned();
    };
    show(placed)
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
        sign: if speed.negative() {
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

type Compared = (&'static str, Option<String>, String);

#[derive(Default)]
struct ExpectedState {
    x: Option<Quantity>,
    y: Option<Quantity>,
    pose: Option<Pose>,
    speed_x: Option<Signed>,
    dash: Option<Quantity>,
    speed_y: Option<Signed>,
    bounces: Option<u8>,
    dashing: Option<Dashing>,
    falling: Option<VerticalFall>,
    motion: Option<MotionName>,
    seated: Option<Seat>,
    jump_held: Option<u16>,
    landed_or_ended: Option<FrameBefore>,
    knockback_time: Option<PushTime>,
    knockback_side: Option<SideName>,
    knockback_push: Option<PushName>,
    getaway: Option<GetawaySide>,
    release_speed: Option<Placed>,
    latest_choice: Option<Pose>,
    choice_before: Option<EarlierChoice>,
}

fn part<T>(
    name: &'static str,
    expected: Option<T>,
    actual: T,
    show: impl Fn(T) -> String,
) -> Compared {
    (name, expected.map(&show), show(actual))
}

fn state_fields(e: &ExpectedState, samus: &Samus) -> Vec<Compared> {
    let mut fields = her_motion(e, samus);
    fields.extend(her_memory(e, samus));
    fields
}

fn her_motion(e: &ExpectedState, samus: &Samus) -> Vec<Compared> {
    let falling = if samus.vertical.speed == ZERO
        && matches!(samus.vertical.phase, Phase::Falling | Phase::GroundFalling)
    {
        VerticalFall::Falling
    } else {
        VerticalFall::Steady
    };
    let motion = MotionName::of(&samus.run, Side::of(samus.pose.facing));
    let debug = |v: &dyn core::fmt::Debug| format!("{v:?}");
    Vec::from([
        part("position.x", e.x.map(|q| q.0), samus.position.x, show),
        part("position.y", e.y.map(|q| q.0), samus.position.y, show),
        part("pose", e.pose, samus.pose, |p| debug(&p)),
        part("speed_x", e.speed_x, speed_x(samus), Signed::show),
        part("dash", e.dash.map(|q| q.0), samus.run.dash, show),
        part(
            "speed_y",
            e.speed_y,
            speed_y(samus.vertical.speed),
            Signed::show,
        ),
        part("bounces", e.bounces, bounces(samus.vertical.bounces), |n| {
            n.to_string()
        }),
        part("dashing", e.dashing, samus.run.dashing, |d| debug(&d)),
        part("falling", e.falling, falling, |f| debug(&f)),
        part("motion", e.motion, motion, |m| debug(&m)),
        part("seated", e.seated, samus.seat, |seat| debug(&seat)),
    ])
}

fn her_memory(e: &ExpectedState, samus: &Samus) -> Vec<Compared> {
    let debug = |v: &dyn core::fmt::Debug| format!("{v:?}");
    let k = samus.knockback;
    Vec::from([
        part("jump_held", e.jump_held, samus.jump_held.frames.0, |n| {
            n.to_string()
        }),
        part(
            "landed_or_ended",
            e.landed_or_ended,
            samus.jump_held.before,
            |previous| debug(&previous),
        ),
        part(
            "knockback.time",
            e.knockback_time.map(|t| t.0),
            k.time_left,
            |t| t.get().to_string(),
        ),
        part(
            "knockback.side",
            e.knockback_side.map(SideName::model),
            k.side,
            |s| debug(&s),
        ),
        part(
            "knockback.push",
            e.knockback_push.map(PushName::model),
            k.push,
            |p| debug(&p),
        ),
        part(
            "getaway",
            e.getaway.map(GetawaySide::model),
            samus.getaway,
            |g| debug(&g),
        ),
        part(
            "release_speed",
            e.release_speed.map(|p| p.0),
            samus.getaway_release_speed,
            show_placed,
        ),
        part(
            "choices.latest",
            e.latest_choice,
            samus.choices.latest,
            |p| debug(&p),
        ),
        part(
            "choices.before",
            e.choice_before.map(EarlierChoice::pose),
            samus.choices.before,
            |p| debug(&p),
        ),
    ])
}

fn outputs(after: &After, outcome: &Outcome) -> Vec<Compared> {
    let cell = |[x, y]: &[u16; 2]| format!("[{x}, {y}]");
    let touch = |t: &TouchTable| format!("{} {:?}", cell(&t.cell), t.way);
    let moved_to = outcome.position_after_moves;
    Vec::from([
        (
            "placed",
            after.placed.as_ref().map(|p| show_placed(p.0)),
            show_placed(outcome.placed),
        ),
        (
            "position_after_moves",
            after
                .position_after_moves
                .map(|[x, y]| format!("[{}, {}]", show(x.0), show(y.0))),
            format!("[{}, {}]", show(moved_to.x), show(moved_to.y)),
        ),
        (
            "rising",
            after.rising.map(|choice| format!("{choice:?}")),
            format!("{:?}", outcome.rising),
        ),
        (
            "skidding",
            after.skidding.map(|choice| format!("{choice:?}")),
            format!("{:?}", outcome.skidding),
        ),
        (
            "reached",
            after.reached.as_ref().map(|r| listed(r, touch)),
            listed(&outcome.reached_touches().collect::<Vec<_>>(), |t| {
                show_touch(*t)
            }),
        ),
        (
            "inside",
            after
                .inside
                .as_ref()
                .map(|i| listed(i, |visit| cell(&visit.cell))),
            listed(&outcome.inside_cells().collect::<Vec<_>>(), |c| {
                show_cell(*c)
            }),
        ),
        (
            "inside points",
            after
                .inside
                .as_ref()
                .map(|i| listed(i, |visit| format!("{:?}", visit.point))),
            listed(&outcome.inside, |visit| format!("{:?}", visit.point)),
        ),
        (
            "wall_test",
            after.wall_test.map(|w| format!("{w:?}")),
            format!("{:?}", WallTestName::of(outcome.wall_test)),
        ),
    ])
}

fn for_her_animation(after: &After, outcome: &Outcome) -> Vec<Compared> {
    Vec::from([
        (
            "dashing_after_moves",
            after
                .dashing_after_moves
                .map(|choice| format!("{choice:?}")),
            format!("{:?}", outcome.dash.dashing_after_moves),
        ),
        (
            "dash_began",
            after.dash_began.map(|choice| format!("{choice:?}")),
            format!("{:?}", outcome.dash.began),
        ),
        (
            "dash_lost",
            after.dash_lost.map(|choice| format!("{choice:?}")),
            format!("{:?}", outcome.dash.lost),
        ),
        (
            "handed_over",
            after.handed_over.map(|choice| format!("{choice:?}")),
            format!("{:?}", outcome.handed_over),
        ),
        (
            "heading_down",
            after.heading_down.map(|choice| format!("{choice:?}")),
            format!("{:?}", outcome.heading_down),
        ),
        (
            "speed_y_after_moves",
            after.speed_y_after_moves.map(Signed::show),
            speed_y(outcome.vertical_speed_after_moves).show(),
        ),
    ])
}

fn frame_outputs(after: &After, outcome: &Outcome) -> Vec<Compared> {
    let mut fields = Vec::from([(
        "pending_aim",
        after.pending_aim.as_ref().map(|aim| show_aim(aim.0)),
        show_aim(outcome.pending_aim),
    )]);
    fields.extend(compared_new_outputs(after, outcome));
    fields.extend(outputs(after, outcome));
    fields.extend(for_her_animation(after, outcome));
    fields.extend(compared_travels(
        after.travelled.as_ref(),
        &outcome.travelled,
    ));
    fields
}

fn compared_travels(expected: Option<&DistanceMap>, actual: &DirectionalTravels) -> Vec<Compared> {
    let expected = expected.map(DistanceMap::model);
    [
        ("travelled.left", Direction::Left),
        ("travelled.right", Direction::Right),
        ("travelled.up", Direction::Up),
        ("travelled.down", Direction::Down),
    ]
    .into_iter()
    .map(|(name, direction)| {
        (
            name,
            expected.as_ref().map(|e| speed_y(e[direction].0).show()),
            speed_y(actual[direction].0).show(),
        )
    })
    .collect()
}

#[test]
fn every_distance_history() {
    let histories = file().distance_history;
    assert!(!histories.is_empty(), "no distance histories");
    let mut misses = Vec::new();
    for history in &histories {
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
        let travels = compared_travels(Some(&history.after), &memory.travels);
        let differ = travels
            .into_iter()
            .filter(|(_, expected, actual)| expected.as_ref() != Some(actual));
        misses.extend(differ.map(|(field, expected, actual)| {
            format!(
                "{} ({}): {field} expected {expected:?}, actual {actual}",
                history.id, history.source
            )
        }));
    }
    assert!(
        misses.is_empty(),
        "{} of {} histories fail:\n{}",
        misses.len(),
        histories.len(),
        misses.join("\n")
    );
}

#[test]
fn every_jump_history() {
    let histories = file().jump_history;
    assert!(!histories.is_empty(), "no jump histories");
    let mut misses = Vec::new();
    for history in &histories {
        let mut memory = history.before.model();
        if history.input.drawn == DrawFrame::Drawn {
            memory.draw(history.input.held);
        }
        let expected = history.after.model();
        if memory != expected {
            misses.push(format!(
                "{} ({}, pressed {:?}): expected {expected:?}, actual {memory:?}",
                history.id, history.source, history.input.pressed
            ));
        }
    }
    assert!(
        misses.is_empty(),
        "{} of {} jump histories fail:\n{}",
        misses.len(),
        histories.len(),
        misses.join("\n")
    );
}

fn file() -> VectorFile {
    match toml::from_str(&vector_file::read("samus-movement").unwrap()) {
        Ok(file) => file,
        Err(error) => panic!("vector file: {} at {:?}", error.message(), error.span()),
    }
}

#[test]
fn every_vector() {
    let vectors = file().vector;
    assert!(!vectors.is_empty(), "no vectors");
    let failing: Vec<Vec<String>> = vectors.iter().map(run).filter(|m| !m.is_empty()).collect();
    assert!(
        failing.is_empty(),
        "{} of {} vectors fail:\n{}",
        failing.len(),
        vectors.len(),
        failing.concat().join("\n")
    );
}

#[test]
fn every_bound_actions_case_passes() {
    vector_file::for_each_case(file().bound_actions, |case| {
        vector_file::check_source(&case.id, &case.source);
        let mut bindings = default_controls();
        for (control, binding) in case.bindings {
            bindings[control] = binding;
        }
        let sample = ControllerSample {
            held: case.held.into_iter().collect(),
            pressed: case.pressed.into_iter().collect(),
        };
        let expected = match (case.movement, case.starts, case.refused) {
            (Some(held), Some(pressed), None) => Ok(MovementActions {
                held: buttons(&held),
                pressed: buttons(&pressed),
            }),
            (None, None, Some(control)) => Err(control),
            _ => panic!("{}: give both action sets or a refusal", case.id),
        };
        assert_eq!(sample.movement_actions(&bindings), expected, "{}", case.id);
    });
}

#[test]
fn every_ring_push() {
    let vectors = file().ring_push;
    assert!(!vectors.is_empty(), "no ring push vectors");
    for vector in vectors {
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
        assert!(toml::from_str::<RingGrant>(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn every_pose_step() {
    let steps = file().pose_step;
    assert!(!steps.is_empty(), "no pose steps");
    let misses: Vec<String> = steps.iter().filter_map(run_pose_step).collect();
    assert!(
        misses.is_empty(),
        "{} of {} pose steps fail:\n{}",
        misses.len(),
        steps.len(),
        misses.join("\n")
    );
}

#[test]
fn stepped_quarters_are_hash_or_dot() {
    let read = |text: &str| QuarterRow::try_from(text.to_owned());
    assert_eq!(
        read("#."),
        Ok(QuarterRow([types::Quarter::Solid, types::Quarter::Open]))
    );
    assert_eq!(
        read(".#"),
        Ok(QuarterRow([types::Quarter::Open, types::Quarter::Solid]))
    );
    for refused in ["#x", "# ", "X.", "o#", "##.", "#", ""] {
        assert!(read(refused).is_err(), "{refused:?} read as quarters");
    }
}

const C_WALL_UNTIL_NEXT_POSE: &str = r#"
id = "C-wall"
source = "constructed"
entries = ["WallsAndCeilings"]
world = { floor_top = 288, wall_right = 256 }
before = { position = ["00FA.0000", "010B.FFFF"], speed_x = "+0002.0000" }
pose = { body = "Upright", action = "Running", facing = "Right", radius = [5, 21] }
pad = ["right"]
jump_pressed = "NotPressed"
"#;

const RULES_KEYS: [(&str, &str, &str); 18] = [
    ("push_rise", "\"0005.0000\"", "\"0004.0000\""),
    ("push_gain", "\"0001.8000\"", "\"0001.0000\""),
    ("push_brake", "\"0000.8000\"", "\"0000.4000\""),
    ("push_top", "\"0005.0000\"", "\"0003.0000\""),
    ("leap_gain", "\"0000.C000\"", "\"0001.0000\""),
    ("leap_top", "\"0005.0000\"", "\"0003.0000\""),
    ("speed_cap", "\"Wordwise\"", "\"Exact\""),
    ("dash_gain", "\"0000.1000\"", "\"0000.2000\""),
    ("aim_step", "\"0001.0000\"", "\"0003.0000\""),
    ("elevator_descent", "\"0001.0000\"", "\"0002.0000\""),
    ("jump_speed", "\"0004.E000\"", "\"0003.0000\""),
    ("ground_pull", "\"0001.0000\"", "\"0002.0000\""),
    ("crouch_lowers", "\"0005.0000\"", "\"0003.0000\""),
    ("gravity", "\"0000.1C00\"", "\"0000.4000\""),
    ("wall_reach", "\"0008.0000\"", "\"0010.0000\""),
    ("small_body", "8", "17"),
    ("bounce_threshold", "3", "2"),
    ("move_limit", "15", "8"),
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
        .map(|(key, value, _)| format!("{key} = {value}"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(read(&all), game, "the game's values");
    for (key, _, other) in RULES_KEYS {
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
        "{C_WALL_UNTIL_NEXT_POSE}{}\nafter = {{}}\n",
        r#"next_pose = { body = "Upright", action = "AgainstWall", facing = "Right", radius = [5, 21] }"#
    );
    let with_body: Vector = toml::from_str(&given).expect("C-wall reads");
    assert_eq!(run(&with_body), Vec::<String>::new());
    let missing: Vector =
        toml::from_str(&format!("{C_WALL_UNTIL_NEXT_POSE}after = {{}}\n")).expect("it reads");
    let misses = run(&missing);
    assert!(
        misses.iter().any(|m| m.contains("not given")),
        "refused for no body: {misses:?}"
    );
}

const EVERY_TABLE: &str = r#"
id = "every-table"
source = "constructed"
entries = ["Landing"]
rules = { speed_cap = "Wordwise", dash_gain = "0000.1000", aim_step = "0001.0000", elevator_descent = "0001.0000", jump_speed = "0004.E000", ground_pull = "0001.0000", crouch_lowers = "0005.0000", gravity = "0000.1C00", wall_reach = "0008.0000", small_body = 8, bounce_threshold = 3, move_limit = 15, push_rise = "0005.0000", push_gain = "0001.8000", push_brake = "0000.8000", push_top = "0005.0000", leap_gain = "0000.C000", leap_top = "0005.0000"%0% }
items = ["MorphBall"]
world = { floor_top = 288, slope_floor = { block = [256, 272], surface = [16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16], factor = "1.00"%1% }, slope_ceiling = { block = [256, 0], surface = [17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17]%2% }, stepped = { block = [0, 0], quarters = ["..", ".."]%3% }, enemy = { centre = [8, 8], radius = [1, 1]%4% }, cells = [{ block = [16, 0], kind = "Spikes"%5% }]%6% }
before = { position = ["0100.0000", "0100.0000"], speed_y = "+0000.0000", motion = "Follows", vertical_motion = "MayMove", knockback = { time = 0, side = "Right", push = "None"%16% }%7% }
lead_in = [
  { pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21]%8% }, pad = [], jump_pressed = "NotPressed", hit = { side = "Left", time = 5%17% }%9% },
]
pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21]%10% }
next_pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21]%11% }
hit = { side = "Left", time = 5%18% }
pad = []
jump_pressed = "NotPressed"
after = { reached = [{ cell = [0, 0], way = "Down"%12% }], pose = { body = "Upright", action = "Still", facing = "Right"%13% }, travelled = { left = "+0000.0000", right = "+0000.0000", up = "+0000.0000", down = "+0000.0000"%15% }, knockback = { time = 4, side = "Left", push = "Up"%19% }, falling = "Steady", motion = "Follows"%14% }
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

fn with_unknown_key_in(text: &str, marks: usize, n: Option<usize>) -> String {
    (0..marks).fold(text.to_owned(), |text, mark| {
        let key = if Some(mark) == n { ", bogus = 1" } else { "" };
        text.replace(&format!("%{mark}%"), key)
    })
}

fn refuses_every_unknown_key<T: for<'de> Deserialize<'de>>(text: &str, marks: usize) -> bool {
    let known = with_unknown_key_in(text, marks, None);
    let mut unknown = (0..marks).map(|n| with_unknown_key_in(text, marks, Some(n)));
    toml::from_str::<T>(&known).is_ok()
        && unknown.all(|u| toml::from_str::<T>(&u).is_err())
        && toml::from_str::<T>(&format!("{known}bogus = 1\n")).is_err()
}

#[test]
fn an_unknown_key_or_name_is_refused() {
    assert!(
        refuses_every_unknown_key::<Vector>(EVERY_TABLE, TABLES),
        "a vector's"
    );
    assert!(
        refuses_every_unknown_key::<PoseStep>(STEP_TABLES, STEP_MARKS),
        "a pose step's"
    );
    assert!(
        toml::from_str::<VectorFile>(
            "vector = []\npose_step = []\ndistance_history = []\njump_history = []\nbogus = 1\n"
        )
        .is_err(),
        "the file's key"
    );
    let known = with_unknown_key_in(EVERY_TABLE, TABLES, None);
    let names = [
        ("\"Wordwise\"", "\"Word\""),
        ("\"0000.1C00\"", "\"1C00\""),
        ("small_body = 8", "small_body = \"8\""),
        ("\"MorphBall\"", "\"Morph\""),
        ("\"Spikes\"", "\"Spike\""),
        ("\"Upright\"", "\"Standing\""),
        ("\"Still\"", "\"Rest\""),
        ("\"Right\"", "\"East\""),
        ("\"Down\"", "\"Downward\""),
        ("\"0100.0000\"", "\"100\""),
        ("pad = []", "pad = [\"select\"]"),
        (
            "jump_pressed = \"NotPressed\"\nafter",
            "animation_ends = \"Ends\"\njump_pressed = \"NotPressed\"\nafter",
        ),
        ("\"Follows\"", "\"Follow\""),
        ("push = \"None\"", "push = \"Nothing\""),
        ("side = \"Left\"", "side = \"West\""),
        ("time = 5", "time = 46"),
        ("\"Still\", facing", "\"Recoil\", facing"),
    ];
    for (name, unknown) in names {
        let text = known.replacen(name, unknown, 1);
        assert_ne!(text, known, "{name} is in the vector");
        assert!(toml::from_str::<Vector>(&text).is_err(), "{unknown} read");
    }
    let step = with_unknown_key_in(STEP_TABLES, STEP_MARKS, None);
    let met = step.replace("\"nothing\"", "\"nothing_at_all\"");
    assert!(toml::from_str::<PoseStep>(&met).is_err(), "a met read");
}

const REFUSED_TABLES: &str = r#"
id = "refused-tables"
source = "constructed"
entries = ["TheRoomRefuses"]
world = { floor_top = 288, refused = [[256, 256]], cells = [{ block = [256, 240], kind = "ReactingBlock", answer = "Refused"%0% }]%1% }
before = { position = ["00FA.0000", "010B.FFFF"] }
pose = { body = "Upright", action = "Running", facing = "Right", radius = [5, 21] }
pad = []
jump_pressed = "NotPressed"
"#;

const REFUSED_SPAN_AFTER: &str = r#"after = { refused = { span = { first = [16, 15], way = "Down", length = 3%2% }, cell = [16, 16], reason = "Outside"%3% }%4% }
"#;

const REFUSED_TOUCH_AFTER: &str = r#"after = { refused = { touch = { cell = [16, 15], way = "Right"%2% }, reason = "Unanswered"%3% }%4% }
"#;

const REFUSED_MARKS: usize = 5;

#[test]
fn a_refusal_refuses_unknown_keys_and_names() {
    let [span, touch] = [REFUSED_SPAN_AFTER, REFUSED_TOUCH_AFTER].map(|after| {
        let tables = format!("{REFUSED_TABLES}{after}");
        assert!(refuses_every_unknown_key::<Vector>(&tables, REFUSED_MARKS));
        with_unknown_key_in(&tables, REFUSED_MARKS, None)
    });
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
        assert!(toml::from_str::<Vector>(&unknown).is_err(), "{to} read");
    }
}

const HISTORY_TABLES: &str = r#"
id = "history-tables"
source = "constructed"
entries = ["TravelledDistances"]
refresh = "Kept"
before = { left = "-0000.4000", right = "+0003.E000", up = "-0002.8000", down = "+0001.2000"%0% }
travels = [{ kind = "Walk", direction = "Left", accepted = "-0000.8000"%1% }]
after = { left = "-0000.8000", right = "+0003.E000", up = "-0002.8000", down = "+0001.2000"%2% }
"#;

const HISTORY_MARKS: usize = 3;

#[test]
fn distance_tables_refuse_unknown_or_missing_values() {
    assert!(refuses_every_unknown_key::<DistanceHistory>(
        HISTORY_TABLES,
        HISTORY_MARKS
    ));
    let known = with_unknown_key_in(HISTORY_TABLES, HISTORY_MARKS, None);
    for (from, to) in [
        ("kind = \"Walk\"", "kind = \"Teleport\""),
        ("direction = \"Left\"", "direction = \"West\""),
        ("accepted = \"-0000.8000\"", "accepted = \"0000.8000\""),
        (", down = \"+0001.2000\"", ""),
    ] {
        let unknown = known.replace(from, to);
        assert_ne!(unknown, known);
        assert!(
            toml::from_str::<DistanceHistory>(&unknown).is_err(),
            "{unknown}"
        );
    }
    let movement = with_unknown_key_in(EVERY_TABLE, TABLES, None);
    let missing = movement.replace(", down = \"+0000.0000\"", "");
    assert!(toml::from_str::<Vector>(&missing).is_err());
}

#[test]
fn caller_memory_preserves_complete_wrapping_values() {
    let values = [0_u32, 1, 0xFFFF_C000, 0x8000_0000, u32::MAX];
    for bits in values {
        let travels = DirectionalTravels::from_fn(|_| TravelDistance(Wrapping(bits)));
        let mut memory = TravelledDistances { travels };
        let saved = memory;
        memory.refresh();
        memory = saved;
        assert_eq!(memory.travels, travels);
        memory.record(TravelKind::Walk, Direction::Right, TravelDistance::ZERO);
        for direction in [Direction::Left, Direction::Up, Direction::Down] {
            assert_eq!(memory.travels[direction].0.0, bits);
        }
        assert_eq!(memory.travels[Direction::Right], TravelDistance::ZERO);
    }
    let negative_fraction = TravelDistance(
        Signed::try_from("-0000.4000".to_owned())
            .expect("signed fraction")
            .value(),
    );
    assert_eq!(negative_fraction.0.words(), (0xFFFF, 0xC000));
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
    assert!(
        run_pose_step(&step).is_some(),
        "a radius in a pose step passed"
    );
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
    let mut vectors = file().vector;
    for direction in directions {
        for id in [
            "C-aim-jump-press",
            "C-aim-moonwalk-turn",
            "C-aim-moonwalk-jump",
        ] {
            let vector = vectors
                .iter_mut()
                .find(|v| v.id == id)
                .expect("supplied movement vector");
            (vector.cannon_heading, vector.previous_cannon_heading) = match id {
                "C-aim-jump-press" => (Some(direction), None),
                _ => (None, Some(direction)),
            };
            vector.after.pending_aim = Some(PendingAim(Some(direction)));
            assert!(run(vector).is_empty(), "{id}: {direction:?}");
        }
        let mut retained = AimCheckpoint {
            aim: Some(direction),
        };
        let saved = toml::to_string(&retained).expect("serialize optional firing direction");
        retained.aim = None;
        assert_eq!(retained.aim, None);
        retained = toml::from_str(&saved).expect("restore optional firing direction");
        assert_eq!(retained.aim, Some(direction));
        for id in ["C-aim-jump-held", "C-aim-jump-released", "C-aim-same-pose"] {
            let vector = vectors
                .iter_mut()
                .find(|v| v.id == id)
                .expect("supplied no publication case");
            vector.cannon_heading = Some(direction);
            vector.previous_cannon_heading = Some(direction);
            assert!(run(vector).is_empty(), "{id}");
        }
    }
    let empty = AimCheckpoint { aim: None };
    let saved = toml::to_string(&empty).expect("serialize no pending aim");
    assert_eq!(toml::from_str::<AimCheckpoint>(&saved).unwrap(), empty);
}

#[test]
fn firing_content_and_expectations_are_strict() {
    let known = with_unknown_key_in(EVERY_TABLE, TABLES, None);
    for field in ["cannon_heading", "previous_cannon_heading"] {
        assert!(toml::from_str::<Vector>(&format!("{known}{field} = \"Upward\"\n")).is_err());
    }
    assert!(PendingAim::try_from("Upward".to_owned()).is_err());
    assert!(PendingAim::try_from("none".to_owned()).is_err());
}

#[test]
fn ordinary_call_delivers_outputs_and_comparison_checks_transport_fields() {
    let vectors = file().vector;
    let vector = vectors
        .iter()
        .find(|v| v.id == "C-output-spin-soft")
        .unwrap();
    let content = vector.checked();
    let step = step_of(&content);
    let end = vector.next_pose.as_ref().map(PoseTable::sized);
    let known = [
        vector.pose.sized(),
        vector.next_pose.as_ref().unwrap().sized(),
    ];
    let mut body = |pose| body_size(pose, step, end, &known).unwrap();
    let cannon = |_| None;
    let world = room(&vector.world);
    let mut samus = start(&vector.before, step.pose);
    let frame = MovementFrame {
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
        cannon_heading: &cannon,
    };
    let rules = MovementRules::default();
    let moves = samus
        .moves(player::movement::MovementTurn::new(
            &frame, &mut body, &world, &rules,
        ))
        .unwrap();
    let outcome = samus.react(moves, None).unwrap();
    let saved = toml::to_string(&samus).unwrap();
    let restored: Samus = toml::from_str(&saved).unwrap();
    assert_eq!(restored, samus);
    let mut next_firing = TravelledDistances::fresh();
    next_firing.travels = outcome.travelled;
    assert_eq!(next_firing.travels, outcome.travelled);
    let matches = |out: &Outcome| {
        compared_new_outputs(&vector.after, out)
            .iter()
            .all(|(_, expected, actual)| {
                expected.is_none() || matches!(expected, Some(expected) if expected == actual)
            })
    };
    assert!(matches(&outcome));
    for index in 0..outcome.touchdown_requests.len() {
        let mut wrong_cue = outcome.clone();
        wrong_cue.touchdown_requests[index].cue = CueId::Footstep;
        assert!(!matches(&wrong_cue), "wrong cue must fail");
        let mut wrong_occasion = outcome.clone();
        wrong_occasion.touchdown_requests[index].occasion = EffectOccasion::HurtSpinRestart;
        assert!(!matches(&wrong_occasion), "wrong occasion must fail");
    }
    let later_request = outcome.touchdown_requests[0];
    let mut transport = outcome.touchdown_requests.clone();
    transport.push(later_request);
    assert_eq!(transport[0], *transport.last().unwrap());
    assert_eq!(transport.len(), outcome.touchdown_requests.len() + 1);
    assert_eq!(outcome.touchdown_graphics, TouchdownGraphics::Published);
    assert!(outcome.floor_response.is_some());
}

#[test]
fn lowering_needs_down_pressed_not_merely_held() {
    let mut vectors = file().vector;
    let vector = vectors
        .iter_mut()
        .find(|v| v.id == "C-touch-lowering-look")
        .unwrap();
    assert_eq!(buttons(&vector.pad), button::DOWN);
    assert_eq!(buttons(&vector.pressed), button::DOWN);
    assert_eq!(run(vector), Vec::<String>::new());
    vector.after.pose = vector.next_pose.clone();
    vector.after.position = Some([
        Quantity(fixed(Wrapping(40), 0)),
        Quantity(fixed(Wrapping(176), 0xFFFF)),
    ]);
    vector.after.placed = Some(Placed(Some(fixed(Wrapping(176), 0xFFFF))));
    assert_eq!(run(vector), Vec::<String>::new());

    vector.pressed.clear();
    vector.next_pose = None;
    vector.after = toml::from_str(
        r#"
pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21] }
position = ["0028.0000", "00AB.FFFF"]
placed = "none"
reached = [{ cell = [32, 192], way = "Down" }]
"#,
    )
    .unwrap();
    assert_eq!(buttons(&vector.pad), button::DOWN);
    assert_eq!(run(vector), Vec::<String>::new());
}

#[test]
fn new_output_tables_and_names_are_strict() {
    for text in [
        "kind = \"UprightTouchdown\"\nspeed = \"+0001.1000\"\nbogus = 1",
        "kind = \"Landed\"\nspeed = \"+0001.1000\"",
    ] {
        assert!(toml::from_str::<FloorTable>(text).is_err());
    }
    let known = with_unknown_key_in(EVERY_TABLE, TABLES, None);
    for field in [
        "sprite_before_movement = \"Unknown\"",
        "cinematic_active = \"false\"",
        "cinematic_active = false",
        "cinematic_active = true",
    ] {
        assert!(toml::from_str::<Vector>(&format!("{known}{field}\n")).is_err());
    }
}

const STANDS_ON: &str = r#"
id = "choice-same-pose"
source = "constructed"
entries = ["WallJump"]
world = { floor_top = 288 }
before = { position = ["0100.0000", "010B.FFFF"] }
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
before = { position = ["0100.0000", "010B.FFFF"] }
pose = { body = "Upright", action = "Still", facing = "Screen", radius = [5, 21] }
pad = []
jump_pressed = "NotPressed"
after = { pose = { body = "Upright", action = "Still", facing = "Screen", radius = [5, 21] } }
"#;

#[test]
fn recorded_choice_tells_a_same_pose_choice_from_none() {
    let same: Vector = toml::from_str(STANDS_ON).expect("the standing frame reads");
    assert_eq!(run(&same), Vec::<String>::new());
    let (samus, outcome) = receipt(&same);
    assert_eq!(samus.pose, same.pose.pose(), "the pose stays the same");
    assert_eq!(outcome.recorded_choice, Some(same.pose.pose()));
    let started = Choices::starting_in(same.pose.pose());
    assert_eq!(
        samus.choices,
        Choices {
            latest: started.latest,
            before: Some(started.latest),
        }
    );

    let none: Vector = toml::from_str(RIDES_ON).expect("the ride reads");
    assert_eq!(run(&none), Vec::<String>::new());
    let (samus, outcome) = receipt(&none);
    assert_eq!(samus.pose, none.pose.pose(), "the pose stays the same");
    assert_eq!(outcome.recorded_choice, None);
    assert_eq!(samus.choices, Choices::starting_in(none.pose.pose()));
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GetawayVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(default)]
    request: GetawayRequest,
    #[serde(default)]
    view_left: u16,
    #[serde(default)]
    slowdown: u8,
    carry: Option<Signed>,
    #[serde(default)]
    solid: Vec<(u16, u16, u16, u16, GetawaySolid)>,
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
    x: Quantity,
    y: Quantity,
    down_travel: Signed,
    action: ActionName,
    landed_from: LandedFromName,
    facing: FacingName,
    release_speed: Quantity,
}

#[derive(Deserialize)]
enum GetawaySolid {
    Enemy,
    Block,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GetawayTable {
    x: Quantity,
    y: Quantity,
    speed: Quantity,
    down: Quantity,
    side: GetawaySide,
    facing: FacingName,
    radius: u16,
    #[serde(default)]
    recoil: GetawayPose,
    choice: Option<DeferredChoice>,
    dash: Option<Quantity>,
    vertical_phase: Option<Phase>,
    blast_lift: Option<Side>,
    release_speed: Option<Quantity>,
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
            facing: self.facing.model(),
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        }
    }

    fn deferred(&self) -> Option<(Pose, ())> {
        let action = match self.choice? {
            DeferredChoice::None => return None,
            DeferredChoice::Other => Action::StandingUp,
            DeferredChoice::BackwardLeap => Action::Leaping,
        };
        Some((
            Pose {
                action,
                ..self.pose()
            },
            (),
        ))
    }

    fn position(&self) -> Position {
        Pair {
            x: self.x.0,
            y: self.y.0,
        }
    }

    fn samus(&self) -> Samus {
        let pose = self.pose();
        let getaway = self.side.model();
        if let Some(down) = getaway.downward_speed() {
            assert_eq!(down, self.down.0);
        }
        Samus {
            position: self.position(),
            run: Run {
                speed: self.speed.0,
                way: Side::of(pose.facing),
                carry: Carry::FollowsPad,
                dash: self.dash.unwrap_or(Quantity(ZERO)).0,
                dashing: Dashing::Off,
            },
            vertical: Vertical {
                speed: if self.recoil == GetawayPose::Recoil {
                    ZERO
                } else {
                    self.down.0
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
            getaway_release_speed: self.release_speed.map(|speed| speed.0),
            pending_proposal: None,
        }
    }
}

impl GetawayVector {
    fn room(&self) -> Room {
        let mut world = room(&toml::from_str("").unwrap());
        for solid in &self.solid {
            place_solid(&mut world, solid);
        }
        world
    }
}

fn place_solid(
    world: &mut Room,
    &(left, top, right, bottom, ref kind): &(u16, u16, u16, u16, GetawaySolid),
) {
    match kind {
        GetawaySolid::Block => {
            world.blocks.extend((top..bottom).step_by(16).flat_map(|y| {
                (left..right)
                    .step_by(16)
                    .map(move |x| (corner([x, y]), Block::Solid))
            }));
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

fn getaway_travels(table: Option<[Signed; 4]>) -> DirectionalTravels {
    let Some([left, right, up, down]) = table else {
        return TravelledDistances::fresh().travels;
    };
    enum_map::enum_map! {
        Direction::Left => TravelDistance(left.value()),
        Direction::Right => TravelDistance(right.value()),
        Direction::Up => TravelDistance(up.value()),
        Direction::Down => TravelDistance(down.value()),
    }
}

fn getaway_frame() -> MovementFrame<'static> {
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
        cannon_heading: &|_| None,
    }
}

fn restored_samus(samus: &Samus) -> Samus {
    toml::from_str(&toml::to_string(samus).unwrap()).unwrap()
}

fn ordinary_cut(
    samus: &mut Samus,
    frame: &MovementFrame<'_>,
    body: &mut dyn FnMut(Pose) -> Radius,
    room: &Room,
) -> Outcome {
    let rules = MovementRules::default();
    let moves = samus
        .moves(player::movement::MovementTurn::new(
            frame, body, room, &rules,
        ))
        .unwrap();
    samus.react(moves, None).unwrap()
}

fn check_getaway_successor(vector: &GetawayVector, after: &GetawaySuccessor, mut samus: Samus) {
    let name = &vector.id;
    let mut restored = restored_samus(&samus);
    let mut body = |_| px_pair([5, 21]);
    let frame = getaway_frame();
    let room = vector.room();
    let outcome = ordinary_cut(&mut samus, &frame, &mut body, &room);
    let resumed = ordinary_cut(&mut restored, &frame, &mut body, &room);
    let pose = Pose {
        action: after
            .action
            .model(Turn::Ground, Some(after.landed_from.model())),
        facing: after.facing.model(),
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
    assert_eq!(
        samus.position,
        Pair {
            x: after.x.0,
            y: after.y.0
        },
        "{name}: successor position"
    );
    let mut travel = TravelledDistances::fresh().travels;
    travel[Direction::Down] = TravelDistance(after.down_travel.value());
    assert_eq!(outcome.travelled, travel, "{name}: successor travel");
    assert_eq!(
        outcome.floor_response.map(|response| response.kind),
        Some(player::movement::FloorResponseKind::UprightTouchdown),
        "{name}: ordinary landing response"
    );
    assert_eq!(samus.run.speed, ZERO, "{name}: successor speed");
    assert_eq!(samus.run.dash, ZERO, "{name}: successor dash");
    assert_eq!(
        samus.getaway_release_speed.unwrap_or(ZERO),
        after.release_speed.0,
        "{name}: successor release speed"
    );
    assert_eq!(
        samus.getaway_release_speed, None,
        "{name}: saved speed consumed"
    );
    assert_eq!(
        (restored, resumed),
        (samus, outcome),
        "{name}: continuation after restore"
    );
}

fn check_getaway_request(
    vector: &GetawayVector,
    frame: &MovementFrame<'_>,
    body: &mut dyn FnMut(Pose) -> Radius,
) {
    if let Some(attempt) = vector.attempted_x {
        let mut room = vector.room();
        room.enemies.clear();
        let unclipped = ordinary_cut(&mut vector.before.samus(), frame, body, &room);
        let direction = if attempt.value().negative() {
            Direction::Left
        } else {
            Direction::Right
        };
        assert_eq!(
            unclipped.travelled[direction],
            TravelDistance(attempt.value()),
            "{}: unclipped request",
            vector.id
        );
    }
}

fn check_getaway(vector: &GetawayVector) {
    let name = format!("{} ({})", vector.id, vector.source);
    let mut samus = vector.before.samus();
    let mut travelled = getaway_travels(vector.travel_before);
    let mut deferred = vector.before.deferred();
    let mut blast_lift = vector.before.blast_lift;
    let start = samus.getaway;
    let radius = if matches!(start, Getaway::Travelling(_)) {
        21
    } else {
        vector.before.radius
    };
    if vector.request == GetawayRequest::Requested {
        samus.request_getaway();
    } else {
        let mut body = |pose| {
            assert_eq!(
                pose,
                vector.before.pose(),
                "{name}: only the start body applies"
            );
            px_pair([5, radius])
        };
        let frame = MovementFrame {
            view_left: Wrapping(vector.view_left),
            getaway_slowdown: player::movement::GetawaySlowdown::new(vector.slowdown).unwrap(),
            getaway_carry: vector.carry.unwrap_or(STILL).value(),
            ..getaway_frame()
        };
        let outcome = ordinary_cut(&mut samus, &frame, &mut body, &vector.room());
        check_getaway_request(vector, &frame, &mut body);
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
                samus.vertical.speed, vector.before.down.0,
                "{name}: ordinary motion retained"
            );
        }
        outcome.deferred_motion.discard_pose(&mut deferred);
        outcome.deferred_motion.discard_blast_lift(&mut blast_lift);
        travelled = outcome.travelled;
    }
    let after = &vector.after;
    assert_eq!(samus.position, after.position(), "{name}: position");
    assert_eq!(samus.pose, after.pose(), "{name}: pose");
    assert_eq!(radius, after.radius, "{name}: collision height");
    assert_eq!(samus.getaway, after.side.model(), "{name}: shove state");
    assert_eq!(samus.run.speed, after.speed.0, "{name}: horizontal speed");
    assert_eq!(
        samus.run.dash,
        after.dash.unwrap_or(Quantity(ZERO)).0,
        "{name}: retained dash"
    );
    assert_eq!(
        samus.vertical.phase,
        after.vertical_phase.unwrap_or(Phase::Ground),
        "{name}: vertical phase"
    );
    assert_eq!(blast_lift, after.blast_lift, "{name}: pending blast lift");
    assert_eq!(
        samus
            .getaway
            .downward_speed()
            .unwrap_or(samus.vertical.speed),
        after.down.0,
        "{name}: downward speed"
    );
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
    if let Some(speed) = after.release_speed {
        assert_eq!(
            samus.getaway_release_speed,
            Some(speed.0),
            "{name}: saved release speed"
        );
    }
    if let Some(successor) = &vector.successor {
        check_getaway_successor(vector, successor, samus);
    }
}

#[test]
fn getaway_release_keeps_the_reduced_speed_through_limit_and_respects_seating() {
    let mut vector = file()
        .getaway
        .into_iter()
        .find(|v| v.id == "Gm-release-drop")
        .unwrap();
    vector.carry = Some(Signed::try_from("-0010.8000".to_owned()).unwrap());
    vector.attempted_x = Some(Signed::try_from("-000F.0000".to_owned()).unwrap());
    check_getaway(&vector);

    let mut seated = vector.after.samus();
    seated.seat = Seat::Seated;
    let mut body = |_| px_pair([5, 21]);
    let frame = getaway_frame();
    let empty = room(&toml::from_str("").unwrap());
    let outcome = ordinary_cut(&mut seated, &frame, &mut body, &empty);
    assert_eq!(
        outcome.travelled[Direction::Down],
        TravelDistance(Wrapping(0x0001_0000))
    );
    assert_eq!(seated.position.y, vector.after.y.0 + Wrapping(0x0001_0000));
    assert_eq!(seated.pose.action, Action::Falling);
    assert_eq!(seated.getaway_release_speed, None);
}

#[test]
fn getaway_retains_non_leap_candidates_and_their_commands() {
    let vector = file()
        .getaway
        .into_iter()
        .find(|v| v.id == "Gm-damage-choice")
        .unwrap();
    let mut samus = vector.before.samus();
    let mut body = |_| px_pair([5, 21]);
    let frame = MovementFrame {
        pad: Buttons(button::LEFT.0 | button::JUMP.0),
        ..getaway_frame()
    };
    let world = vector.room();
    let before = samus.choices;
    let no_choice = ordinary_cut(&mut samus, &frame, &mut body, &world);
    assert_eq!(no_choice.recorded_choice, None);
    assert_eq!(samus.choices, before);
    assert_eq!(samus.pose, before.latest);

    let rules = MovementRules::default();
    let mut moves = samus
        .moves(player::movement::MovementTurn::new(
            &frame, &mut body, &world, &rules,
        ))
        .unwrap();
    let candidate = Pose {
        action: Action::Falling,
        ..samus.pose
    };
    moves.supply_getaway_candidate(Some(player::movement::Choice {
        effects: &[player::movement::Effect::AlongHerFacing],
        ..player::movement::Choice::instead(candidate)
    }));
    let resolved = samus.react(moves, None).unwrap();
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
    assert!(!vectors.is_empty());
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GetawayHistory {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    start_pose: Option<HistoryPose>,
    prior: HistoryPose,
    older: HistoryPose,
    without_handoff: Option<WithoutHandoff>,
    turns: Vec<HistoryTurn>,
}

#[derive(Deserialize, Clone, Copy)]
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
        Some(Pose {
            body: Body::Upright,
            action: match self {
                Self::None => return None,
                Self::Standing => Action::Still,
                Self::Crouching => Action::Crouching,
                Self::Recoiling => Action::Recoiling,
                Self::Falling => Action::Falling,
                Self::JumpLanding => Action::Landing(LandedFrom::Jump),
            },
            facing: Facing::Right,
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        })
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
    down_speed: Option<Quantity>,
    down_travel: Option<Signed>,
    release_speed: Option<Quantity>,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WithoutHandoff {
    visible_pose: HistoryPose,
    heading: ReleaseHeading,
    down_speed: Quantity,
    down_travel: Signed,
    release_speed: Quantity,
}

impl WithoutHandoff {
    fn check(&self, mut start: Samus, play: impl FnOnce(&mut Samus) -> Outcome, name: &str) {
        assert!(
            start.getaway_release_speed.is_some(),
            "{name}: release handoff"
        );
        start.getaway_release_speed = None;
        let mut samus = start;
        let out = play(&mut samus);
        let mut travelled = TravelledDistances::fresh().travels;
        travelled[Direction::Down] = TravelDistance(self.down_travel.value());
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
            samus.vertical.speed, self.down_speed.0,
            "{name}: without handoff speed"
        );
        assert_eq!(
            samus.getaway_release_speed,
            saved_release(self.release_speed),
            "{name}: without handoff saved speed"
        );
    }
}

fn saved_release(speed: Quantity) -> Option<Fixed> {
    Some(speed.0).filter(|&speed| speed != ZERO)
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
            Some(HistoryCommand::EndDash) => &[player::movement::Effect::LoseDash][..],
            None => &[],
        };
        Some(player::movement::Choice {
            effects,
            ..player::movement::Choice::instead(pose)
        })
    }

    fn room(&self, release: Option<&GetawayVector>) -> Room {
        if let Some(release) = release {
            return release.room();
        }
        let mut world = room(&toml::from_str("floor_top = 160").unwrap());
        if self.turn == GetawayTurn::Release {
            world.enemies.push(Hitbox {
                centre: px_pair([78, 139]),
                radius: px_pair([8, 8]),
            });
        }
        world
    }

    fn check_motion(&self, samus: &Samus, out: &Outcome, name: &str) {
        if let Some(pose) = self.visible_pose {
            assert_eq!(Some(samus.pose), pose.model(), "{name}: visible pose");
        }
        if let Some(heading) = &self.heading {
            assert_eq!(samus.vertical.phase, heading.phase(), "{name}: heading");
        }
        let stopped = matches!(self.heading, Some(ReleaseHeading::None))
            || matches!(self.visible_pose, Some(HistoryPose::JumpLanding));
        let speed =
            self.down_speed
                .map(|speed| speed.0)
                .or(if stopped { Some(ZERO) } else { None });
        if let Some(speed) = speed {
            assert_eq!(samus.vertical.speed, speed, "{name}: vertical speed");
        }
        let down = self
            .down_travel
            .map(|travel| TravelDistance(travel.value()));
        if let Some(down) = down {
            assert_eq!(out.travelled[Direction::Down], down, "{name}: down travel");
        }
        if let Some(down) = down
            && self.turn == GetawayTurn::Ordinary
        {
            let mut expected = TravelledDistances::fresh().travels;
            expected[Direction::Down] = down;
            assert_eq!(out.travelled, expected, "{name}: ordinary accepted travel");
        }
        if let Some(speed) = self.release_speed {
            assert_eq!(
                samus.getaway_release_speed,
                saved_release(speed),
                "{name}: saved speed"
            );
        }
    }

    fn play(
        &self,
        samus: &mut Samus,
        movement: player::movement::MovementTurn<'_, Room>,
    ) -> Outcome {
        let mut moves = samus.moves(movement).unwrap();
        if matches!(self.turn, GetawayTurn::Travel | GetawayTurn::Release) {
            moves.supply_getaway_candidate(self.candidate());
        }
        let out = samus.react(moves, None).unwrap();
        if self.turn == GetawayTurn::Arm {
            let completed = *samus;
            samus.request_getaway();
            assert_eq!(
                *samus,
                Samus {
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
        samus.run.speed, base.after.speed.0,
        "{name}: horizontal speed"
    );
    assert_eq!(samus.run.dash, ZERO, "{name}: dash cleared");
    assert_eq!(samus.run.carry, Carry::FollowsPad, "{name}: acceleration");
    assert_eq!(
        samus.getaway_release_speed,
        base.after.release_speed.map(|speed| speed.0),
        "{name}: saved release speed"
    );
}

fn history_start(before: &GetawayTable, release: Option<&GetawayVector>) -> Samus {
    let Some(base) = release else {
        return before.samus();
    };
    base.before.samus()
}

fn check_getaway_history(vector: &GetawayHistory, release_drop: &GetawayVector) {
    let name = format!("{} ({})", vector.id, vector.source);
    let before: GetawayTable = toml::from_str(
        r#"
x = "0060.0000"
y = "008B.FFFF"
speed = "0000.0000"
down = "0000.0000"
side = "Idle"
facing = "Right"
radius = 21
"#,
    )
    .unwrap();
    let release = if vector.turns.first().unwrap().turn == GetawayTurn::Release {
        Some(release_drop)
    } else {
        None
    };
    let mut samus = history_start(&before, release);
    if let Some(pose) = vector.start_pose {
        samus.pose = pose.model().unwrap();
    }
    samus.choices = Choices {
        latest: vector.prior.model().unwrap(),
        before: vector.older.model(),
    };
    let mut body = |_| px_pair([5, 21]);
    let mut checkpoint = None;
    let mut comparison = vector.without_handoff.as_ref();
    for turn in &vector.turns {
        let world = turn.room(release);
        let mut frame = getaway_frame();
        let label = turn.turn;
        let stop = release.filter(|_| label == GetawayTurn::Release);
        if let Some(base) = stop {
            frame.getaway_slowdown = player::movement::GetawaySlowdown::new(base.slowdown).unwrap();
            frame.getaway_carry = base.carry.unwrap_or(STILL).value();
        }
        let rules = MovementRules::default();
        let out = turn.play(
            &mut samus,
            player::movement::MovementTurn::new(&frame, &mut body, &world, &rules),
        );
        turn.check_motion(&samus, &out, &format!("{name}: {label:?}"));
        if let Some(base) = stop {
            check_release_motion(&samus, &out, base, &name);
        }
        assert_eq!(
            out.recorded_choice,
            turn.recorded_choice.model(),
            "{name}: {label:?} recorded choice"
        );
        assert_eq!(
            samus.choices.latest,
            turn.prior.model().unwrap(),
            "{name}: {label:?} prior pose"
        );
        assert_eq!(
            samus.choices.before,
            turn.older.model(),
            "{name}: {label:?} older pose"
        );
        let restored = checkpoint.take();
        let mut play = |samus: &mut Samus| {
            turn.play(
                samus,
                player::movement::MovementTurn::new(&frame, &mut body, &world, &rules),
            )
        };
        if let Some(restored) = restored
            && label == GetawayTurn::Ordinary
            && let Some(expected) = comparison.take()
        {
            expected.check(restored, &mut play, &name);
        }
        if let Some(mut restored) = restored {
            let resumed = play(&mut restored);
            assert_eq!(
                (restored, resumed),
                (samus, out),
                "{name}: replay of {label:?}"
            );
        }
        if matches!(label, GetawayTurn::Start | GetawayTurn::Release) {
            let restored = restored_samus(&samus);
            assert_eq!(restored, samus, "{name}: {label:?} checkpoint");
            checkpoint = Some(restored);
        }
    }
    assert!(
        checkpoint.is_none(),
        "{name}: checkpoint has no continuation"
    );
    assert!(comparison.is_none(), "{name}: missing handoff comparison");
}

#[test]
fn getaway_release_drops_the_command_when_fit_substitutes_a_pose() {
    let vectors = file();
    let base = vectors
        .getaway
        .iter()
        .find(|v| v.id == "Gm-release-drop")
        .unwrap();
    let release = &vectors
        .getaway_history
        .iter()
        .find(|v| v.id == "Gm-release-choice")
        .unwrap()
        .turns[0];
    let mut samus = base.before.samus();
    let recoil = samus.pose;
    let mut world = base.room();
    world.ceiling_bottom = Some(112);
    let mut body = |pose: Pose| match (pose.body, pose.action) {
        (Body::Upright, Action::Falling) => px_pair([5, 27]),
        (Body::Crouched, _) => px_pair([5, 16]),
        _ => px_pair([5, 21]),
    };
    let frame = MovementFrame {
        getaway_slowdown: player::movement::GetawaySlowdown::new(base.slowdown).unwrap(),
        getaway_carry: base.carry.unwrap_or(STILL).value(),
        ..getaway_frame()
    };
    let rules = MovementRules::default();
    let mut moves = samus
        .moves(player::movement::MovementTurn::new(
            &frame, &mut body, &world, &rules,
        ))
        .unwrap();
    moves.supply_getaway_candidate(Some(player::movement::Choice {
        effects: &[
            player::movement::Effect::LoseDash,
            player::movement::Effect::AlongHerFacing,
        ],
        ..release.candidate().unwrap()
    }));
    let out = samus.react(moves, None).unwrap();
    check_release_motion(&samus, &out, base, "substituted release");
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

    let mut restored = restored_samus(&samus);
    let ordinary = ordinary_cut(&mut samus, &frame, &mut body, &world);
    let resumed = ordinary_cut(&mut restored, &frame, &mut body, &world);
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
    assert!(!vectors.getaway_history.is_empty());
    for vector in &vectors.getaway_history {
        check_getaway_history(vector, release_drop);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreatedVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    creation: Creation,
    after: WholeState,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoodVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: WholeState,
    after: WholeState,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Creation {
    position: [Quantity; 2],
    pose: BodilessPose,
}

impl Creation {
    fn standing_facing(&self) -> Facing {
        let pose = self.pose.0;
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
struct BodilessPose(Pose);

impl TryFrom<PoseTable> for BodilessPose {
    type Error = &'static str;

    fn try_from(table: PoseTable) -> Result<Self, Self::Error> {
        match table.radius {
            Some(_) => Err("a creation's or a stand's pose gives no radius"),
            None => Ok(Self(table.pose())),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WholeState {
    position: [Quantity; 2],
    pose: BodilessPose,
    speed_x: Signed,
    dash: Quantity,
    speed_y: Signed,
    bounces: u8,
    dashing: Dashing,
    falling: VerticalFall,
    motion: MotionName,
    seated: Seat,
    jump_held: u16,
    landed_or_ended: FrameBefore,
    last_draw_held: JumpButton,
    knockback: KnockbackTable,
    getaway: GetawaySide,
    release_speed: Placed,
    choices: ChoicesTable,
    travelled: DistanceMap,
}

impl WholeState {
    fn expected(&self) -> ExpectedState {
        let [x, y] = self.position;
        ExpectedState {
            x: Some(x),
            y: Some(y),
            pose: Some(self.pose.0),
            speed_x: Some(self.speed_x),
            dash: Some(self.dash),
            speed_y: Some(self.speed_y),
            bounces: Some(self.bounces),
            dashing: Some(self.dashing),
            falling: Some(self.falling),
            motion: Some(self.motion),
            seated: Some(self.seated),
            jump_held: Some(self.jump_held),
            landed_or_ended: Some(self.landed_or_ended),
            knockback_time: Some(self.knockback.time),
            knockback_side: Some(self.knockback.side),
            knockback_push: Some(self.knockback.push),
            getaway: Some(self.getaway),
            release_speed: Some(self.release_speed),
            latest_choice: Some(self.choices.latest.0),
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
            falling: self.falling,
            jump_held: self.jump_held,
            landed_or_ended: self.landed_or_ended,
            dashing: self.dashing,
            knockback: Some(self.knockback),
            motion: Some(self.motion),
            vertical_motion: VerticalPermission::MayMove,
        };
        Samus {
            seat: self.seated,
            getaway: self.getaway.model(),
            getaway_release_speed: self.release_speed.0,
            pending_proposal: None,
            choices: Choices {
                latest: self.choices.latest.0,
                before: self.choices.before.pose(),
            },
            ..start(&before, self.pose.0)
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
            |jump| format!("{jump:?}"),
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
    #[serde(rename = "none")]
    None,
}

impl EarlierChoice {
    const fn pose(self) -> Option<Pose> {
        match self {
            Self::None(NoChoice::None) => None,
            Self::Chosen(pose) => Some(pose.0),
        }
    }
}

fn failing(id: &str, source: &str, fields: Vec<Compared>) -> Option<String> {
    let differ: Vec<String> = fields
        .into_iter()
        .filter_map(|(field, expected, actual)| {
            let expected = expected.filter(|e| *e != actual)?;
            Some(format!("{field} expected {expected}, actual {actual}"))
        })
        .collect();
    if differ.is_empty() {
        return None;
    }
    Some(format!("{id} ({source}): {}", differ.join("; ")))
}

#[test]
fn every_creation() {
    let creations = file().created;
    assert!(!creations.is_empty(), "no creations");
    let failed: Vec<String> = creations
        .iter()
        .filter_map(|vector| {
            let [x, y] = vector.creation.position;
            let place = Position { x: x.0, y: y.0 };
            let made = Samus::appears(place, vector.creation.standing_facing());
            let fields = vector
                .after
                .compared(&made.samus, made.last_draw, &made.travelled);
            failing(&vector.id, &vector.source, fields)
        })
        .collect();
    assert!(
        failed.is_empty(),
        "{} of {} creations fail:\n{}",
        failed.len(),
        creations.len(),
        failed.join("\n")
    );
}

#[test]
fn every_stand() {
    let stands = file().stood;
    assert!(!stands.is_empty(), "no stands");
    let failed: Vec<String> = stands
        .iter()
        .filter_map(|vector| {
            let mut samus = vector.before.samus();
            samus.stand_still_facing_left();
            let fields =
                vector
                    .after
                    .compared(&samus, vector.before.last_draw(), &vector.before.travels());
            failing(&vector.id, &vector.source, fields)
        })
        .collect();
    assert!(
        failed.is_empty(),
        "{} of {} stands fail:\n{}",
        failed.len(),
        stands.len(),
        failed.join("\n")
    );
}

fn marked_state(first: usize) -> String {
    let m = |n: usize| format!("%{}%", first.wrapping_add(n));
    format!(
        r#"{{ position = ["0000.0000", "0000.0000"], pose = {{ body = "Upright", action = "Still", facing = "Right"{} }}, speed_x = "+0000.0000", dash = "0000.0000", speed_y = "+0000.0000", bounces = 0, dashing = "Off", falling = "Steady", motion = "Follows", seated = "Unseated", jump_held = 0, landed_or_ended = "Other", last_draw_held = "Up", knockback = {{ time = 0, side = "Left", push = "None"{} }}, getaway = "Idle", release_speed = "none", choices = {{ latest = {{ body = "Upright", action = "Still", facing = "Right"{} }}, before = {{ body = "Upright", action = "Still", facing = "Left"{} }}{} }}, travelled = {{ left = "+0000.0000", right = "+0000.0000", up = "+0000.0000", down = "+0000.0000"{} }}{} }}"#,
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
creation = {{ position = ["0000.0000", "0000.0000"], pose = {{ body = "Upright", action = "Still", facing = "Right"%0% }}%1% }}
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
entries = ["TheIntroStandsHerLeft"]
before = {}
after = {}
"#,
        marked_state(0),
        marked_state(STATE_MARKS)
    )
}

const STOOD_MARKS: usize = 2 * STATE_MARKS;

#[test]
fn a_creation_or_a_stand_refuses_unknown_or_missing_parts() {
    let created = created_tables();
    assert!(refuses_every_unknown_key::<CreatedVector>(
        &created,
        CREATED_MARKS
    ));
    let stood = stood_tables();
    assert!(refuses_every_unknown_key::<StoodVector>(
        &stood,
        STOOD_MARKS
    ));
    let known = with_unknown_key_in(&created, CREATED_MARKS, None);
    for (from, to) in [
        ("getaway = \"Idle\"", "getaway = \"Resting\""),
        ("getaway = \"Idle\"", "getaway = \"Travelling\""),
        ("release_speed = \"none\"", "release_speed = \"None\""),
        ("motion = \"Follows\"", "motion = \"Follow\""),
        (
            "facing = \"Right\" }, speed_x",
            "facing = \"Right\", radius = [5, 21] }, speed_x",
        ),
        (
            "facing = \"Right\" } }",
            "facing = \"Right\", radius = [5, 21] } }",
        ),
        (", last_draw_held = \"Up\"", ""),
        (", seated = \"Unseated\"", ""),
    ] {
        let unknown = known.replacen(from, to, 1);
        assert_ne!(unknown, known, "{from} is in the creation");
        assert!(
            toml::from_str::<CreatedVector>(&unknown).is_err(),
            "{unknown}"
        );
    }
    for (from, to) in [
        ("getaway = \"Idle\"", "getaway = \"Left\""),
        ("release_speed = \"none\"", "release_speed = \"0001.8000\""),
    ] {
        let other = known.replacen(from, to, 1);
        assert!(toml::from_str::<CreatedVector>(&other).is_ok(), "{other}");
    }
    let made: CreatedVector = toml::from_str(&known).unwrap();
    assert!(
        made.after.choices.before.pose().is_some(),
        "an earlier pose read"
    );
}

mod spin_end_offers {
    use super::{ActionName, ButtonName, GunName, file, receipt};
    use enum_map::EnumMap;
    use player::appearance::{
        Appearance, AppearanceContent, AppearanceFrame, AppearanceRules, BoostSound, ButtonHold,
        Charge, Clip, Dash, DrawVerticalHeading, Figure, FramePart, Inputs, Liquid, Paces,
        PaletteOpportunity, PulseColours, update,
    };
    use player::pose::{Action, Sprite};
    use render::{Colour, RowColours};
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
        queue: SoundGroup,
        allowance: CueAllowance,
        waiting: u8,
        result: EffectDisposition,
    }

    impl Admission {
        const fn joined(queue: SoundGroup, allowance: CueAllowance, waiting: u8) -> Self {
            Self {
                queue,
                allowance,
                waiting,
                result: EffectDisposition::Joined,
            }
        }

        const fn at_limit(allowance: CueAllowance, waiting: u8) -> Self {
            Self {
                queue: SoundGroup::Action,
                allowance,
                waiting,
                result: EffectDisposition::AtLimit,
            }
        }
    }

    #[test]
    fn accepted_touchdown_and_drawing_have_distinct_ordered_offers() {
        let mut movement = file();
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
            let frame = movement.vector.iter_mut().find(|row| row.id == id).unwrap();
            frame.sprite_before_movement = Some(sprite);
            let before = Figure {
                pose: frame.pose.pose(),
                sprite,
            };
            let (samus, moved) = receipt(frame);
            assert!(moved.floor_response.is_some());
            let after = Figure {
                pose: samus.pose,
                sprite: moved.sprite,
            };
            let mut offers = moved.touchdown_requests;
            offers.extend(drawing(before, after));
            assert_eq!(offers, expected);
            assert_admission(
                &offers,
                5,
                &[
                    (
                        expected[0],
                        Admission::joined(SoundGroup::Action, CueAllowance::Six, 5),
                    ),
                    (
                        LAND,
                        Admission::joined(SoundGroup::Contact, CueAllowance::Six, 0),
                    ),
                    (
                        DRAW_END,
                        Admission::joined(SoundGroup::Action, CueAllowance::Fifteen, 6),
                    ),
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
        let before = Figure {
            pose: frame.pose.pose(),
            sprite: Sprite::Plain,
        };
        let (samus, moved) = receipt(&frame);
        assert!(moved.floor_response.is_some());
        let after = Figure {
            pose: samus.pose,
            sprite: moved.sprite,
        };
        let mut offers = moved.touchdown_requests;
        offers.extend(drawing(before, after));
        assert_eq!(offers, [TOUCHDOWN_END, DRAW_END]);
        for (waiting, drawing) in [
            (
                6,
                Admission::joined(SoundGroup::Action, CueAllowance::Fifteen, 6),
            ),
            (
                14,
                Admission::joined(SoundGroup::Action, CueAllowance::Fifteen, 14),
            ),
            (15, Admission::at_limit(CueAllowance::Fifteen, 15)),
        ] {
            assert_admission(
                &offers,
                waiting,
                &[
                    (
                        TOUCHDOWN_END,
                        Admission::at_limit(CueAllowance::Six, waiting),
                    ),
                    (DRAW_END, drawing),
                ],
            );
        }
    }

    #[test]
    fn ending_a_spin_in_the_air_only_offers_at_drawing() {
        let mut air = file()
            .vector
            .into_iter()
            .find(|row| row.id == "C-output-spin-end")
            .unwrap();
        air.world.floor_top = None;
        air.pad = vec![ButtonName::Shoot];
        air.pressed = vec![ButtonName::Shoot];
        let next = air.next_pose.as_mut().unwrap();
        next.action = ActionName::Jumping;
        next.landed_from = None;
        next.gun = GunName::Drawn;
        next.radius = Some([5, 19]);
        let before = Figure {
            pose: air.pose.pose(),
            sprite: Sprite::Plain,
        };
        let (samus, moved) = receipt(&air);
        assert!(moved.floor_response.is_none());
        assert_eq!(moved.touchdown_requests, []);
        assert_eq!(samus.pose.action, Action::Jumping);
        let after = Figure {
            pose: samus.pose,
            sprite: moved.sprite,
        };
        let offers = drawing(before, after);
        assert_eq!(offers, [DRAW_END]);
        assert_admission(
            &offers,
            6,
            &[(
                DRAW_END,
                Admission::joined(SoundGroup::Action, CueAllowance::Fifteen, 6),
            )],
        );
    }

    fn assert_admission(
        offers: &[EffectOffer],
        waiting: u8,
        expected: &[(EffectOffer, Admission)],
    ) {
        let bank = EffectBank::new(SPIN_ROWS).unwrap();
        let initial =
            std::iter::repeat_n(CueId::PlainSpin, usize::from(waiting)).collect::<VecDeque<_>>();
        let mut seed = SenderCheckpoint::new(OfferCurrent::ENABLED);
        seed.senders[SoundGroup::Action].queue = CueQueue::try_from(initial).unwrap();
        let mut sender = EffectSender::restore(&bank, seed.clone()).unwrap();
        let mut actual = Vec::new();
        for &offer in offers {
            let report = sender.offer(offer).unwrap();
            assert_eq!((report.cue, report.occasion), (offer.cue, offer.occasion));
            assert_eq!(report.permission, OfferPermission::Enabled);
            let admission = Admission {
                queue: report.queue,
                allowance: report.allowance,
                waiting: report.waiting.get(),
                result: report.result,
            };
            actual.push((offer, admission));
        }
        assert_eq!(actual, expected);
        assert_final_queues((&seed, sender.state()), expected);
    }

    fn assert_final_queues(
        (before, after): (&SenderCheckpoint, &SenderCheckpoint),
        expected: &[(EffectOffer, Admission)],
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
                .collect::<VecDeque<_>>();
            assert_eq!(sender.queue.cues(), &expected_queue);
        }
    }

    fn joined_offers(
        group: SoundGroup,
        expected: &[(EffectOffer, Admission)],
    ) -> impl Iterator<Item = CueId> + '_ {
        expected
            .iter()
            .filter(move |(_, admission)| {
                admission.queue == group && admission.result == EffectDisposition::Joined
            })
            .map(|(offer, _)| offer.cue)
    }

    fn drawing(figure: Figure, figure_after: Figure) -> Vec<sound::EffectOffer> {
        let black = RowColours([Colour::BLACK; 16]);
        let content = DrawingContent {
            colours: PulseColours {
                hurt: black,
                suits: EnumMap::from_fn(|_| black),
                cinematic_grey: black,
            },
        };
        let frame = AppearanceFrame {
            inputs: Inputs {
                figure,
                figure_after,
                moves: Set::default(),
                dash: Dash::Off,
                run_held: ButtonHold::Released,
                heading_down: DrawVerticalHeading::UpOrStill,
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
        };
        let (_, outputs) = update(
            Appearance::initialized(WholeEnergy::ZERO),
            (&frame, BoostSound::Observed(SoundsWaiting::NONE)),
            &content,
            &AppearanceRules::VANILLA,
        )
        .unwrap();
        outputs.offers().collect::<Vec<_>>()
    }

    struct DrawingContent {
        colours: PulseColours,
    }

    impl AppearanceContent for DrawingContent {
        fn clip(&self, _: &Figure) -> Option<&Clip> {
            None
        }

        fn paces(&self) -> &Paces {
            panic!("a drawing opportunity does no clip playback")
        }

        fn pulse_colours(&self) -> &PulseColours {
            &self.colours
        }
    }
}
