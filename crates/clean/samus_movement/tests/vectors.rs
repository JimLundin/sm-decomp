//! Runs every vector and pose step of `scenarios/vectors/samus-movement.toml` through the model.
//!
//! The file is read with `toml` and `serde` into its shape, declared once below as the file's
//! header gives it: every table refuses a key the shape doesn't know, and every name a value it
//! doesn't know, so an unknown key or name fails the test rather than being skipped. A vector
//! whose frame reads the body of a pose it doesn't give is refused, and so is a pose step that
//! gives a body, which the chart never reads. The model's types are built from the shape; they
//! know nothing of the reader.

#![cfg(test)]

use core::cell::RefCell;
use core::num::Wrapping;
use samus_movement::{
    Bounces, CATALOGUE, Carry, Choices, Dashing, Direction, DirectionalTravels, DrawnJumpHistory,
    Frame, FrameBefore, Getaway, Hit, JumpButton, JumpHeld, Knockback, Met, Moment, Outcome, Phase,
    Push, PushFrames, Question, Refused, Rules, Run, Samus, Seat, SpeedCap, TravelDistance,
    TravelKind, TravelledDistances, Unmoved, Vertical, WallTest,
};
use serde::Deserialize;
use types::{
    Action, Aim, Block, Body, Buttons, Cell, Checked, ClipEnd, Facing, Fixed, GridCell, Gun,
    Heading, Hitbox, Item, LandedFrom, Legs, Pair, Parity, Parts, Pose, Position, Px, Radius, Set,
    Side, Slope, SlopeFaces, Span, SpanWay, Touch, Turn, Way, World, ZERO, button, fixed,
};

/// One vector without a lead-in, played through the single step: her State and the frame's
/// outputs.
fn receipt(vector: &Vector) -> (Samus, Outcome) {
    assert!(vector.lead_in.is_empty());
    let step = step_of(&vector.checked());
    let end = vector.next_pose.as_ref().map(PoseTable::sized);
    let mut known = vec![vector.pose.sized()];
    known.extend(end);
    known.extend(ending(vector));
    let body = |pose| body_size(pose, step, end, &known).unwrap();
    let headings = |_| None;
    let world = room(&vector.world);
    let frame = Frame {
        view_left: Wrapping(0),
        getaway_slowdown: samus_movement::Slowdown::NONE,
        getaway_carry: ZERO,
        sprite_before_movement: vector
            .sprite_before_movement
            .unwrap_or(types::Sprite::Plain),
        cinematic_active: vector.cinematic_active,
        pad: step.pad,
        pressed: step.pressed,
        items: vector.items.iter().map(|i| (i.model(), true)).collect(),
        spin_turned_far: step.spin_turned_far,
        elevator_moving: vector.world.elevator_moving,
        parity: vector.frame.model(),
        animation_ends: step.animation_ends,
        body: &body,
        cannon_heading: &headings,
    };
    let mut samus = start(&vector.before, step.pose);
    let rules = applied_rules(vector);
    let moves = samus.moves(&frame, &world, &rules).unwrap();
    let outcome = samus.react(moves, step.hit).unwrap();
    (samus, outcome)
}

/// Spec: `AnimationEnds`. An end that hands over its pose takes it without pose fit, whatever
/// body the caller gives the pose handed over: her State and every output of the frame are
/// the same at every height, and nothing places her.
#[test]
fn animation_handover_bypasses_fit_at_every_supplied_target_height() {
    let mut vectors = file().vector;
    let vector = vectors
        .iter_mut()
        .find(|v| v.id == "C-attempt-taller-animation-handover")
        .unwrap();
    assert_eq!(run(vector), Vec::<String>::new());
    let (expected_state, expected_outcome) = receipt(vector);
    assert!(expected_outcome.handed_over);
    assert_eq!(expected_outcome.placed, None);
    for radius in [[0, 0], [5, 19], [5, 21], [u16::MAX, u16::MAX]] {
        vector.next_pose.as_mut().unwrap().radius = Some(radius);
        let (state, outcome) = receipt(vector);
        assert_eq!(state, expected_state);
        assert_eq!(outcome, expected_outcome);
    }
}

/// Spec: `MovesAsShePosed`. Her position after her moves is compared wherever a vector gives
/// it, and tells apart her moves from the aim change's step that follows them: standing at
/// 00FF.0000 with the pad asking to run, her moves leave her there and the step takes her on.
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

/// Spec: `SolidEnemies`, `SlopesCarry`. Several solid enemies decide in the world's order: the
/// first she reaches and doesn't overlap, not the nearest. Each order of the same two enemies
/// leaves her where its vector says, seated or not, and swapping the order changes the frame.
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

/// Spec §12, `PushStarts`: a frame reports "push started" exactly where its push starts, which
/// her knockback tells: she starts the frame with no push under way and ends it with one.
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
        let expected = before.is_none() && samus.knockback.push.is_some();
        assert_eq!(outcome.push_started, expected, "{}", vector.id);
        started += usize::from(expected);
    }
    assert!(started > 0, "no vector starts a push");
}

// ---- The file's shape.

/// The vector file: its `[[vector]]` and `[[pose_step]]` tables.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    /// The vectors.
    vector: Vec<Vector>,
    /// Isolated observations of caller-held `TravelledDistances`.
    distance_history: Vec<DistanceHistory>,
    /// Jump history through a draw that may update it, her motion paused.
    jump_history: Vec<JumpHistory>,
    /// The pose steps.
    pose_step: Vec<PoseStep>,
    /// Flyby requests, starts and travel cuts.
    getaway: Vec<GetawayVector>,
    getaway_history: Vec<GetawayHistory>,
    /// Newly created Samuses (spec `NewlyCreated`): creations, not frames.
    created: Vec<CreatedVector>,
    /// The intro's stands (spec `TheIntroStandsHerLeft`): not frames.
    stood: Vec<StoodVector>,
}

/// A `[[jump_history]]`: jump held through across one cut of a passage, which may or may not
/// hold a draw that updates jump history.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JumpHistory {
    /// Its id.
    id: String,
    /// The record it comes from, or "constructed".
    source: String,
    /// The spec's behaviours it exercises.
    entries: Vec<String>,
    /// The history at the cut's start.
    before: HistoryTable,
    /// What the cut brings.
    input: DrawInput,
    /// The history at the cut's end.
    after: HistoryTable,
}

/// Jump history as a passage holds it: the count in draws, the previous draw's jump, and the
/// frame before.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryTable {
    /// The count, in draws.
    frames: u16,
    /// Jump held on the previous draw that updated jump history.
    last_draw_held: bool,
    /// Landed or ended the frame before.
    landed_or_ended: bool,
}

impl HistoryTable {
    /// The model's history.
    const fn model(&self) -> DrawnJumpHistory {
        DrawnJumpHistory {
            jump_held: JumpHeld {
                frames: Wrapping(self.frames),
                before: if self.landed_or_ended {
                    FrameBefore::LandedOrEnded
                } else {
                    FrameBefore::Other
                },
            },
            last_draw: jump_button(self.last_draw_held),
        }
    }
}

/// Jump held or up.
const fn jump_button(held: bool) -> JumpButton {
    if held {
        JumpButton::Held
    } else {
        JumpButton::Up
    }
}

/// A cut's input: whether it holds a draw that updates jump history, jump held, and the
/// controller's own press, which the draw doesn't read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawInput {
    /// The cut holds a draw that updates jump history.
    drawn: bool,
    /// Jump held at that draw.
    held: bool,
    /// The controller's poll saw jump just pressed.
    pressed: Option<bool>,
}

/// A `[[vector]]`: a short run of frames, the lead-in's and then the one it checks.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    /// Its id.
    id: String,
    /// The record holding the checked frame's result, or "constructed".
    source: String,
    /// The spec's behaviours it exercises.
    entries: Vec<String>,
    /// The rules, where they aren't the reference's.
    rules: Option<RulesTable>,
    /// The items switched on.
    #[serde(default)]
    items: Vec<ItemName>,
    /// The stand-in room.
    world: WorldTable,
    /// Samus at the start.
    before: Before,
    /// The frames before the checked one, oldest first.
    #[serde(default)]
    lead_in: Vec<FrameTable>,
    /// The pose at the checked frame's start.
    pose: PoseTable,
    /// The pose chosen during the checked frame, where it changes.
    next_pose: Option<PoseTable>,
    /// Actual prior figure, independent of items; vector format defaults to Plain.
    sprite_before_movement: Option<types::Sprite>,
    /// Vector format defaults cinematic to inactive.
    #[serde(default)]
    cinematic_active: bool,
    /// The checked frame's parity.
    #[serde(default)]
    frame: ParityName,
    /// The buttons held.
    pad: Vec<ButtonName>,
    /// Jump just pressed.
    jump_pressed: bool,
    /// The other buttons just pressed.
    #[serde(default)]
    pressed: Vec<ButtonName>,
    /// The end the animation of her pose reaches, if any.
    animation_ends: Option<EndName>,
    /// The input "spin turned far".
    #[serde(default)]
    spin_turned_far: bool,
    /// Imported new pose cannon content.
    cannon_heading: Option<samus_movement::FiringDirection>,
    /// Imported old pose cannon content.
    previous_cannon_heading: Option<samus_movement::FiringDirection>,
    /// The checked frame's hit, if one comes (spec §12).
    hit: Option<HitTable>,
    /// What is compared at the checked frame's end.
    after: After,
}

impl Vector {
    /// The checked frame, as a lead-in frame gives one.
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

/// The frame's hit (the header's `hit`): the side it pushes her to, and how many frames its push
/// lasts.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct HitTable {
    /// The way it pushes her.
    side: SideName,
    /// How many frames its push lasts.
    time: PushTime,
}

impl HitTable {
    /// The model's hit.
    const fn model(self) -> Hit {
        Hit {
            side: self.side.model(),
            push: self.time.0,
        }
    }
}

/// How long a push lasts, as the model admits it (spec §12: at most 45).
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

/// `before.knockback`: the knockback at the start, every part given.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct KnockbackTable {
    /// The push time left.
    time: PushTime,
    /// The side it pushes her to.
    side: SideName,
    /// The push under way.
    push: PushName,
}

/// `after.knockback`: the parts of the knockback compared, each only where given.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AfterKnockback {
    /// The push time left.
    time: Option<PushTime>,
    /// The side it pushes her to.
    side: Option<SideName>,
    /// The push under way.
    push: Option<PushName>,
}

/// A lead-in frame: the pose it starts in, and what the frame brings.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameTable {
    /// The pose at its start.
    pose: PoseTable,
    /// The buttons held.
    pad: Vec<ButtonName>,
    /// Jump just pressed.
    jump_pressed: bool,
    /// The other buttons just pressed.
    #[serde(default)]
    pressed: Vec<ButtonName>,
    /// The end the animation of her pose reaches, if any.
    animation_ends: Option<EndName>,
    /// The input "spin turned far".
    #[serde(default)]
    spin_turned_far: bool,
    /// Imported new pose cannon content.
    cannon_heading: Option<samus_movement::FiringDirection>,
    /// Imported old pose cannon content.
    previous_cannon_heading: Option<samus_movement::FiringDirection>,
    /// The frame's hit, if one comes (spec §12).
    hit: Option<HitTable>,
}

/// A `[[pose_step]]`: one frame of the pose chart.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PoseStep {
    /// Its id.
    id: String,
    /// The record it comes from, or "constructed".
    source: String,
    /// The spec's behaviours it exercises.
    entries: Vec<String>,
    /// The items switched on.
    #[serde(default)]
    items: Vec<ItemName>,
    /// The pose at the frame's start.
    pose: PoseTable,
    /// The buttons held.
    pad: Vec<ButtonName>,
    /// Jump just pressed.
    jump_pressed: bool,
    /// The other buttons just pressed.
    #[serde(default)]
    pressed: Vec<ButtonName>,
    /// Her horizontal speed at the frame's start, 0 where missing.
    speed_x: Option<Signed>,
    /// In the air once the frame's moves are made; where missing, as her pose and what her moves
    /// met say (`PoseStep::in_the_air`).
    in_the_air: Option<bool>,
    /// What the frame's moves met.
    met: MetName,
    /// The pose the frame ends in.
    after: StepAfter,
}

impl PoseStep {
    /// Whether she is in the air once the frame's moves are made: as the step says, else in the
    /// air in `Jumping` (the spring ball's hop too), `Spinning`, `Falling` and `WallJumping` and
    /// after walking off a ledge, and on the ground after a landing and in every other pose (a
    /// take-off and a turn are on the ground).
    fn in_the_air(&self, met: Option<Met>) -> bool {
        let in_air_pose = matches!(
            self.pose.action,
            ActionName::Jumping
                | ActionName::Spinning
                | ActionName::Falling
                | ActionName::WallJumping
        );
        self.in_the_air
            .unwrap_or_else(|| met == Some(Met::NoFloor) || met != Some(Met::Floor) && in_air_pose)
    }
}

/// A pose step's `after`: the pose alone.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StepAfter {
    /// The pose the frame ends in.
    pose: PoseTable,
}

/// A vector's `rules`: the parameters it adjusts, each a value of the one `Rules` the model
/// reads; a parameter it doesn't name keeps the game's value.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesTable {
    /// `WordwiseTopSpeed`'s switch.
    speed_cap: Option<SpeedCapName>,
    /// `Dash`: the dash gained a frame.
    dash_gain: Option<Quantity>,
    /// `AimingAndShooting`: the step forward into another running pose.
    aim_step: Option<Quantity>,
    /// `RidingTheElevator`: the ride's descent a frame.
    elevator_descent: Option<Quantity>,
    /// `Jumping`: the jump's speed without the hi-jump boots.
    jump_speed: Option<Quantity>,
    /// `FollowingTheGround`: the pull beyond her speed on the ground.
    ground_pull: Option<Quantity>,
    /// `ShrinkingLowersHer`: the crouch's own distance.
    crouch_lowers: Option<Quantity>,
    /// `RisingAndFalling`: the pull a frame.
    gravity: Option<GravityQuantity>,
    /// `WallJump`: the near-wall test's move.
    wall_reach: Option<Quantity>,
    /// `PoseFitAfterMoves`: the old body's half-height under which a change is refused.
    small_body: Option<u16>,
    /// `Landing`: the pixel part from which a landing makes the ball's bounce 1.
    bounce_threshold: Option<u16>,
    /// `BlocksStopFlush`: the horizontal move's limit.
    move_limit: Option<u16>,
    /// `PushStarts`: the push's rise.
    push_rise: Option<Quantity>,
    /// `PushMoves`: the push's gain a frame.
    push_gain: Option<Quantity>,
    /// `PushMoves`: the push's brake a frame.
    push_brake: Option<Quantity>,
    /// `PushMoves`: the push's top speed.
    push_top: Option<Quantity>,
    /// `BackwardLeap`: the leap's gain a frame.
    leap_gain: Option<Quantity>,
    /// `BackwardLeap`: the leap's top speed.
    leap_top: Option<Quantity>,
}

impl RulesTable {
    /// `rules` with each parameter this table names set to its value.
    fn applied(&self, mut rules: Rules) -> Rules {
        let set = |value: &mut Fixed, q: Option<Quantity>| {
            if let Some(q) = q {
                *value = q.0;
            }
        };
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
        let set_px = |value: &mut Px, n: Option<u16>| {
            if let Some(n) = n {
                *value = Wrapping(n);
            }
        };
        set_px(&mut rules.small_body, self.small_body);
        set_px(&mut rules.bounce_threshold, self.bounce_threshold);
        set_px(&mut rules.move_limit, self.move_limit);
        if let Some(cap) = self.speed_cap {
            rules.speed_cap = cap.model();
        }
        rules
    }
}

/// A pose (spec §2), with her body's size there where a vector gives it.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct PoseTable {
    /// The body.
    body: BodyName,
    /// The action.
    action: ActionName,
    /// The facing.
    facing: FacingName,
    /// Her body's half-width and half-height, `[x, y]` in px.
    radius: Option<[u16; 2]>,
    /// The aim.
    #[serde(default)]
    aim: AimName,
    /// The gun.
    #[serde(default)]
    gun: GunName,
    /// The turn, for `Turning`.
    #[serde(default)]
    turn: TurnName,
    /// What she landed from, for `Landing`.
    landed_from: Option<LandedFromName>,
    /// The legs.
    #[serde(default)]
    legs: LegsName,
}

/// The stand-in room (the header's `world`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorldTable {
    /// The y of a solid floor's top face; every row from it down is solid.
    floor_top: Option<u32>,
    /// The x of a solid wall's left face; every column from it rightward is solid.
    wall_right: Option<u32>,
    /// The y of a solid ceiling's bottom face; every row above it is solid.
    ceiling_bottom: Option<u32>,
    /// One sloped floor block, or a list of them.
    slope_floor: Option<OneOrMore<SlopeTable>>,
    /// One sloped ceiling block.
    slope_ceiling: Option<SlopeTable>,
    /// One solid block's top-left corner.
    solid_block: Option<[u16; 2]>,
    /// One stepped block.
    stepped: Option<SteppedTable>,
    /// One solid enemy.
    enemy: Option<EnemyTable>,
    #[serde(default)]
    enemies: Vec<EnemyTable>,
    /// She stands on an elevator that is moving.
    #[serde(default)]
    elevator_moving: bool,
    /// The other kinds of cell.
    #[serde(default)]
    cells: Vec<CellTable>,
    /// The top-left corners of the cells it refuses (spec `TheRoomRefuses`).
    #[serde(default)]
    refused: Vec<[u16; 2]>,
}

/// One table of a kind, or a list of them.
#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMore<T> {
    /// One.
    One(T),
    /// A list.
    More(Vec<T>),
}

/// A sloped block.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SlopeTable {
    /// Its top-left corner.
    block: [u16; 2],
    /// The surface's row at each of its 16 columns; 16 an empty column, 17 one far past.
    surface: [u16; 16],
    /// The walk factor, 1.00 by default.
    factor: Option<Factor>,
}

/// A stepped block.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SteppedTable {
    /// Its top-left corner.
    block: [u16; 2],
    /// Its upper row of quarters then its lower.
    quarters: [QuarterRow; 2],
}

/// A stepped block's row of two 8 px quarters, from the left, as the header writes it: each
/// character "#" (solid) or "." (air), and no other.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(try_from = "String")]
struct QuarterRow([bool; 2]);

impl TryFrom<String> for QuarterRow {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let quarter = |c: char| match c {
            '#' => Ok(true),
            '.' => Ok(false),
            other => Err(format!("{text:?}: {other:?} is neither \"#\" nor \".\"")),
        };
        let solid = text
            .chars()
            .map(quarter)
            .collect::<Result<Vec<bool>, String>>()?;
        match solid[..] {
            [left, right] => Ok(Self([left, right])),
            _ => Err(format!("{text:?} is no row of two quarters")),
        }
    }
}

/// A solid enemy.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EnemyTable {
    /// Its centre, in px.
    centre: [u16; 2],
    /// Its half-width and half-height, in px.
    radius: [u16; 2],
}

/// One of the other kinds of cell.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CellTable {
    /// Its top-left corner.
    block: [u16; 2],
    /// Its kind.
    kind: CellKind,
    /// The world's answer for every touch this frame, for a cell that answers.
    #[serde(default)]
    answer: AnswerName,
    /// The top-left corner of the cell a stand-in names.
    names: Option<[u16; 2]>,
}

/// What the player can tell about Samus at the start (the header's `before`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one yes-or-no key of the header's `before`, read apart"
)]
struct Before {
    /// Her position, `[x, y]`.
    position: [Quantity; 2],
    /// Her horizontal speed, 0 where missing.
    speed_x: Option<Signed>,
    /// Her dash, 0 where missing.
    dash: Option<Quantity>,
    /// Her vertical speed, 0 where missing.
    speed_y: Option<Signed>,
    /// The ball's bounces.
    #[serde(default)]
    bounces: u8,
    /// On the ground, falling at a vertical speed of 0.
    #[serde(default)]
    falling: bool,
    /// Jump held through's count.
    #[serde(default)]
    jump_held: u16,
    /// Jump held through's frame before.
    #[serde(default)]
    landed_or_ended: bool,
    /// Whether she is dashing.
    #[serde(default)]
    dashing: bool,
    /// The knockback; missing, no push time and no push under way.
    knockback: Option<KnockbackTable>,
    /// Her horizontal motion's memory (spec §1.2), "Follows" where missing in a push's pose.
    motion: Option<MotionName>,
    /// In an airborne pose, no vertical motion at all (a floor stopped the push).
    #[serde(default)]
    no_vertical_motion: bool,
}

/// What a vector compares at the checked frame's end, each only where given.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    /// Whether she is seated on a slope.
    seated: Option<bool>,
    /// The floor response accepted this frame, or "None".
    floor_response: Option<ExpectedFloor>,
    /// The touchdown's sound requests, in order.
    touchdown_requests: Option<Vec<types::SoundIdentity>>,
    /// The touchdown graphics opportunity.
    touchdown_graphics: Option<bool>,
    /// Fresh publication, not a separate test-support calculation or retained state.
    pending_aim: Option<PendingAim>,
    /// Her position, `[x, y]`.
    position: Option<[Quantity; 2]>,
    /// Her position after her moves, `[x, y]`, before the aim change's step and the pose
    /// change move her.
    position_after_moves: Option<[Quantity; 2]>,
    /// Complete latest signed ordinary distances, checked from movement's output.
    travelled: Option<DistanceMap>,
    /// Her x alone.
    position_x: Option<Quantity>,
    /// Her horizontal speed.
    speed_x: Option<Signed>,
    /// Her vertical speed.
    speed_y: Option<Signed>,
    /// Her dash.
    dash: Option<Quantity>,
    /// The ball's bounces.
    bounces: Option<u8>,
    /// The pose she ends in, where pose fit changed the one chosen.
    pose: Option<PoseTable>,
    /// Jump held through's count.
    jump_held: Option<u16>,
    /// Jump held through's frame before.
    landed_or_ended: Option<bool>,
    /// Where a placement put her.
    placed: Option<Placed>,
    /// Whether she is rising.
    rising: Option<bool>,
    /// Whether she skids.
    skidding: Option<bool>,
    /// The cells her moves and looks reach.
    reached: Option<Vec<TouchTable>>,
    /// The cells she is inside.
    inside: Option<Vec<[u16; 2]>>,
    /// The near-wall test's outcome.
    wall_test: Option<WallTestName>,
    /// Whether she is dashing at the frame's end.
    dashing: Option<bool>,
    /// Whether she is dashing once her moves are made.
    dashing_after_moves: Option<bool>,
    /// Whether her dash began this frame.
    dash_began: Option<bool>,
    /// Whether her dash was lost this frame.
    dash_lost: Option<bool>,
    /// Whether her animation's end handed over her pose.
    handed_over: Option<bool>,
    /// Whether she is heading down as her moves leave her.
    heading_down: Option<bool>,
    /// Her vertical speed as her moves leave her, at `heading_down`'s point.
    speed_y_after_moves: Option<Signed>,
    /// The parts of the knockback it gives.
    knockback: Option<AfterKnockback>,
    /// Whether she ends the frame falling at 0 (spec §1.2).
    falling: Option<bool>,
    /// Her horizontal motion's memory (spec §1.2).
    motion: Option<MotionName>,
    /// The question the frame was refused on, with the room's reason (spec `TheRoomRefuses`).
    refused: Option<RefusedTable>,
}

impl After {
    /// Her State as this `after` expects it, each part where it gives it; her x from
    /// `position`, else from `position_x`.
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

/// `after.refused`: the question a frame was refused on, a span's cell or a touch, with the
/// room's reason. Its cells are cells, `[x, y]` each 0 to 4,095, not top-left corners.
#[derive(Deserialize)]
#[serde(untagged)]
enum RefusedTable {
    /// A cell of a span.
    Span(RefusedSpan),
    /// A touch.
    Touch(RefusedTouch),
}

/// A refused cell of a span, and the room's reason.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RefusedSpan {
    /// The span.
    span: SpanTable,
    /// The cell refused.
    cell: [u16; 2],
    /// The room's reason.
    reason: Refusal,
}

/// A span: its first cell, its way and its length in cells.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpanTable {
    /// Its first cell.
    first: [u16; 2],
    /// Its way.
    way: SpanWayName,
    /// Its length, in cells.
    length: u16,
}

/// A refused touch, and the room's reason.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RefusedTouch {
    /// The touch: its cell and its way.
    touch: TouchTable,
    /// The room's reason.
    reason: Refusal,
}

impl RefusedTable {
    /// As `show_refused` writes a refusal.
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

/// A refused frame's question and reason, as `RefusedTable::show` writes one.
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

/// Explicit None or a response; every nested field is consumed, no unknown fields allowed.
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

fn show_floor(response: Option<types::FloorResponse>) -> String {
    let Some(r) = response else {
        return "None".to_owned();
    };
    let (kind, count) = match r.kind {
        types::FloorResponseKind::UprightTouchdown => (FloorKindName::UprightTouchdown, None),
        types::FloorResponseKind::BallSettles => (FloorKindName::BallSettles, None),
        types::FloorResponseKind::SpringHop => (FloorKindName::SpringHop, None),
        types::FloorResponseKind::Rebound(b) => (FloorKindName::Rebound, Some(bounces(b))),
        types::FloorResponseKind::ChangingBodyStops => (FloorKindName::ChangingBodyStops, None),
        types::FloorResponseKind::TurningStops => (FloorKindName::TurningStops, None),
        types::FloorResponseKind::GroundedBallStops => (FloorKindName::GroundedBallStops, None),
    };
    format!("{kind:?} {count:?} {}", speed_y(r.speed.0).show())
}

/// Independent expectation from `TouchdownRequests`' library/allowance prose, NOT the
/// production request constructor or any production constants. Compare all three fields.
fn expected_sound(identity: types::SoundIdentity) -> types::SoundRequest {
    use types::{QueueAllowance, SoundIdentity, SoundLibrary, SoundRequest};
    match identity {
        SoundIdentity::SpinEnded => SoundRequest {
            identity: SoundIdentity::SpinEnded,
            library: SoundLibrary::Samus,
            queue_allowance: QueueAllowance(6),
        },
        SoundIdentity::ScrewAttackEnded => SoundRequest {
            identity: SoundIdentity::ScrewAttackEnded,
            library: SoundLibrary::Samus,
            queue_allowance: QueueAllowance(6),
        },
        SoundIdentity::SamusLandedOrWallJumped => SoundRequest {
            identity: SoundIdentity::SamusLandedOrWallJumped,
            library: SoundLibrary::Library3,
            queue_allowance: QueueAllowance(6),
        },
        SoundIdentity::SamusLandedHard => SoundRequest {
            identity: SoundIdentity::SamusLandedHard,
            library: SoundLibrary::Library3,
            queue_allowance: QueueAllowance(6),
        },
    }
}

/// The touchdown's outputs: the floor response, its sound requests (identity, library and
/// allowance) and its graphics opportunity.
fn compared_new_outputs(after: &After, outcome: &Outcome) -> Vec<Compared> {
    vec![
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
            after.touchdown_graphics.map(|b| b.to_string()),
            outcome.touchdown_graphics.to_string(),
        ),
    ]
}

/// A reached cell: its top-left corner, and the way.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TouchTable {
    /// Its top-left corner.
    cell: [u16; 2],
    /// The way it was reached.
    way: WayName,
}

/// A complete signed distance map: no missing direction or unknown key is accepted.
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

/// One isolated lifetime/selection case; collision is checked by full movement vectors.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DistanceHistory {
    id: String,
    source: String,
    entries: Vec<String>,
    before: DistanceMap,
    refresh: bool,
    travels: Vec<MeasuredTravel>,
    after: DistanceMap,
}

/// A measured travel, already excluding independent collision snapping.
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

// ---- Quantities, as the vectors write them.

/// A `P.S` quantity, "PPPP.SSSS" in hex.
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

/// Gravity vectors supply both unsigned and signed parameter notation.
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

/// A signed `P.S` quantity: "+" or "-", then its size; rightward or downward positive.
#[derive(Deserialize, Clone, Copy)]
#[serde(try_from = "String")]
struct Signed {
    /// Leftward or upward.
    negative: bool,
    /// The size.
    size: Fixed,
}

/// No speed.
const STILL: Signed = Signed {
    negative: false,
    size: ZERO,
};

impl TryFrom<String> for Signed {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let (negative, size) = match text.split_at_checked(1) {
            Some(("+", size)) => (false, size),
            Some(("-", size)) => (true, size),
            _ => return Err(format!("{text:?} has no sign")),
        };
        let size = Quantity::try_from(size.to_owned())?.0;
        Ok(Self { negative, size })
    }
}

impl Signed {
    /// The quantity, in two's complement.
    fn value(self) -> Fixed {
        if self.negative { -self.size } else { self.size }
    }

    /// As the vectors write it, 0 with a "+".
    fn show(self) -> String {
        let sign = if self.negative && self.size != ZERO {
            '-'
        } else {
            '+'
        };
        format!("{sign}{}", show(self.size))
    }
}

/// The publication expectation: all named directions unchanged, or explicit no publication.
#[derive(Deserialize)]
#[serde(try_from = "String")]
struct PendingAim(Option<samus_movement::FiringDirection>);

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

/// Caller-held checkpoint, also used to read the vector's direction names strictly.
#[derive(serde::Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct AimCheckpoint {
    aim: Option<samus_movement::FiringDirection>,
}

fn show_aim(aim: Option<samus_movement::FiringDirection>) -> String {
    aim.map_or_else(|| "None".to_owned(), |aim| format!("{aim:?}"))
}

/// The y a placement put her at, or "none".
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

/// A sloped floor's walk factor, "P.SS" in hex: a pixel and 1/256ths.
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

// ---- Names, as the vectors give them, and the model's values they stand for.

/// §2 body.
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

/// §2 action; a turn and what she landed from come apart.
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
    /// The action, `Turning` with `turn` and `Landing` from `landed_from`.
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

/// §2 facing.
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

/// A side: the way a hit pushes her (spec §12).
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

/// The push under way (spec §12), the file's `none` for no push under way.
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

/// Her horizontal motion's memory (spec §1.2): it follows the pad, carries on along her facing,
/// or carries on against it, a skid.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum MotionName {
    Follows,
    CarriesOn,
    Skids,
}

impl MotionName {
    /// The way her speed points as she remembers it, and whether it carries on, facing `ahead`.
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

    /// The name of her run's memory, facing `ahead`.
    fn of(run: &Run, ahead: Side) -> Self {
        match (run.carry, run.way == ahead) {
            (Carry::FollowsPad, _) => Self::Follows,
            (Carry::CarriesOn, true) => Self::CarriesOn,
            (Carry::CarriesOn, false) => Self::Skids,
        }
    }
}

/// §2 aim, `Forward` by default.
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

/// §2 gun, `Stowed` by default.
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

/// §2 turn, `Ground` by default.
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

/// §2 landed from.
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

/// §2 legs, `Together` by default.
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

/// A button of the pad.
#[derive(Deserialize, Clone, Copy)]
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

/// An item switched on, named as progress names its `Item`s.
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

/// The checked frame's parity, `Even` by default.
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

/// `WordwiseTopSpeed`'s switch.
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

/// The kinds of cell of spec `OtherBlockKinds`.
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
    /// `OtherBlockKinds`: how the kind meets her motion: as solid, as air, as it answers, or as
    /// the cell a stand-in `names`.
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

/// The world's answer for a cell that answers, `Solid` by default, or every touch of it refused
/// (spec `TheRoomRefuses`).
#[derive(Deserialize, Clone, Copy, Default, PartialEq, Eq)]
enum AnswerName {
    #[default]
    Solid,
    Air,
    Refused,
}

/// The kind of end her animation reaches (the header's `animation_ends`).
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

/// What a pose step's moves met.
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
    /// What her moves met, and the end her animation reaches.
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

/// The way a cell is reached.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum WayName {
    Down,
    Left,
    Look,
    Right,
    Up,
}

impl WayName {
    /// The name of the model's way.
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

/// The way a span steps.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum SpanWayName {
    Down,
    Left,
    Right,
}

impl SpanWayName {
    /// The name of the model's way.
    const fn of(way: SpanWay) -> Self {
        match way {
            SpanWay::Down => Self::Down,
            SpanWay::Left => Self::Left,
            SpanWay::Right => Self::Right,
        }
    }
}

/// The near-wall test's outcome.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum WallTestName {
    Kicked,
    Neither,
    Readied,
}

impl WallTestName {
    /// The name of the model's outcome.
    const fn of(test: WallTest) -> Self {
        match test {
            WallTest::Kicked => Self::Kicked,
            WallTest::Neither => Self::Neither,
            WallTest::Readied => Self::Readied,
        }
    }
}

// ---- The model's values, from the shape.

/// The buttons a list names.
fn buttons(names: &[ButtonName]) -> Buttons {
    names
        .iter()
        .fold(Buttons::default(), |pad, b| Buttons(pad.0 | b.model().0))
}

/// A pair of pixels, `[x, y]`, as the model's pixels.
const fn px_pair([x, y]: [u16; 2]) -> Pair<Px> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

/// A pose with her body's size there, as a vector gives one.
type SizedPose = (Pose, Radius);

impl PoseTable {
    /// The pose (spec §2): `turn` for `Turning` alone, `landed_from` for `Landing` alone.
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

    /// The pose with her body's size there, which every pose of a vector gives.
    fn sized(&self) -> SizedPose {
        let radius = self.radius.expect("a vector's pose gives its radius");
        (self.pose(), px_pair(radius))
    }
}

/// The vectors' stand-in room: a floor from `floor_top` down, a wall from `wall_right`
/// rightward, a ceiling above `ceiling_bottom`, single blocks at cells (sloped, solid,
/// stepped or another kind), solid enemies, air elsewhere; and the cells and touches it
/// refuses (spec `TheRoomRefuses`).
struct Room {
    floor_top: Option<u32>,
    wall_right: Option<u32>,
    ceiling_bottom: Option<u32>,
    blocks: Vec<((u16, u16), Block)>,
    /// The cells whose reaction lets her through this frame.
    through: Vec<(u16, u16)>,
    /// The cells it refuses, for the reason `Outside`.
    refused: Vec<(u16, u16)>,
    /// The cells whose every touch it refuses, for the reason `Unanswered`.
    unanswered: Vec<(u16, u16)>,
    enemies: Vec<Hitbox>,
}

/// The stand-in room's reasons for a refusal, as the header names them: the room's own, which a
/// refused frame hands back as they are.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum Refusal {
    /// A cell outside the room, as world-blocks reports one.
    Outside,
    /// A touch whose answer no part of the room gives.
    Unanswered,
}

impl Room {
    /// What her motion meets at `cell`, or its refusal.
    fn answer(&self, cell: GridCell) -> Result<Block, Refusal> {
        let (column, row) = (cell.x(), cell.y());
        if self.refused.contains(&(column, row)) {
            return Err(Refusal::Outside);
        }
        if let Some(&(_, block)) = self.blocks.iter().find(|(at, _)| *at == (column, row)) {
            return Ok(block);
        }
        let from = |cell: u16, face: Option<u32>| {
            face.is_some_and(|face| u32::from(cell).wrapping_mul(16) >= face)
        };
        let above = |cell: u16, face: Option<u32>| {
            face.is_some_and(|face| u32::from(cell).wrapping_add(1).wrapping_mul(16) <= face)
        };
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

    /// The header: the cells of a span at (x, y + 16k) for "Down" and (x ± 16k, y) for "Right"
    /// and "Left", k from 0, in px mod 65,536.
    fn span(&self, span: Span) -> impl FnMut() -> Result<Block, Refusal> {
        let step = match span.way {
            SpanWay::Down => Pair {
                x: Wrapping(0),
                y: Wrapping(16),
            },
            SpanWay::Left => Pair {
                x: Wrapping(0_u16) - Wrapping(16),
                y: Wrapping(0),
            },
            SpanWay::Right => Pair {
                x: Wrapping(16),
                y: Wrapping(0),
            },
        };
        let first = span.first;
        let mut at: Pair<Px> = px_pair([first.x() << 4, first.y() << 4]);
        move || {
            let cell = GridCell::holding(at);
            at = Pair {
                x: at.x + step.x,
                y: at.y + step.y,
            };
            self.answer(cell)
        }
    }
    fn lets_through(&self, cell: Cell, _: Way) -> Result<bool, Refusal> {
        if self.unanswered.contains(&(cell.x, cell.y)) {
            return Err(Refusal::Unanswered);
        }
        Ok(self.through.contains(&(cell.x, cell.y)))
    }
    fn solid_enemies(&self) -> &[Hitbox] {
        &self.enemies
    }
}

/// The cell whose top-left corner is `[x, y]`.
const fn corner([x, y]: [u16; 2]) -> (u16, u16) {
    (x / 16, y / 16)
}

/// A sloped block: its corner and its surface at its 16 columns; 16 is an empty column (the
/// surface just past the far edge), 17 a column far past (spec `SlopesCarry`). The model holds
/// a surface as its depth from the block's open side (spec `SlopesCarry`): a floor's top row as
/// it is, a ceiling's bottom row counted up from the block's bottom row (15 less it), 16 and 17
/// the same for both. The walk factor is 1.00 by default.
fn slope(table: &SlopeTable, faces: SlopeFaces) -> ((u16, u16), Block) {
    let depth = table.surface.map(|n| {
        assert!(n <= 17, "surface row {n}");
        Wrapping(if faces == SlopeFaces::Ceiling && n <= 15 {
            15_u16.saturating_sub(n)
        } else {
            n
        })
    });
    let factor = types::SlopeFactor(table.factor.as_ref().map_or(0x100, |f| {
        u16::try_from(f.0.0).expect("dimensionless factor")
    }));
    (
        corner(table.block),
        Block::Slope(Slope {
            faces,
            depth,
            factor,
        }),
    )
}

/// A stepped block: its corner and its quarters, upper row then lower.
fn stepped(table: &SteppedTable) -> ((u16, u16), Block) {
    (
        corner(table.block),
        Block::Stepped(table.quarters.map(|row| row.0)),
    )
}

/// The world's room: the other kinds of cell, the sloped, solid and stepped blocks, the solid
/// enemy, and the faces of the floor, the wall and the ceiling.
fn room(world: &WorldTable) -> Room {
    let cells = world.cells.iter().map(|c| {
        let names = c.names.map(|n| GridCell::holding(px_pair(n)));
        (corner(c.block), c.kind.model(names))
    });
    let floors: Vec<&SlopeTable> = match &world.slope_floor {
        Some(OneOrMore::One(one)) => vec![one],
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

/// Samus at a vector's start (spec §1.2) in `pose`: her motion follows the pad unless she is
/// skidding, and she remembers no spin and no seat. In a jump (its
/// take-off included), a spin, a fall or a wall jump (a turn in a jump or a fall included) she
/// is in the air: an upward speed there is a rise, and a vertical speed of 0 means she has just
/// started to fall. In any other pose she is on the ground, keeping any vertical speed she has,
/// an upward one a rise she keeps (`FollowingTheGround`, `RisingAndFalling`), or, where
/// `before.falling` says so, falling at 0 there. Jump held through and dashing are as `before`
/// gives them: a count of 0, nothing the frame before and not dashing where it doesn't, so a
/// dash she starts with and not dashing is one she is to lose (spec `Dash`).
fn start(before: &Before, pose: Pose) -> Samus {
    // A missing quantity is 0.
    let (speed_x, speed_y) = (
        before.speed_x.unwrap_or(STILL),
        before.speed_y.unwrap_or(STILL),
    );
    let dash = before.dash.map_or(ZERO, |d| d.0);
    let [x, y] = before.position;
    let bounces = model_bounces(before.bounces);
    let facing = Side::of(pose.facing);
    let knockback = before
        .knockback
        .map_or(Knockback::spent(Side::Right), |k| Knockback {
            time_left: k.time.0,
            side: k.side.model(),
            push: k.push.model(),
        });
    let pushed = pushes(pose, knockback);
    if let Some(points) = pushed.filter(|_| speed_x.size != ZERO) {
        assert_eq!(
            speed_x.negative,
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
            } else if speed_x.negative {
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
    // `Recoiling` is read as a grounded pose (spec §1.2: every pose the spec doesn't name as
    // airborne), yet when a push lifts her in it she is rising.
    let phase = if speed_y.negative && (airborne || pose.action == Action::Recoiling) {
        Phase::Rising
    } else if before.no_vertical_motion {
        Phase::Ground
    } else if airborne {
        Phase::Falling
    } else if before.falling {
        Phase::GroundFalling
    } else {
        Phase::Ground
    };
    let jump_held = JumpHeld {
        frames: Wrapping(before.jump_held),
        before: if before.landed_or_ended {
            FrameBefore::LandedOrEnded
        } else {
            FrameBefore::Other
        },
    };
    Samus {
        position: Position { x: x.0, y: y.0 },
        run: Run {
            speed: speed_x.size,
            way,
            carry,
            dash,
            dashing: if before.dashing {
                Dashing::On
            } else {
                Dashing::Off
            },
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

/// Spec §12, her poses in a push: the side her horizontal speed points to in `pose`, where a push
/// decides it: the knockback's side in `Recoiling`, backward in `Leaping`; elsewhere none, as §1
/// says.
fn pushes(pose: Pose, knockback: Knockback) -> Option<Side> {
    if pose.action == Action::Recoiling {
        Some(knockback.side)
    } else if pose.action == Action::Leaping {
        Some(Side::of(pose.facing.back()))
    } else {
        None
    }
}

/// One of a vector's frames: the pose it starts in and her body's size there, the buttons
/// held and those just pressed, whether her pose's animation ends on it, and whether the spin
/// has turned far.
#[derive(Clone, Copy)]
struct Step {
    /// The pose at the frame's start.
    pose: Pose,
    /// Her body's size there.
    radius: Radius,
    /// The buttons held.
    pad: Buttons,
    /// The buttons just pressed.
    pressed: Buttons,
    /// `AnimationEnds`: the frame's own `animation_ends` (default none), never inferred.
    animation_ends: Option<ClipEnd>,
    /// `WallJump`: the frame's own `spin_turned_far` (default false), given as `animation_ends`.
    spin_turned_far: bool,
    /// §12: the frame's hit, which the frame's second step reads.
    hit: Option<Hit>,
}

/// One frame of a vector or its lead-in. The buttons just pressed are `pressed`, and jump as
/// `jump_pressed` says.
fn step_of(f: &FrameTable) -> Step {
    let (pose, radius) = f.pose.sized();
    let jump = if f.jump_pressed {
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

/// The frame parity a vector's first frame has: the lead-in's frames alternate back from
/// the checked frame's.
const fn first_parity(checked: Parity, frames: usize) -> Parity {
    if frames % 2 == 1 {
        checked
    } else {
        other(checked)
    }
}

/// The other parity.
const fn other(p: Parity) -> Parity {
    match p {
        Parity::Even => Parity::Odd,
        Parity::Odd => Parity::Even,
    }
}

/// A pose's body size in a frame (spec §1.3, the game's data): for the pose the frame starts in,
/// the size its start gives, the body the frame's moves use; for another, the frame's own end
/// where it names that pose, else any the vector gives. A record's body can lag its pose, so the
/// same pose may come with two sizes, one at a frame's end and one at the next frame's start.
/// A push's poses, `Recoiling` and `Leaping`, are content like every pose's (spec §1.3, §12).
/// None where the vector gives no body for the pose.
fn body_size(p: Pose, step: Step, end: Option<SizedPose>, known: &[SizedPose]) -> Option<Radius> {
    (step.pose == p)
        .then_some((step.pose, step.radius))
        .or_else(|| end.filter(|e| e.0 == p))
        .or_else(|| known.iter().find(|k| k.0 == p).copied())
        .map(|k| k.1)
}

/// The pose a vector's checked frame ends in, with her body there, as `after.pose` gives it: that
/// radius is the pose's body, a push's start's `Recoiling` included, the chosen pose's own as pose
/// fit takes it.
fn ending(vector: &Vector) -> Option<SizedPose> {
    vector.after.pose.as_ref().map(PoseTable::sized)
}

fn applied_rules(vector: &Vector) -> Rules {
    vector
        .rules
        .as_ref()
        .map_or_else(Rules::default, |r| r.applied(Rules::default()))
}

/// Runs one vector; returns its mismatches.
fn run(vector: &Vector) -> Vec<String> {
    let name = format!("{} ({})", vector.id, vector.source);
    let rules = applied_rules(vector);
    let items: Set<Item> = vector.items.iter().map(|i| (i.model(), true)).collect();
    let room = room(&vector.world);
    let checked = vector.checked();
    let frames: Vec<Step> = vector
        .lead_in
        .iter()
        .chain([&checked])
        .map(step_of)
        .collect();
    let mut samus = start(&vector.before, frames[0].pose);
    // The pose each frame ends in, where the vector says it: the next frame's pose, and the
    // checked frame's next_pose. Every pose the vector gives a body size for: each frame's
    // start, the checked frame's next_pose, and the pose it ends in.
    let last_next = vector.next_pose.as_ref().map(PoseTable::sized);
    let after_pose = vector.after.pose.as_ref().map(PoseTable::sized);
    let ends: Vec<Option<SizedPose>> = frames
        .iter()
        .skip(1)
        .map(|f| Some((f.pose, f.radius)))
        .chain([last_next])
        .collect();
    let mut known: Vec<SizedPose> = frames.iter().map(|f| (f.pose, f.radius)).collect();
    known.extend(last_next);
    known.extend(ending(vector));
    let mut parity = first_parity(vector.frame.model(), frames.len());
    let mut misses = Vec::new();
    let mut outcome = None;
    let mut refusal = None;
    for (n, (&step, &end)) in frames.iter().zip(&ends).enumerate() {
        let last = n.wrapping_add(1) == frames.len();
        // The poses whose body the frame reads and the vector doesn't give: the vector is
        // refused.
        let ungiven: RefCell<Vec<Pose>> = RefCell::new(Vec::new());
        let body = |p: Pose| {
            body_size(p, step, end, &known).unwrap_or_else(|| {
                ungiven.borrow_mut().push(p);
                step.radius
            })
        };
        let content = if last { &checked } else { &vector.lead_in[n] };
        let cannon_heading = |p: Pose| {
            if p == step.pose {
                content.previous_cannon_heading
            } else {
                end.filter(|e| e.0 == p).and(content.cannon_heading)
            }
        };
        let frame = Frame {
            view_left: Wrapping(0),
            getaway_slowdown: samus_movement::Slowdown::NONE,
            getaway_carry: ZERO,
            sprite_before_movement: vector
                .sprite_before_movement
                .unwrap_or(types::Sprite::Plain),
            cinematic_active: vector.cinematic_active,
            pad: step.pad,
            pressed: step.pressed,
            items,
            spin_turned_far: step.spin_turned_far,
            elevator_moving: vector.world.elevator_moving,
            parity,
            animation_ends: step.animation_ends,
            body: &body,
            cannon_heading: &cannon_heading,
        };
        parity = other(parity);
        // The frame's two steps: her moves, then her reaction to the frame's hit.
        let stepped = samus
            .moves(&frame, &room, &rules)
            .and_then(|moves| samus.react(moves, step.hit).map_err(Unmoved::Refused));
        if let Some(p) = ungiven.borrow().first() {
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
        // The first pose that differs; the later ones follow from it. The checked frame's
        // after.pose, where given, is the pose it ends in instead of next_pose; a refused frame
        // ends in the pose it started in.
        let expected = end
            .map(|e| e.0)
            .filter(|_| !(last && (after_pose.is_some() || refusal.is_some())));
        if misses.is_empty() && expected.is_some_and(|e| e != samus.pose) {
            misses.push(format!(
                "{name}: frame {n} ends in pose {:?}, expected {expected:?}",
                samus.pose
            ));
        }
    }
    let played = refusal
        .as_ref()
        .map_or_else(|| Ok(outcome.as_ref().expect("a checked frame")), Err);
    misses.extend(mismatches(&name, &vector.after, &samus, played));
    misses
}

/// The checked frame's mismatches: her State, and the frame's outputs where it was played
/// (`played` its outcome) or the refusal where it was refused. A refused frame reports no
/// outputs, and its vector gives her State as the frame starts it.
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
        played.map_or_else(show_refused, |_| "none".to_owned()),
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

/// Runs one pose step through the chart (`Moment::next_pose`); returns its mismatch. The chart
/// reads no body, so a pose step's poses give none: one that gives a radius is refused, as a
/// body its frame never reads.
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
    let jump = if step.jump_pressed {
        button::JUMP
    } else {
        Buttons::default()
    };
    let pressed = Buttons(buttons(&step.pressed).0 | jump.0);
    let (met, animation_ends) = step.met.model();
    let items: Set<Item> = step.items.iter().map(|i| (i.model(), true)).collect();
    // A step has no lead-in, so nothing makes jump held through a press.
    let moment = Moment {
        pad: held,
        pressed,
        items,
        animation_ends,
        speed: step.speed_x.unwrap_or(STILL).size,
        airborne: step.in_the_air(met),
        met,
    };
    let chosen = moment.next_pose(start);
    let expected = Ok(step.after.pose.pose());
    (chosen != expected).then(|| {
        format!(
            "{id} ({}): pose expected {expected:?}, actual {chosen:?}",
            step.source
        )
    })
}

/// A cell as the vectors write it, `[x, y]`, its top-left corner in px.
fn show_cell(cell: Cell) -> String {
    format!("[{}, {}]", u32::from(cell.x) * 16, u32::from(cell.y) * 16)
}

/// A reached cell as the vectors write it.
fn show_touch(touch: Touch) -> String {
    format!("{} {:?}", show_cell(touch.cell), WayName::of(touch.way))
}

/// A list as the vectors' cells are compared, each item written by `show`.
fn listed<T>(items: &[T], show: impl Fn(&T) -> String) -> String {
    items.iter().map(show).collect::<Vec<_>>().join("; ")
}

/// A `P.S` quantity as the vectors write it.
fn show(f: Fixed) -> String {
    format!("{:04X}.{:04X}", f.pixel(), f.sub())
}

/// Where a placement put her, as the vectors write it.
fn show_placed(placed: Option<Fixed>) -> String {
    placed.map_or_else(|| "none".to_owned(), show)
}

/// Her horizontal speed as the player reads it, rightward positive: the way her pose points it in
/// a push (spec §12), else the way it points (§1).
fn speed_x(samus: &Samus) -> Signed {
    let way = pushes(samus.pose, samus.knockback).unwrap_or(samus.run.way);
    Signed {
        negative: way == Side::Left,
        size: samus.run.speed,
    }
}

/// A vertical speed as the player reads it, downward positive.
fn speed_y(speed: Fixed) -> Signed {
    Signed {
        negative: speed.negative(),
        size: speed.size(),
    }
}

/// The ball's bounces as the vectors count them.
const fn bounces(b: Bounces) -> u8 {
    match b {
        Bounces::None => 0,
        Bounces::Once => 1,
        Bounces::Twice => 2,
    }
}

/// One field a vector can compare: its name, the expected value where the vector gives it, and
/// the actual one, as text.
type Compared = (&'static str, Option<String>, String);

/// Her State as a vector expects it, each part only where the vector gives it: what a frame
/// vector's `after` compares of her, and what a creation's or a stand's State gives, every part.
#[derive(Default)]
struct ExpectedState {
    x: Option<Quantity>,
    y: Option<Quantity>,
    pose: Option<Pose>,
    speed_x: Option<Signed>,
    dash: Option<Quantity>,
    speed_y: Option<Signed>,
    bounces: Option<u8>,
    dashing: Option<bool>,
    falling: Option<bool>,
    motion: Option<MotionName>,
    seated: Option<bool>,
    jump_held: Option<u16>,
    landed_or_ended: Option<bool>,
    knockback_time: Option<PushTime>,
    knockback_side: Option<SideName>,
    knockback_push: Option<PushName>,
    getaway: Option<GetawaySide>,
    release_speed: Option<Placed>,
    latest_choice: Option<Pose>,
    choice_before: Option<EarlierChoice>,
}

/// One part of her State: its name, the value expected where given, and hers, as text.
fn part<T>(
    name: &'static str,
    expected: Option<T>,
    actual: T,
    show: impl Fn(T) -> String,
) -> Compared {
    (name, expected.map(&show), show(actual))
}

/// Every part of her State a vector can compare, each listed once: where she is, her pose and
/// her motion (`her_motion`), then what she remembers (`her_memory`). The radius a pose gives is
/// that pose's body (spec §1.3), data the frames read, not a part of her State.
fn state_fields(e: &ExpectedState, samus: &Samus) -> Vec<Compared> {
    let mut fields = her_motion(e, samus);
    fields.extend(her_memory(e, samus));
    fields
}

/// Where she is, her pose, her speeds and dash, her bounces, and whether she is dashing,
/// falling at 0 (spec §1.2) or seated, and her horizontal motion's memory.
fn her_motion(e: &ExpectedState, samus: &Samus) -> Vec<Compared> {
    let falling = samus.vertical.speed == ZERO
        && matches!(samus.vertical.phase, Phase::Falling | Phase::GroundFalling);
    let motion = MotionName::of(&samus.run, Side::of(samus.pose.facing));
    let debug = |v: &dyn core::fmt::Debug| format!("{v:?}");
    let text = |b: bool| b.to_string();
    vec![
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
        part("dashing", e.dashing, samus.run.dashing == Dashing::On, text),
        part("falling", e.falling, falling, text),
        part("motion", e.motion, motion, |m| debug(&m)),
        part("seated", e.seated, samus.seat == Seat::Seated, text),
    ]
}

/// What she remembers: jump held through's two parts, the knockback, the flyby shove and its
/// saved release speed, and her latest two pose choices.
fn her_memory(e: &ExpectedState, samus: &Samus) -> Vec<Compared> {
    let debug = |v: &dyn core::fmt::Debug| format!("{v:?}");
    let k = samus.knockback;
    vec![
        part("jump_held", e.jump_held, samus.jump_held.frames.0, |n| {
            n.to_string()
        }),
        part(
            "landed_or_ended",
            e.landed_or_ended,
            samus.jump_held.before == FrameBefore::LandedOrEnded,
            |b| b.to_string(),
        ),
        part(
            "knockback.time",
            e.knockback_time.map(|t| t.0),
            k.time_left,
            |t| t.frames().to_string(),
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
    ]
}

/// The frame's outputs.
fn outputs(after: &After, outcome: &Outcome) -> Vec<Compared> {
    let cell = |[x, y]: &[u16; 2]| format!("[{x}, {y}]");
    let touch = |t: &TouchTable| format!("{} {:?}", cell(&t.cell), t.way);
    let moved_to = outcome.position_after_moves;
    vec![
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
            after.rising.map(|b| b.to_string()),
            outcome.rising.to_string(),
        ),
        (
            "skidding",
            after.skidding.map(|b| b.to_string()),
            outcome.skidding.to_string(),
        ),
        (
            "reached",
            after.reached.as_ref().map(|r| listed(r, touch)),
            listed(&outcome.reached, |t| show_touch(*t)),
        ),
        (
            "inside",
            after.inside.as_ref().map(|i| listed(i, cell)),
            listed(&outcome.inside, |c| show_cell(*c)),
        ),
        (
            "wall_test",
            after.wall_test.map(|w| format!("{w:?}")),
            format!("{:?}", WallTestName::of(outcome.wall_test)),
        ),
    ]
}

/// The frame's outputs for her animation (spec §1.4).
fn for_her_animation(after: &After, outcome: &Outcome) -> Vec<Compared> {
    let flag = |name, expected: Option<bool>, actual: bool| {
        (name, expected.map(|b| b.to_string()), actual.to_string())
    };
    vec![
        flag(
            "dashing_after_moves",
            after.dashing_after_moves,
            outcome.dashing_after_moves == Dashing::On,
        ),
        flag("dash_began", after.dash_began, outcome.dash_began),
        flag("dash_lost", after.dash_lost, outcome.dash_lost),
        flag("handed_over", after.handed_over, outcome.handed_over),
        flag("heading_down", after.heading_down, outcome.heading_down),
        (
            "speed_y_after_moves",
            after.speed_y_after_moves.map(Signed::show),
            speed_y(outcome.vertical_speed_after_moves).show(),
        ),
    ]
}

/// Every output of the frame a vector's `after` can compare.
fn frame_outputs(after: &After, outcome: &Outcome) -> Vec<Compared> {
    let mut fields = vec![(
        "pending_aim",
        after.pending_aim.as_ref().map(|aim| show_aim(aim.0)),
        show_aim(outcome.pending_aim),
    )];
    fields.extend(compared_new_outputs(after, outcome));
    fields.extend(outputs(after, outcome));
    fields.extend(for_her_animation(after, outcome));
    fields.extend(compared_travels(
        after.travelled.as_ref(),
        &outcome.travelled,
    ));
    fields
}

/// Compare each named distance, using signed magnitude only for displaying vector notation.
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
        if history.refresh {
            memory.refresh();
        }
        for travel in &history.travels {
            memory.record(
                travel.kind.model(),
                travel.direction.model(),
                TravelDistance(travel.accepted.value()),
            );
        }
        for (field, expected, actual) in compared_travels(Some(&history.after), &memory.travels) {
            if expected.as_ref() != Some(&actual) {
                misses.push(format!(
                    "{} ({}): {field} expected {expected:?}, actual {actual}",
                    history.id, history.source
                ));
            }
        }
    }
    assert!(
        misses.is_empty(),
        "{} of {} histories fail:\n{}",
        misses.len(),
        histories.len(),
        misses.join("\n")
    );
}

/// Spec: `Jumping`. Each cut of a passage through the draw-only operation alone: a cut with a
/// draw counts jump against the previous draw's, whatever the controller's poll pressed, and a
/// cut without one leaves the history as it is.
#[test]
fn every_jump_history() {
    let histories = file().jump_history;
    assert!(!histories.is_empty(), "no jump histories");
    let mut misses = Vec::new();
    for history in &histories {
        let mut memory = history.before.model();
        if history.input.drawn {
            memory.draw(jump_button(history.input.held));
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

/// The vector file, read into its shape: a key or a name the shape doesn't know fails here.
fn file() -> VectorFile {
    toml::from_str(&vector_file::read("samus-movement").unwrap())
        .unwrap_or_else(|error| panic!("vector file: {} at {:?}", error.message(), error.span()))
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

/// The header allows only "#" and "." in a stepped block's quarters, two to a row: the reader
/// refuses any other.
#[test]
fn stepped_quarters_are_hash_or_dot() {
    let read = |text: &str| QuarterRow::try_from(text.to_owned());
    assert_eq!(read("#."), Ok(QuarterRow([true, false])));
    assert_eq!(read(".#"), Ok(QuarterRow([false, true])));
    for refused in ["#x", "# ", "X.", "o#", "##.", "#", ""] {
        assert!(read(refused).is_err(), "{refused:?} read as quarters");
    }
}

/// C-wall as the file gives it, but for its `next_pose` line and its `after`.
const C_WALL_UNTIL_NEXT_POSE: &str = r#"
id = "C-wall"
source = "constructed"
entries = ["WallsAndCeilings"]
world = { floor_top = 288, wall_right = 256 }
before = { position = ["00FA.0000", "010B.FFFF"], speed_x = "+0002.0000" }
pose = { body = "Upright", action = "Running", facing = "Right", radius = [5, 21] }
pad = ["right"]
jump_pressed = false
"#;

/// Every `rules` key the header defines, with the game's value it gives, and another value.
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

/// The vector test applies each `rules` key to the one set of rules the model reads: at the
/// game's value the header gives, every key leaves the default rules as they are, and each key
/// at another value changes them.
#[test]
fn every_rules_key_is_applied() {
    let game = Rules::default();
    let read = |text: &str| -> Rules {
        let table: RulesTable = toml::from_str(text).expect("the rules read");
        table.applied(Rules::default())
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

/// A vector whose frame reads a body it doesn't give is refused: C-wall without its
/// `next_pose`, whose wall stop chooses `AgainstWall`, a pose pose fit reads the body of.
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

/// A vector that has every table the header gives, each with a mark `%n%` where a key may be
/// put in it: `rules`, `world` and each of its blocks, enemy and cells, `before`, a lead-in
/// frame and its pose, the checked pose, `next_pose`, `after`, a reached cell and `after.pose`.
const EVERY_TABLE: &str = r#"
id = "every-table"
source = "constructed"
entries = ["Landing"]
rules = { speed_cap = "Wordwise", dash_gain = "0000.1000", aim_step = "0001.0000", elevator_descent = "0001.0000", jump_speed = "0004.E000", ground_pull = "0001.0000", crouch_lowers = "0005.0000", gravity = "0000.1C00", wall_reach = "0008.0000", small_body = 8, bounce_threshold = 3, move_limit = 15, push_rise = "0005.0000", push_gain = "0001.8000", push_brake = "0000.8000", push_top = "0005.0000", leap_gain = "0000.C000", leap_top = "0005.0000"%0% }
items = ["MorphBall"]
world = { floor_top = 288, slope_floor = { block = [256, 272], surface = [16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16], factor = "1.00"%1% }, slope_ceiling = { block = [256, 0], surface = [17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17, 17]%2% }, stepped = { block = [0, 0], quarters = ["..", ".."]%3% }, enemy = { centre = [8, 8], radius = [1, 1]%4% }, cells = [{ block = [16, 0], kind = "Spikes"%5% }]%6% }
before = { position = ["0100.0000", "0100.0000"], speed_y = "+0000.0000", motion = "Follows", no_vertical_motion = false, knockback = { time = 0, side = "Right", push = "None"%16% }%7% }
lead_in = [
  { pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21]%8% }, pad = [], jump_pressed = false, hit = { side = "Left", time = 5%17% }%9% },
]
pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21]%10% }
next_pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21]%11% }
hit = { side = "Left", time = 5%18% }
pad = []
jump_pressed = false
after = { reached = [{ cell = [0, 0], way = "Down"%12% }], pose = { body = "Upright", action = "Still", facing = "Right"%13% }, travelled = { left = "+0000.0000", right = "+0000.0000", up = "+0000.0000", down = "+0000.0000"%15% }, knockback = { time = 4, side = "Left", push = "Up"%19% }, falling = false, motion = "Follows"%14% }
"#;

/// How many marks `EVERY_TABLE` has.
const TABLES: usize = 20;

/// A pose step whose own pose, `after` and `after.pose` each have a mark, as `EVERY_TABLE`'s.
const STEP_TABLES: &str = r#"
id = "every-table"
source = "constructed"
entries = ["PadChart"]
pose = { body = "Upright", action = "Still", facing = "Right"%0% }
pad = []
jump_pressed = false
met = "nothing"
after = { pose = { body = "Upright", action = "Still", facing = "Right"%1% }%2% }
"#;

/// How many marks `STEP_TABLES` has.
const STEP_MARKS: usize = 3;

/// `text`, whose marks are `%0%` to `%marks - 1%`, with an unknown key in the table of mark `n`
/// alone, or in none.
fn with_unknown_key_in(text: &str, marks: usize, n: Option<usize>) -> String {
    (0..marks).fold(text.to_owned(), |text, mark| {
        let key = if Some(mark) == n { ", bogus = 1" } else { "" };
        text.replace(&format!("%{mark}%"), key)
    })
}

/// Whether `text` reads as a `T`, and as no `T` with an unknown key in any one table it has,
/// nor with one of its own.
fn refuses_every_unknown_key<T: for<'de> Deserialize<'de>>(text: &str, marks: usize) -> bool {
    let known = with_unknown_key_in(text, marks, None);
    let mut unknown = (0..marks).map(|n| with_unknown_key_in(text, marks, Some(n)));
    toml::from_str::<T>(&known).is_ok()
        && unknown.all(|u| toml::from_str::<T>(&u).is_err())
        && toml::from_str::<T>(&format!("{known}bogus = 1\n")).is_err()
}

/// A key the shape doesn't know is refused in every table of a vector, the vector's own
/// included, in a pose step and its `after`, and in the file; a name it doesn't know is refused
/// for each kind of name a vector gives.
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
            "jump_pressed = false\nafter",
            "animation_ends = \"Ends\"\njump_pressed = false\nafter",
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

/// A refused vector with a mark in each table its refusal reads: a refused cell's answer, the
/// world, the span refused, the refusal and `after`, as `EVERY_TABLE`'s.
const REFUSED_SPAN_TABLES: &str = r#"
id = "refused-tables"
source = "constructed"
entries = ["TheRoomRefuses"]
world = { floor_top = 288, refused = [[256, 256]], cells = [{ block = [256, 240], kind = "ReactingBlock", answer = "Refused"%0% }]%1% }
before = { position = ["00FA.0000", "010B.FFFF"] }
pose = { body = "Upright", action = "Running", facing = "Right", radius = [5, 21] }
pad = []
jump_pressed = false
after = { refused = { span = { first = [16, 15], way = "Down", length = 3%2% }, cell = [16, 16], reason = "Outside"%3% }%4% }
"#;

/// A refused touch's vector, marked as `REFUSED_SPAN_TABLES`, the touch's table in place of
/// the span's.
const REFUSED_TOUCH_TABLES: &str = r#"
id = "refused-tables"
source = "constructed"
entries = ["TheRoomRefuses"]
world = { floor_top = 288, refused = [[256, 256]], cells = [{ block = [256, 240], kind = "ReactingBlock", answer = "Refused"%0% }]%1% }
before = { position = ["00FA.0000", "010B.FFFF"] }
pose = { body = "Upright", action = "Running", facing = "Right", radius = [5, 21] }
pad = []
jump_pressed = false
after = { refused = { touch = { cell = [16, 15], way = "Right"%2% }, reason = "Unanswered"%3% }%4% }
"#;

/// How many marks each refused vector has.
const REFUSED_MARKS: usize = 5;

/// Spec `TheRoomRefuses`: a key the refusals' tables don't know is refused in each, and so is a
/// name: a span's way other than "Down", "Left" or "Right", a reason the header doesn't give,
/// an answer other than "Solid", "Air" or "Refused", and a refusal giving both a span and a
/// touch.
#[test]
fn a_refusal_refuses_unknown_keys_and_names() {
    for tables in [REFUSED_SPAN_TABLES, REFUSED_TOUCH_TABLES] {
        assert!(refuses_every_unknown_key::<Vector>(tables, REFUSED_MARKS));
    }
    let span = with_unknown_key_in(REFUSED_SPAN_TABLES, REFUSED_MARKS, None);
    let touch = with_unknown_key_in(REFUSED_TOUCH_TABLES, REFUSED_MARKS, None);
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

/// A history with a mark in each nested table and an after.travelled-shaped map.
const HISTORY_TABLES: &str = r#"
id = "history-tables"
source = "constructed"
entries = ["TravelledDistances"]
refresh = false
before = { left = "-0000.4000", right = "+0003.E000", up = "-0002.8000", down = "+0001.2000"%0% }
travels = [{ kind = "Walk", direction = "Left", accepted = "-0000.8000"%1% }]
after = { left = "-0000.8000", right = "+0003.E000", up = "-0002.8000", down = "+0001.2000"%2% }
"#;

#[test]
fn distance_tables_refuse_unknown_or_missing_values() {
    assert!(refuses_every_unknown_key::<DistanceHistory>(
        HISTORY_TABLES,
        STEP_MARKS
    ));
    let known = with_unknown_key_in(HISTORY_TABLES, STEP_MARKS, None);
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

/// Every signed wrapping value is restorable, independently of its direction or a pose.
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

/// A pose step's frame reads no body, so a pose step that gives one is refused.
#[test]
fn a_pose_step_giving_a_body_is_refused() {
    let step: PoseStep = toml::from_str(
        r#"
id = "P21"
source = "r04:473"
entries = ["PadChart"]
pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21] }
pad = ["jump"]
jump_pressed = true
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

/// Spec: `TransitionFiringAim`. Every content direction passes through actual complete
/// movement, for both new-jump and old-moonwalk publications; caller memory round-trips too.
#[test]
fn every_firing_direction_is_published_and_checkpointed_unchanged() {
    use samus_movement::FiringDirection;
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
            vector.cannon_heading = (id == "C-aim-jump-press").then_some(direction);
            vector.previous_cannon_heading = (id != "C-aim-jump-press").then_some(direction);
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
        // No-publication cases run the complete controller with content available.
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

/// New vector inputs and expectations reject unknown directions rather than rounding them.
#[test]
fn firing_content_and_expectations_are_strict() {
    let known = with_unknown_key_in(EVERY_TABLE, TABLES, None);
    for field in ["cannon_heading", "previous_cannon_heading"] {
        assert!(toml::from_str::<Vector>(&format!("{known}{field} = \"Upward\"\n")).is_err());
    }
    assert!(PendingAim::try_from("Upward".to_owned()).is_err());
    assert!(PendingAim::try_from("none".to_owned()).is_err());
}

/// A complete ordinary call: input/body/room from content, persistent Samus restored,
/// output publications delivered separately. Mutating either transport field must mismatch
/// the independent spec expectations, not merely leave vector identities unchanged.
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
    let body = |pose| body_size(pose, step, end, &known).unwrap();
    let cannon = |_| None;
    let world = room(&vector.world);
    let mut samus = start(&vector.before, step.pose);
    let frame = Frame {
        view_left: Wrapping(0),
        getaway_slowdown: samus_movement::Slowdown::NONE,
        getaway_carry: ZERO,
        sprite_before_movement: types::Sprite::Plain,
        cinematic_active: false,
        pad: step.pad,
        pressed: step.pressed,
        items: Set::default(),
        spin_turned_far: step.spin_turned_far,
        elevator_moving: false,
        parity: Parity::Even,
        animation_ends: step.animation_ends,
        body: &body,
        cannon_heading: &cannon,
    };
    let rules = Rules::default();
    let moves = samus.moves(&frame, &world, &rules).unwrap();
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
                expected.as_ref().is_none_or(|expected| expected == actual)
            })
    };
    assert!(matches(&outcome));
    for index in 0..outcome.touchdown_requests.len() {
        let mut wrong_library = outcome.clone();
        wrong_library.touchdown_requests[index].library =
            match wrong_library.touchdown_requests[index].library {
                types::SoundLibrary::Samus => types::SoundLibrary::Library3,
                types::SoundLibrary::Library3 => types::SoundLibrary::Samus,
            };
        assert!(!matches(&wrong_library), "wrong library must fail");
        let mut wrong_allowance = outcome.clone();
        wrong_allowance.touchdown_requests[index].queue_allowance = types::QueueAllowance(1);
        assert!(!matches(&wrong_allowance), "wrong allowance must fail");
    }
    // Later consumer requests are appended verbatim, even when their identity repeats.
    let later_request = outcome.touchdown_requests[0];
    let mut transport = outcome.touchdown_requests.clone();
    transport.push(later_request);
    assert_eq!(transport[0], *transport.last().unwrap());
    assert_eq!(transport.len(), outcome.touchdown_requests.len() + 1);
    assert!(outcome.touchdown_graphics); // Appearance may still decline graphics.
    assert!(outcome.floor_response.is_some());
}

/// Spec: `PadChart`, `ShrinkingLowersHer`. Down pressed standing starts the crouch and its
/// look down lowers her 5 px, a placement; down held and not pressed keeps her standing,
/// unlowered and unplaced, her ground pull's cell alone reached. Both through the one step.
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
    ] {
        assert!(toml::from_str::<Vector>(&format!("{known}{field}\n")).is_err());
    }
}

/// A standing frame on the floor with nothing held: her situation's last row chooses the pose
/// she already has.
const STANDS_ON: &str = r#"
id = "choice-same-pose"
source = "constructed"
entries = ["WallJump"]
world = { floor_top = 288 }
before = { position = ["0100.0000", "010B.FFFF"] }
pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21] }
pad = []
jump_pressed = false
after = { pose = { body = "Upright", action = "Still", facing = "Right", radius = [5, 21] } }
"#;

/// A frame facing the screen on a moving elevator: the ride keeps her pose and chooses nothing.
const RIDES_ON: &str = r#"
id = "choice-none"
source = "constructed"
entries = ["WallJump"]
world = { floor_top = 288, elevator_moving = true }
before = { position = ["0100.0000", "010B.FFFF"] }
pose = { body = "Upright", action = "Still", facing = "Screen", radius = [5, 21] }
pad = []
jump_pressed = false
after = { pose = { body = "Upright", action = "Still", facing = "Screen", radius = [5, 21] } }
"#;

/// Spec: `WallJump`. The frame reports what its choice recorded in her choices: a frame whose
/// last row chooses the pose she already has records it anew, and her choices move on; the
/// elevator's ride, which keeps the same pose, chooses nothing, reports none and leaves her
/// choices as they were.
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
    entries: Vec<String>,
    #[serde(default)]
    request: bool,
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
    recoil: bool,
    choice: Option<DeferredChoice>,
    dash: Option<Quantity>,
    vertical_phase: Option<Phase>,
    blast_lift: Option<Side>,
    release_speed: Option<Quantity>,
}

/// The flyby shove (spec §13) in the file's words: idle, pending, or travelling left or right.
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
            action: if self.recoil {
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
                dash: self.dash.map_or(ZERO, |dash| dash.0),
                dashing: Dashing::Off,
            },
            vertical: Vertical {
                speed: if self.recoil { ZERO } else { self.down.0 },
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
        }
    }
}

impl GetawayVector {
    fn room(&self) -> Room {
        let mut world = room(&toml::from_str("").unwrap());
        for &(left, top, right, bottom, ref kind) in &self.solid {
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
        world
    }
}

fn getaway_travels(table: Option<[Signed; 4]>) -> DirectionalTravels {
    let mut travels = TravelledDistances::fresh().travels;
    if let Some(values) = table {
        for (direction, value) in [
            Direction::Left,
            Direction::Right,
            Direction::Up,
            Direction::Down,
        ]
        .into_iter()
        .zip(values)
        {
            travels[direction] = TravelDistance(value.value());
        }
    }
    travels
}

fn getaway_frame(body: &dyn Fn(Pose) -> Radius) -> Frame<'_> {
    Frame {
        view_left: Wrapping(0),
        getaway_slowdown: samus_movement::Slowdown::NONE,
        getaway_carry: ZERO,
        sprite_before_movement: types::Sprite::Plain,
        cinematic_active: false,
        pad: Buttons(0),
        pressed: Buttons(0),
        items: Set::default(),
        spin_turned_far: false,
        elevator_moving: false,
        parity: Parity::Even,
        animation_ends: None,
        body,
        cannon_heading: &|_| None,
    }
}

fn restored_samus(samus: &Samus) -> Samus {
    toml::from_str(&toml::to_string(samus).unwrap()).unwrap()
}

fn ordinary_cut(samus: &mut Samus, frame: &Frame<'_>, room: &Room) -> Outcome {
    let rules = Rules::default();
    let moves = samus.moves(frame, room, &rules).unwrap();
    samus.react(moves, None).unwrap()
}

fn check_getaway_successor(vector: &GetawayVector, after: &GetawaySuccessor, mut samus: Samus) {
    let name = &vector.id;
    let mut restored = restored_samus(&samus);
    let body = |_| px_pair([5, 21]);
    let frame = getaway_frame(&body);
    let room = vector.room();
    let outcome = ordinary_cut(&mut samus, &frame, &room);
    let resumed = ordinary_cut(&mut restored, &frame, &room);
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
        Some(samus_movement::FloorResponseKind::UprightTouchdown),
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

fn check_getaway_request(vector: &GetawayVector, frame: &Frame<'_>) {
    if let Some(attempt) = vector.attempted_x {
        // Remove the clipping actor to observe the original horizontal request.
        let mut room = vector.room();
        room.enemies.clear();
        let unclipped = ordinary_cut(&mut vector.before.samus(), frame, &room);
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
    if vector.request {
        // These witnesses start after the ordinary cut's moves and publication.
        samus.request_getaway();
    } else {
        let body = |pose| {
            assert_eq!(
                pose,
                vector.before.pose(),
                "{name}: only the start body applies"
            );
            px_pair([5, radius])
        };
        let frame = Frame {
            view_left: Wrapping(vector.view_left),
            getaway_slowdown: samus_movement::Slowdown::new(vector.slowdown).unwrap(),
            getaway_carry: vector.carry.map_or(ZERO, Signed::value),
            ..getaway_frame(&body)
        };
        let outcome = ordinary_cut(&mut samus, &frame, &vector.room());
        check_getaway_request(vector, &frame);
        assert_eq!(
            outcome.pose_change,
            (start == Getaway::Pending).then_some(samus.pose),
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
        after.dash.map_or(ZERO, |dash| dash.0),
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

/// Spec: `GetawayTravels`, `AfterThePush`. A large carry reaches the displacement limit,
/// then the actor clips it; neither changes the saved magnitude. A seated successor spends
/// the handoff but uses the ordinary 1 px pull.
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
    let body = |_| px_pair([5, 21]);
    let frame = getaway_frame(&body);
    let empty = room(&toml::from_str("").unwrap());
    let outcome = ordinary_cut(&mut seated, &frame, &empty);
    assert_eq!(
        outcome.travelled[Direction::Down],
        TravelDistance(Wrapping(0x0001_0000))
    );
    assert_eq!(seated.position.y, vector.after.y.0 + Wrapping(0x0001_0000));
    assert_eq!(seated.pose.action, Action::Falling);
    assert_eq!(seated.getaway_release_speed, None);
}

/// Spec: `GetawayTravels`. The chooser's leap is discarded, but a non-leap candidate
/// and its command go through the ordinary resolver after the shove moves.
#[test]
fn getaway_retains_non_leap_candidates_and_their_commands() {
    let vector = file()
        .getaway
        .into_iter()
        .find(|v| v.id == "Gm-damage-choice")
        .unwrap();
    let mut samus = vector.before.samus();
    let body = |_| px_pair([5, 21]);
    let frame = Frame {
        pad: Buttons(button::LEFT.0 | button::JUMP.0),
        ..getaway_frame(&body)
    };
    let world = vector.room();
    let before = samus.choices;
    let no_choice = ordinary_cut(&mut samus, &frame, &world);
    assert_eq!(no_choice.recorded_choice, None);
    assert_eq!(samus.choices, before);
    assert_eq!(samus.pose, before.latest);

    let rules = Rules::default();
    let mut moves = samus.moves(&frame, &world, &rules).unwrap();
    let candidate = Pose {
        action: Action::Falling,
        ..samus.pose
    };
    moves.supply_getaway_candidate(Some(samus_movement::Choice {
        effects: &[samus_movement::Effect::AlongHerFacing],
        ..samus_movement::Choice::instead(candidate)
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
    entries: Vec<String>,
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
    fn check(
        &self,
        mut start: Samus,
        turn: &HistoryTurn,
        frame: &Frame<'_>,
        world: &Room,
        name: &str,
    ) {
        assert_eq!(turn.turn, GetawayTurn::Ordinary, "{name}: comparison cut");
        assert!(
            start.getaway_release_speed.is_some(),
            "{name}: release handoff"
        );
        start.getaway_release_speed = None;
        let mut samus = start;
        let out = turn.play(&mut samus, frame, world);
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
    (speed.0 != ZERO).then_some(speed.0)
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
    fn candidate(&self) -> Option<samus_movement::Choice> {
        let pose = self.choice?.model()?;
        let effects = match self.command {
            Some(HistoryCommand::EndDash) => &[samus_movement::Effect::LoseDash][..],
            None => &[],
        };
        Some(samus_movement::Choice {
            effects,
            ..samus_movement::Choice::instead(pose)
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
        // With no heading, the neutral Falling continuation still has no vertical speed.
        let speed = self.down_speed.map(|speed| speed.0).or_else(|| {
            (matches!(self.heading, Some(ReleaseHeading::None))
                || matches!(self.visible_pose, Some(HistoryPose::JumpLanding)))
            .then_some(ZERO)
        });
        if let Some(speed) = speed {
            assert_eq!(samus.vertical.speed, speed, "{name}: vertical speed");
        }
        if let Some(travel) = self.down_travel {
            let down = TravelDistance(travel.value());
            assert_eq!(out.travelled[Direction::Down], down, "{name}: down travel");
            if self.turn == GetawayTurn::Ordinary {
                let mut expected = TravelledDistances::fresh().travels;
                expected[Direction::Down] = down;
                assert_eq!(out.travelled, expected, "{name}: ordinary accepted travel");
            }
        }
        if let Some(speed) = self.release_speed {
            assert_eq!(
                samus.getaway_release_speed,
                saved_release(speed),
                "{name}: saved speed"
            );
        }
    }

    fn play(&self, samus: &mut Samus, frame: &Frame<'_>, world: &Room) -> Outcome {
        let rules = Rules::default();
        let mut moves = samus.moves(frame, world, &rules).unwrap();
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
    // A history starting at Release uses the starting motion and solids of Gm-release-drop.
    let release =
        (vector.turns.first().unwrap().turn == GetawayTurn::Release).then_some(release_drop);
    let mut samus = release.map_or_else(|| before.samus(), |base| base.before.samus());
    if let Some(pose) = vector.start_pose {
        samus.pose = pose.model().unwrap();
    }
    samus.choices = Choices {
        latest: vector.prior.model().unwrap(),
        before: vector.older.model(),
    };
    let body = |_| px_pair([5, 21]);
    let mut checkpoint = None;
    let mut comparison = vector.without_handoff.as_ref();
    for turn in &vector.turns {
        let world = turn.room(release);
        let mut frame = getaway_frame(&body);
        let label = turn.turn;
        let stop = release.filter(|_| label == GetawayTurn::Release);
        if let Some(base) = stop {
            frame.getaway_slowdown = samus_movement::Slowdown::new(base.slowdown).unwrap();
            frame.getaway_carry = base.carry.map_or(ZERO, Signed::value);
        }
        let out = turn.play(&mut samus, &frame, &world);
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
        if let Some(mut restored) = checkpoint.take() {
            if label == GetawayTurn::Ordinary
                && let Some(expected) = comparison.take()
            {
                expected.check(restored, turn, &frame, &world, &name);
            }
            let resumed = turn.play(&mut restored, &frame, &world);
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

/// Spec: `GetawayTravels`. A Falling candidate that would carry the end-dash
/// command does not set the downward heading if a low passage substitutes a crouch.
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
    // The recoil body fits between rows 112 and 160, but the taller Falling
    // candidate reaches both solids in its fit probes from the stopped position.
    world.ceiling_bottom = Some(112);
    let body = |pose: Pose| match (pose.body, pose.action) {
        (Body::Upright, Action::Falling) => px_pair([5, 27]),
        (Body::Crouched, _) => px_pair([5, 16]),
        _ => px_pair([5, 21]),
    };
    let frame = Frame {
        getaway_slowdown: samus_movement::Slowdown::new(base.slowdown).unwrap(),
        getaway_carry: base.carry.map_or(ZERO, Signed::value),
        ..getaway_frame(&body)
    };
    let rules = Rules::default();
    let mut moves = samus.moves(&frame, &world, &rules).unwrap();
    moves.supply_getaway_candidate(Some(samus_movement::Choice {
        // AlongHerFacing would change the stored way from left to right even
        // after substitution, so it also checks that the command was discarded.
        effects: &[
            samus_movement::Effect::LoseDash,
            samus_movement::Effect::AlongHerFacing,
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
    let ordinary = ordinary_cut(&mut samus, &frame, &world);
    let resumed = ordinary_cut(&mut restored, &frame, &world);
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

#[test]
fn catalogue_matches_the_vectors() {
    let ids: Vec<String> = CATALOGUE.iter().map(|b| format!("{:?}", b.id)).collect();
    for (n, id) in ids.iter().enumerate() {
        assert!(!ids[..n].contains(id), "{id} twice in the catalogue");
    }
    let file = file();
    let exercised: Vec<&str> = file
        .vector
        .iter()
        .flat_map(|v| &v.entries)
        .chain(file.pose_step.iter().flat_map(|s| &s.entries))
        .chain(file.distance_history.iter().flat_map(|h| &h.entries))
        .chain(file.jump_history.iter().flat_map(|h| &h.entries))
        .chain(file.getaway.iter().flat_map(|g| &g.entries))
        .chain(file.getaway_history.iter().flat_map(|g| &g.entries))
        .chain(file.created.iter().flat_map(|c| &c.entries))
        .chain(file.stood.iter().flat_map(|s| &s.entries))
        .map(String::as_str)
        .collect();
    for entry in &exercised {
        assert!(
            ids.iter().any(|id| id == entry),
            "{entry} is not in the catalogue"
        );
    }
    // An entry the spec checks on the original alone needs no vector; one it checks by vectors
    // needs one.
    let unexercised: Vec<String> = CATALOGUE
        .iter()
        .filter(|b| b.checked == Checked::ByVectors)
        .map(|b| format!("{:?}", b.id))
        .filter(|id| !exercised.contains(&id.as_str()))
        .collect();
    assert!(
        unexercised.is_empty(),
        "entries no vector exercises: {unexercised:?}"
    );
}

// ---- Newly created Samuses and the intro's stands (spec `NewlyCreated`,
// `TheIntroStandsHerLeft`): the file's `[[created]]` and `[[stood]]` tables.

/// A `[[created]]`: a creation rather than a frame, and her whole State as she is made.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreatedVector {
    /// Its id.
    id: String,
    /// The record whose State the creation leaves, or "constructed".
    source: String,
    /// The spec's behaviours it exercises.
    entries: Vec<String>,
    /// What the creator hands in.
    creation: Creation,
    /// Her whole State as she is made, every part compared.
    after: WholeState,
}

/// A `[[stood]]`: the intro's stand rather than a frame, and her whole State before it and
/// after it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoodVector {
    /// Its id.
    id: String,
    /// The record whose State the stand leaves, or "constructed".
    source: String,
    /// The spec's behaviours it exercises.
    entries: Vec<String>,
    /// Her whole State before the stand.
    before: WholeState,
    /// Her whole State after it, every part compared.
    after: WholeState,
}

/// The place the creator hands in and the pose she is made in.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Creation {
    /// The place, `[x, y]`.
    position: [Quantity; 2],
    /// The pose she is made in: standing still facing left, right or the screen.
    pose: BodilessPose,
}

impl Creation {
    /// The way she faces, standing still, aimed forward, which is all the creation hands in; a
    /// creation in any other pose is out of the entry's scope.
    fn way_she_faces(&self) -> Facing {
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

/// A pose as a creation and a stand give one: a frame vector's pose (`PoseTable`), without her
/// body's size, which nothing here reads: a radius is refused.
#[derive(Deserialize, Clone, Copy)]
#[serde(try_from = "PoseTable")]
struct BodilessPose(Pose);

impl TryFrom<PoseTable> for BodilessPose {
    type Error = &'static str;

    fn try_from(table: PoseTable) -> Result<Self, Self::Error> {
        if table.radius.is_some() {
            Err("a creation's or a stand's pose gives no radius")
        } else {
            Ok(Self(table.pose()))
        }
    }
}

/// Her whole State, each part named as the header gives it, every part given: the parts a
/// frame vector's `before` gives, read as it reads them, and her seat, the previous draw's
/// jump, the knockback, the flyby shove, its release speed, her pose choices and her travels.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one yes-or-no part of her State, compared apart"
)]
struct WholeState {
    position: [Quantity; 2],
    pose: BodilessPose,
    speed_x: Signed,
    dash: Quantity,
    speed_y: Signed,
    bounces: u8,
    dashing: bool,
    falling: bool,
    motion: MotionName,
    seated: bool,
    jump_held: u16,
    landed_or_ended: bool,
    last_draw_held: bool,
    knockback: KnockbackTable,
    getaway: GetawaySide,
    release_speed: Placed,
    choices: ChoicesTable,
    travelled: DistanceMap,
}

impl WholeState {
    /// Every part of her State, as a frame vector's `after` would give each.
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

    /// Samus in this State: the parts a frame vector's `before` gives, as `start` builds a
    /// vector's start from them, then her seat, the flyby shove, its release speed and her
    /// choices.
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
            no_vertical_motion: false,
        };
        Samus {
            seat: if self.seated {
                Seat::Seated
            } else {
                Seat::Unseated
            },
            getaway: self.getaway.model(),
            getaway_release_speed: self.release_speed.0,
            choices: Choices {
                latest: self.choices.latest.0,
                before: self.choices.before.pose(),
            },
            ..start(&before, self.pose.0)
        }
    }

    /// The previous draw's jump, which the caller holds.
    const fn last_draw(&self) -> JumpButton {
        jump_button(self.last_draw_held)
    }

    /// Her latest directional travels, which the caller holds.
    fn travels(&self) -> TravelledDistances {
        TravelledDistances {
            travels: self.travelled.model(),
        }
    }

    /// Each part against Samus, the previous draw's jump and her travels, as the caller holds
    /// them: her State's parts (`state_fields`), then the two the caller holds.
    fn compared(
        &self,
        samus: &Samus,
        last_draw: JumpButton,
        travels: &TravelledDistances,
    ) -> Vec<Compared> {
        let mut fields = state_fields(&self.expected(), samus);
        fields.push((
            "last_draw_held",
            Some(self.last_draw_held.to_string()),
            (last_draw == JumpButton::Held).to_string(),
        ));
        fields.extend(compared_travels(Some(&self.travelled), &travels.travels));
        fields
    }
}

/// Her latest pose choice and the one before it (spec §1.2, a spin carried on).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChoicesTable {
    latest: BodilessPose,
    before: EarlierChoice,
}

/// The choice before her latest: a pose, or "none".
#[derive(Deserialize, Clone, Copy)]
#[serde(untagged)]
enum EarlierChoice {
    None(NoChoice),
    Chosen(BodilessPose),
}

/// The file's "none" for no earlier choice.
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

/// The line of one creation or stand that fails, `id (source)`, naming each part that differs;
/// none where every part is as given.
fn failing(id: &str, source: &str, fields: Vec<Compared>) -> Option<String> {
    let differ: Vec<String> = fields
        .into_iter()
        .filter_map(|(field, expected, actual)| {
            let expected = expected.filter(|e| *e != actual)?;
            Some(format!("{field} expected {expected}, actual {actual}"))
        })
        .collect();
    (!differ.is_empty()).then(|| format!("{id} ({source}): {}", differ.join("; ")))
}

/// Spec: `NewlyCreated`. Each creation, made from its place and pose alone, leaves her whole
/// State as the vector gives it.
#[test]
fn every_creation() {
    let creations = file().created;
    assert!(!creations.is_empty(), "no creations");
    let failed: Vec<String> = creations
        .iter()
        .filter_map(|vector| {
            let [x, y] = vector.creation.position;
            let place = Position { x: x.0, y: y.0 };
            let made = Samus::appears(place, vector.creation.way_she_faces());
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

/// Spec: `TheIntroStandsHerLeft`. Each stand leaves her whole State as the vector gives it,
/// from the State it gives before; the previous draw's jump and her travels, which the caller
/// holds, are kept as they were.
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

/// Her whole State with a mark `%n%` in each of its tables, from `first`: her pose, the
/// knockback, her two choices, the choices, her travels and the State itself.
fn marked_state(first: usize) -> String {
    let m = |n: usize| format!("%{}%", first.wrapping_add(n));
    format!(
        r#"{{ position = ["0000.0000", "0000.0000"], pose = {{ body = "Upright", action = "Still", facing = "Right"{} }}, speed_x = "+0000.0000", dash = "0000.0000", speed_y = "+0000.0000", bounces = 0, dashing = false, falling = false, motion = "Follows", seated = false, jump_held = 0, landed_or_ended = false, last_draw_held = false, knockback = {{ time = 0, side = "Left", push = "None"{} }}, getaway = "Idle", release_speed = "none", choices = {{ latest = {{ body = "Upright", action = "Still", facing = "Right"{} }}, before = {{ body = "Upright", action = "Still", facing = "Left"{} }}{} }}, travelled = {{ left = "+0000.0000", right = "+0000.0000", up = "+0000.0000", down = "+0000.0000"{} }}{} }}"#,
        m(0),
        m(1),
        m(2),
        m(3),
        m(4),
        m(5),
        m(6)
    )
}

/// How many marks `marked_state` puts in her State.
const STATE_MARKS: usize = 7;

/// A creation whose every table has a mark, as `EVERY_TABLE`'s: the creation's pose, the
/// creation, then her State's.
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

/// How many marks `created_tables` has.
const CREATED_MARKS: usize = 2 + STATE_MARKS;

/// A stand whose every table has a mark: her State's before, then after.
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

/// How many marks `stood_tables` has.
const STOOD_MARKS: usize = 2 * STATE_MARKS;

/// A key or a name a `[[created]]` or a `[[stood]]` doesn't know is refused, in every table,
/// and so is a missing part of her State, a pose's radius and a getaway in words other than the
/// frame vectors'.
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
        (", last_draw_held = false", ""),
        (", seated = false", ""),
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
