//! The spec's vectors (`scenarios/vectors/world-blocks.toml`) run through the model. The file's
//! shape is declared once below; every table refuses a key it doesn't name, and every name is
//! read by a table of the names the format allows.

#![cfg(test)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use core::num;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use types::program::{self, At, Cursor, Frames, Program, StepIndex};
use types::room_cell::{
    CellKind, DoorMark, DoorPlace, Inside, Mark, MarkMeaning, OtherMetAs, ReactingBody,
    ReactingKind, ReactingMark, ReactionName, ReactsTo, RoomCell, SHAPE_COUNT, ShapeNumber,
    SlopeMark, StandInWay,
};
use types::{
    Block, Cell, Family, Flip, GridCell, Heading, HitBy, Look, MetAs, Motion, Pair, Picture, Point,
    ScreenKind, Script, Set, Slope, SlopeFaces, SlopeFactor, Way,
};
use world_blocks::{
    Answer, Becomes, Blocks, Bodies, BodySpan, CellMet, Change, Direction, DoorLeads, FirstStep,
    Frame, HitRule, HoldUntilRun, Line, Meeting, OtherDraw, OtherParts, OwnStep, PLACE_COUNT,
    PatternCell, PatternLine, Place, PlaceNumber, Placement, Places, Reaction, Refused, Report,
    Request, RoomCells, RoomContent, Row, Rules, Run, Running, SCREEN_COUNT, ScreenChange, Screens,
    ScreensAtStart, ScreensSize, ScrollReaction, SlopeShape, SlopeShapes, SoundRequest, SpanStart,
    SpanWay, Start, Starter, State, SurfaceDepth, TouchRule, Touched, View,
};

/// A look's picture is written in hex.
const HEX: u32 = 16;

// The file's shape.

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    reaction: BTreeMap<String, ReactionRow>,
    vector: Vec<VectorRow>,
}

/// A vector of the blocks' frames, a drawing vector or a motion vector, told apart by the keys
/// only each has (`before`, `frames`, `asks`).
#[derive(Deserialize)]
#[serde(untagged)]
enum VectorRow {
    Blocks(Box<Vector>),
    Drawing(Box<DrawingVector>),
    Motion(Box<MotionVector>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReactionRow {
    family: String,
    look: Option<String>,
    first_wait: u16,
    broken: Option<Vec<StepRow>>,
    touched: Option<Vec<StepRow>>,
    revealed: Option<Vec<StepRow>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StepRow {
    Sound(SoundRow),
    Show(ShowRow),
    Regrow(RegrowRow),
    End(EndRow),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SoundRow {
    sound: String,
    queue_limit: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShowRow {
    show: Vec<(i16, i16, String, String)>,
    frames: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegrowRow {
    #[serde(rename = "regrow")]
    _regrow: True,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EndRow {
    #[serde(rename = "end")]
    _end: True,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    rules: Option<RulesRow>,
    before: Before,
    frame: Option<FrameRow>,
    after: After,
}

/// The rows of the reference rules a vector overrides: a row it doesn't name is the reference
/// one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesRow {
    bomb: Option<RuleRow>,
    crumble: Option<RuleRow>,
    power_bomb: Option<RuleRow>,
    shot: Option<RuleRow>,
    speed: Option<RuleRow>,
    super_missile: Option<RuleRow>,
    marked_nothing: Option<MarkedNothingRows>,
    row: Option<u16>,
    crossing_row: Option<u16>,
    column: Option<u16>,
    buffer_blocks: Option<u16>,
}

/// The rows for the cells marked `Nothing` a vector overrides, by the family they are met as.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MarkedNothingRows {
    bomb: Option<RuleRow>,
    crumble: Option<RuleRow>,
    shot: Option<RuleRow>,
}

/// One row's override: a field it doesn't give is the reference one, and one it gives replaces
/// that field whole.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleRow {
    touch: Option<RuleTouch>,
    hits: Option<Vec<RuleHit>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RuleTouch {
    ByBody(ByBody),
    Reacts(RuleReacts),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleReacts {
    when: RuleWhen,
    start: Option<RuleStart>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RuleWhen {
    /// `"Any"`, or a way.
    Named(String),
    /// A list of motions.
    Motions(Vec<String>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleHit {
    by: Vec<String>,
    on: String,
    start: Option<RuleStart>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleStart {
    script: String,
    from: String,
    change: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    cells: Vec<CellRow>,
    places: Vec<PlaceRow>,
    other_parts: Option<Vec<usize>>,
    held_until_run: Option<Vec<usize>>,
    screens: Option<Vec<String>>,
    #[serde(rename = "screens_after")]
    beyond: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    cells: Vec<CellRow>,
    places: Vec<PlaceRow>,
    other_parts: Option<Vec<usize>>,
    held_until_run: Option<Vec<usize>>,
    screens: Option<Vec<String>>,
    #[serde(rename = "screens_after")]
    beyond: Option<String>,
    answers: Option<Vec<String>>,
    written: Option<Vec<(u16, u16)>>,
    sounds: Option<Vec<SoundRow>>,
}

/// A cell, in the main vectors (which give its look) and the motion vectors (which don't).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CellRow {
    at: (u16, u16),
    kind: String,
    look: Option<String>,
    reaction: Option<String>,
    mark: Option<String>,
    met_as: Option<String>,
    inside: Option<String>,
    number: Option<u8>,
    reach: Option<i8>,
    door: Option<u8>,
    flag: Option<bool>,
    shape: Option<String>,
    flip: Option<String>,
    spare: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PlaceRow {
    Running(RunningRow),
    Scroll(ScrollRow),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunningRow {
    place: usize,
    reaction: String,
    script: String,
    cell: (u16, u16),
    next: usize,
    wait: u16,
    remembers: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScrollRow {
    place: usize,
    scroll: Vec<ChangeRow>,
    cell: (u16, u16),
    touched: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangeRow {
    screen: (u16, u16),
    becomes: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameRow {
    she: Option<SheRow>,
    requests: Option<Vec<RequestRow>>,
    paused: Option<True>,
    placements: Option<Vec<PlacementRow>>,
    room_screens: Option<RoomScreensRow>,
}

/// A room's screens as it starts: a table of all 50, or a preset room's own.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomScreensRow {
    across: u8,
    down: u8,
    table: Option<String>,
    preset: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SheRow {
    dashing: Option<bool>,
    shinesparking: Option<bool>,
    screw_attacking: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RequestRow {
    Inside(InsideRow),
    Touch(TouchRow),
    Hit(HitRow),
    Other(OtherRow),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InsideRow {
    inside: (u16, u16),
    point: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TouchRow {
    touch: (u16, u16),
    way: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HitRow {
    hit: (u16, u16),
    by: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OtherRow {
    #[serde(rename = "other")]
    _other: True,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PlacementRow {
    Scroll(ScrollPlacementRow),
    StandIn(StandInRow),
    Other(OtherRow),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScrollPlacementRow {
    scroll: Vec<ChangeRow>,
    cell: (u16, u16),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StandInRow {
    stand_in: String,
    reach: i8,
    cell: (u16, u16),
}

/// A drawing vector: frames of draws, each against its view, and the lines each frame draws.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawingVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    rules: Option<RulesRow>,
    frames: Vec<DrawFrameRow>,
    after: DrawnFrames,
}

/// A drawing frame: its draws in the run's order (`draws`), or by their places
/// (`draws_by_place`, with the places `holding` another part's reaction).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawFrameRow {
    view: (u16, u16),
    others: Option<u32>,
    draws: Option<Vec<DrawRow>>,
    holding: Option<Vec<usize>>,
    draws_by_place: Option<Vec<PlacedDrawRow>>,
}

/// A draw at a place: this domain's step there, or with `other`, another part's draw.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacedDrawRow {
    place: usize,
    other: Option<True>,
    transfers: Option<u32>,
    lines: Option<Vec<LineRow>>,
}

/// One place's draw in the run: a step's lines, or another part's reaction at its place.
#[derive(Deserialize)]
#[serde(untagged)]
enum DrawRow {
    Step(Vec<LineRow>),
    Other(OtherDrawRow),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OtherDrawRow {
    transfers: Option<u32>,
    lines: Option<Vec<LineRow>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LineRow {
    at: (u16, u16),
    way: String,
    looks: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawnFrames {
    frames: Vec<DrawnRow>,
}

/// What a drawing frame draws, or that the model refuses it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawnRow {
    drawn: Option<Vec<LineRow>>,
    refused: Option<True>,
}

/// A motion vector: a room, her motion's questions, and what she meets of each.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MotionVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    room: MotionRoomRow,
    asks: Vec<AskRow>,
    after: MeetsRow,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MotionRoomRow {
    width: u8,
    height: u16,
    doors: Option<Vec<bool>>,
    slopes: Option<BTreeMap<String, SlopeRow>>,
    cells: Vec<CellRow>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SlopeRow {
    Square(SquareRow),
    Surface(SurfaceRow),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SquareRow {
    square: [bool; 4],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SurfaceRow {
    depths: [u8; 16],
    factor: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskRow {
    at: (u16, u16),
    way: String,
    cells: Option<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MeetsRow {
    meets: Vec<Vec<MetRow>>,
}

/// What her motion meets of one cell, as the file writes it.
#[derive(Deserialize)]
#[serde(untagged)]
enum MetRow {
    Word(String),
    Stepped(SteppedRow),
    Floor(FloorRow),
    Ceiling(CeilingRow),
    StandsFor(StandsForRow),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SteppedRow {
    stepped: [bool; 4],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FloorRow {
    floor: [u8; 16],
    factor: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CeilingRow {
    ceiling: [u8; 16],
    factor: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StandsForRow {
    stands_for: StandsForTarget,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StandsForTarget {
    Cell((u16, u16)),
    Word(String),
}

/// A key the format says is always `true`: a reader refuses `false`.
struct True;

impl<'de> Deserialize<'de> for True {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if bool::deserialize(deserializer)? {
            Ok(Self)
        } else {
            Err(D::Error::custom("this key is always true"))
        }
    }
}

/// A touch that is always `"ByBody"`: a reader refuses any other word.
struct ByBody;

impl<'de> Deserialize<'de> for ByBody {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if String::deserialize(deserializer)? == "ByBody" {
            Ok(Self)
        } else {
            Err(D::Error::custom("a touch given as a word is \"ByBody\""))
        }
    }
}

/// The vector file, refusing a duplicate vector id.
fn parse() -> VectorFile {
    let file: VectorFile = toml::from_str(&vector_file::read("world-blocks").unwrap())
        .expect("the vector file reads as the format its header gives");
    let mut ids = BTreeSet::new();
    for vector in &file.vector {
        let id = vector.id();
        assert!(ids.insert(id), "duplicate vector id {id}");
    }
    file
}

impl VectorRow {
    fn id(&self) -> &str {
        match self {
            Self::Blocks(vector) => &vector.id,
            Self::Drawing(vector) => &vector.id,
            Self::Motion(vector) => &vector.id,
        }
    }

    fn source(&self) -> &str {
        match self {
            Self::Blocks(vector) => &vector.source,
            Self::Drawing(vector) => &vector.source,
            Self::Motion(vector) => &vector.source,
        }
    }

    fn rules(&self) -> Option<&RulesRow> {
        match self {
            Self::Blocks(vector) => vector.rules.as_ref(),
            Self::Drawing(vector) => vector.rules.as_ref(),
            Self::Motion(_) => None,
        }
    }
}

// The names the format allows.

fn family(name: &str) -> Family {
    match name {
        "Bomb" => Family::Bomb,
        "Crumble" => Family::Crumble,
        "PowerBomb" => Family::PowerBomb,
        "Shot" => Family::Shot,
        "Speed" => Family::Speed,
        "SuperMissile" => Family::SuperMissile,
        other => panic!("unknown family {other}"),
    }
}

fn met_as(name: &str) -> MetAs {
    match name {
        "Bomb" => MetAs::Bomb,
        "Crumble" => MetAs::Crumble,
        "Shot" => MetAs::Shot,
        other => panic!("unknown met_as {other}"),
    }
}

fn script(name: &str) -> Script {
    match name {
        "broken" => Script::Broken,
        "revealed" => Script::Revealed,
        "touched" => Script::Touched,
        other => panic!("unknown script {other}"),
    }
}

/// One of the six reacting kinds, by its name; none for another name.
fn reacting_kind(name: &str) -> Option<ReactingKind> {
    let (reacts_to, body) = match name {
        "BombAir" => (ReactsTo::Bombs, ReactingBody::Air),
        "BombBlock" => (ReactsTo::Bombs, ReactingBody::Block),
        "ShotAir" => (ReactsTo::Shots, ReactingBody::Air),
        "ShotBlock" => (ReactsTo::Shots, ReactingBody::Block),
        "TouchAir" => (ReactsTo::Touches, ReactingBody::Air),
        "TouchBlock" => (ReactsTo::Touches, ReactingBody::Block),
        _ => return None,
    };
    Some(ReactingKind { reacts_to, body })
}

/// One of spec §9.1's kinds.
fn kind(name: &str) -> CellKind {
    if let Some(reacting) = reacting_kind(name) {
        return CellKind::Reacting(reacting);
    }
    match name {
        "Air" => CellKind::Air,
        "AirWithSpikes" => CellKind::AirWithSpikes,
        "Door" => CellKind::Door,
        "GrappleBlock" => CellKind::GrappleBlock,
        "PlainAir" => CellKind::PlainAir,
        "Slope" => CellKind::Slope,
        "Solid" => CellKind::Solid,
        "Spikes" => CellKind::Spikes,
        "StandInAcross" => CellKind::StandIn(StandInWay::Across),
        "StandInDown" => CellKind::StandIn(StandInWay::Down),
        other => panic!("unknown kind {other}"),
    }
}

fn becomes(name: &str) -> Becomes {
    match name {
        "Air" => Becomes::Air,
        "BombBlock" => Becomes::Block(ReactsTo::Bombs),
        "ShotBlock" => Becomes::Block(ReactsTo::Shots),
        "TouchBlock" => Becomes::Block(ReactsTo::Touches),
        "StandInAcross" => Becomes::StandIn(StandInWay::Across),
        "StandInDown" => Becomes::StandIn(StandInWay::Down),
        other => panic!("unknown pattern cell {other}"),
    }
}

fn remembers(name: &str) -> ReactingKind {
    reacting_kind(name).unwrap_or_else(|| panic!("unknown remembers {name}"))
}

fn screen_kind(name: char) -> ScreenKind {
    match name {
        'C' => ScreenKind::Closed,
        'O' => ScreenKind::Open,
        'S' => ScreenKind::Short,
        other => panic!("unknown screen {other}"),
    }
}

fn screen_kind_named(name: &str) -> ScreenKind {
    match name {
        "Closed" => ScreenKind::Closed,
        "Open" => ScreenKind::Open,
        "Short" => ScreenKind::Short,
        other => panic!("unknown screen kind {other}"),
    }
}

fn point(name: &str) -> Point {
    match name {
        "Top" => Point::Top,
        "Centre" => Point::Centre,
        "Bottom" => Point::Bottom,
        other => panic!("unknown point {other}"),
    }
}

fn way(name: &str) -> Way {
    match name {
        "Down" => Way::Move(Heading::Down),
        "Left" => Way::Move(Heading::Left),
        "Look" => Way::Look,
        "Right" => Way::Move(Heading::Right),
        "Up" => Way::Move(Heading::Up),
        other => panic!("unknown way {other}"),
    }
}

fn hit_by(name: &str) -> HitBy {
    match name {
        "Beam" => HitBy::Beam,
        "Bomb" => HitBy::Bomb,
        "Grapple" => HitBy::Grapple,
        "Missile" => HitBy::Missile,
        "PowerBomb" => HitBy::PowerBomb,
        "SuperMissile" => HitBy::SuperMissile,
        other => panic!("unknown hit {other}"),
    }
}

fn motion(name: &str) -> Motion {
    match name {
        "Dashing" => Motion::Dashing,
        "Shinesparking" => Motion::Shinesparking,
        "ScrewAttacking" => Motion::ScrewAttacking,
        other => panic!("unknown motion {other}"),
    }
}

fn first_step(name: &str) -> FirstStep {
    match name {
        "First" => FirstStep::First,
        "PastSound" => FirstStep::PastLeadingSound,
        other => panic!("unknown from {other}"),
    }
}

fn change(name: &str) -> Change {
    match name {
        "Plain" => Change::StopsReacting,
        "Air" => Change::BecomesAir,
        "AsItIs" => Change::LeftAsItIs,
        other => panic!("unknown change {other}"),
    }
}

fn bodies(name: &str) -> Bodies {
    match name {
        "Both" => Bodies::Either,
        "Block" => Bodies::BlockOnly,
        other => panic!("unknown on {other}"),
    }
}

fn answer(name: &str) -> Answer {
    match name {
        "Air" => Answer::Air,
        "Solid" => Answer::Solid,
        "Other" => Answer::Other,
        other => panic!("unknown answer {other}"),
    }
}

fn direction(name: &str) -> Direction {
    match name {
        "Across" => Direction::Across,
        "Down" => Direction::Down,
        other => panic!("unknown line way {other}"),
    }
}

fn stand_in(name: &str) -> StandInWay {
    match name {
        "Across" => StandInWay::Across,
        "Down" => StandInWay::Down,
        other => panic!("unknown stand-in {other}"),
    }
}

fn span_way(name: &str) -> SpanWay {
    match name {
        "Down" => SpanWay::Down,
        "Left" => SpanWay::Left,
        "Right" => SpanWay::Right,
        other => panic!("unknown span way {other}"),
    }
}

/// A picture's index in hex; a flip is refused.
fn picture(text: &str) -> Picture {
    let index = u16::from_str_radix(text, HEX).expect("a picture's index is hex, never flipped");
    Picture::new(index).expect("a picture of the tileset")
}

fn flip(name: &str) -> Flip {
    match name {
        "" => Flip::None,
        "x" => Flip::Across,
        "y" => Flip::Down,
        "xy" => Flip::Both,
        other => panic!("unknown flip {other}"),
    }
}

fn look(text: &str) -> Look {
    let (index, flipped) = text.split_once(':').unwrap_or((text, ""));
    Look {
        picture: picture(index),
        flip: flip(flipped),
    }
}

const fn cell((x, y): (u16, u16)) -> Cell {
    Pair { x, y }
}

/// The bound of the blocks' content on a wait, a first wait and a show's frames: 32,767 (spec
/// §2, "The content's bound"; the file's header). The model takes any hold of 1 to 65,535.
const CONTENT_MOST_FRAMES: u16 = 32_767;

/// Frames within the content's bound, 1 to 32,767; any other count is refused.
fn frames(count: u16) -> Frames {
    assert!(
        count <= CONTENT_MOST_FRAMES,
        "{count} frames: the content's bound is 1 to 32,767"
    );
    Frames::new(count).expect("frames within the content's bound, 1 to 32,767")
}

// The reactions.

/// The room's reactions, by name.
type Reactions = BTreeMap<ReactionName, Reaction>;

fn sound(row: &SoundRow) -> SoundRequest {
    SoundRequest {
        sound: row.sound.clone(),
        queue_limit: row.queue_limit,
    }
}

fn step(row: &StepRow) -> program::Step<Blocks> {
    match row {
        StepRow::Sound(row) => program::Step::Signal(sound(row)),
        // A show here lists its cells in order; its split into lines is the drawing vectors'
        // (the file's header), so each cell is a line of its own.
        StepRow::Show(row) => program::Step::Show {
            shows: row
                .show
                .iter()
                .map(|(x, y, to, seen)| PatternLine {
                    offset: Pair { x: *x, y: *y },
                    direction: Direction::Across,
                    cells: vec![PatternCell {
                        becomes: becomes(to),
                        look: look(seen),
                    }],
                })
                .collect(),
            hold: frames(row.frames),
        },
        StepRow::Regrow(_) => program::Step::Family(OwnStep::Regrow),
        StepRow::End(_) => program::Step::End,
    }
}

fn steps(rows: Option<&Vec<StepRow>>) -> Program<Blocks> {
    Program(
        rows.map(|rows| rows.iter().map(step).collect())
            .unwrap_or_default(),
    )
}

fn reactions(file: &VectorFile) -> Reactions {
    file.reaction
        .iter()
        .map(|(name, row)| {
            let reaction = Reaction {
                family: family(&row.family),
                whole_look: row.look.as_deref().map(picture),
                first_wait: frames(row.first_wait),
                scripts: enum_map::enum_map! {
                    Script::Broken => steps(row.broken.as_ref()),
                    Script::Revealed => steps(row.revealed.as_ref()),
                    Script::Touched => steps(row.touched.as_ref()),
                },
            };
            (ReactionName(name.clone()), reaction)
        })
        .collect()
}

/// A slope shape no vector names, filling the room's table where it names none: an open square.
const NO_SHAPE: SlopeShape = SlopeShape::Square([[false; 2]; 2]);

/// The content of a room with these reactions, no doors and no slope shapes but stand-ins.
fn content(reactions: &Reactions) -> RoomContent {
    RoomContent {
        reactions: reactions.clone(),
        doors: Vec::new(),
        slopes: SlopeShapes([NO_SHAPE; SHAPE_COUNT]),
    }
}

// The rules.

/// A family's act: the start its row gives, which every touch that reacts and every hit of the
/// row names.
fn family_act(start: Option<&RuleStart>) -> Start {
    let start = start.expect("a family's touch and hits each give a start");
    Start {
        script: script(&start.script),
        from: first_step(&start.from),
        change: change(&start.change),
    }
}

/// The act of a row for the cells marked `Nothing`, which is always a place held until the run:
/// a start given there is refused.
fn marked_nothing_act(start: Option<&RuleStart>) -> HoldUntilRun {
    assert!(start.is_none(), "a row of marked_nothing has no start");
    HoldUntilRun
}

fn starter(when: &RuleWhen) -> Starter {
    match when {
        RuleWhen::Named(name) if name == "Any" => Starter::Any,
        RuleWhen::Named(name) => Starter::Way(way(name)),
        RuleWhen::Motions(names) => {
            Starter::Moving(names.iter().map(|name| motion(name)).collect())
        }
    }
}

fn touch_rule<A>(touch: &RuleTouch, act: impl Fn(Option<&RuleStart>) -> A) -> TouchRule<A> {
    match touch {
        RuleTouch::ByBody(ByBody) => TouchRule::ByBody,
        RuleTouch::Reacts(reacts) => TouchRule::Reacts {
            when: starter(&reacts.when),
            act: act(reacts.start.as_ref()),
        },
    }
}

/// `row` with the fields `given` gives replaced whole, each act read by `act`.
fn adjust<K, A: Clone>(
    row: &mut Row<K, A>,
    given: Option<&RuleRow>,
    act: impl Fn(Option<&RuleStart>) -> A,
) {
    let Some(given) = given else {
        return;
    };
    if let Some(touch) = &given.touch {
        row.touch = touch_rule(touch, &act);
    }
    if let Some(hits) = &given.hits {
        row.hits = hits
            .iter()
            .map(|hit| HitRule {
                by: hit.by.iter().map(|by| hit_by(by)).collect(),
                on: bodies(&hit.on),
                act: act(hit.start.as_ref()),
            })
            .collect();
    }
}

/// The rules a vector runs: the reference rows, with the rows its `rules` table gives changed.
fn rules(given: Option<&RulesRow>) -> Rules {
    let mut rules = Rules::default();
    let Some(given) = given else {
        return rules;
    };
    let families = [
        (Family::Bomb, &given.bomb),
        (Family::Crumble, &given.crumble),
        (Family::PowerBomb, &given.power_bomb),
        (Family::Shot, &given.shot),
        (Family::Speed, &given.speed),
        (Family::SuperMissile, &given.super_missile),
    ];
    for (family, row) in families {
        adjust(&mut rules.families[family], row.as_ref(), family_act);
    }
    if let Some(nothing) = &given.marked_nothing {
        let met_as = [
            (MetAs::Bomb, &nothing.bomb),
            (MetAs::Crumble, &nothing.crumble),
            (MetAs::Shot, &nothing.shot),
        ];
        for (met_as, row) in met_as {
            adjust(
                &mut rules.marked_nothing[met_as],
                row.as_ref(),
                marked_nothing_act,
            );
        }
    }
    let limits = &mut rules.limits;
    let given_limits = [
        (&mut limits.row, given.row),
        (&mut limits.crossing_row, given.crossing_row),
        (&mut limits.column, given.column),
        (&mut limits.buffer_blocks, given.buffer_blocks),
    ];
    for (limit, given) in given_limits {
        if let Some(given) = given {
            *limit = given;
        }
    }
    rules
}

// The cells.

/// The reaction a mark or a place names: one of the room's, as the room's loading guarantees.
fn named(reactions: &Reactions, name: &str) -> ReactionName {
    let name = ReactionName(name.to_owned());
    assert!(reactions.contains_key(&name), "unknown reaction {}", name.0);
    name
}

/// What the names a cell's mark is read with: the room's reactions, and its slope shapes'
/// numbers by their names.
struct Names<'a> {
    reactions: &'a Reactions,
    shapes: BTreeMap<String, ShapeNumber>,
}

/// A reacting cell's mark's meaning, if the row gives one: its reaction, or a mark that isn't one.
fn meaning(names: &Names, row: &CellRow) -> Option<MarkMeaning> {
    let given = (
        row.reaction.as_deref(),
        row.mark.as_deref(),
        row.met_as.as_deref(),
    );
    Some(match given {
        (Some(name), None, None) => MarkMeaning::Reaction(named(names.reactions, name)),
        (None, Some("Scroll"), None) => MarkMeaning::Scroll,
        (None, Some("Nothing"), Some(family)) => MarkMeaning::Nothing(met_as(family)),
        (None, Some("Inert"), None) => MarkMeaning::Inert,
        (None, Some("Other"), None) => MarkMeaning::Other(OtherMetAs::NoFamily),
        (None, Some("Other"), Some("Crumble")) => MarkMeaning::Other(OtherMetAs::Crumble),
        (None, None, None) => return None,
        _ => panic!("a reacting mark the format doesn't give at {:?}", row.at),
    })
}

fn inside(name: Option<&str>) -> Inside {
    match name {
        None => Inside::HoldsNoPlace,
        Some("HoldsPlace") => Inside::HoldsPlace,
        Some(other) => panic!("unknown inside {other}"),
    }
}

/// A slope cell's mark, if the row names a shape.
fn slope_mark(names: &Names, row: &CellRow) -> Option<Mark> {
    let shape = row.shape.as_deref()?;
    Some(Mark::Slope(SlopeMark {
        shape: names.shapes[shape],
        flip: flip(row.flip.as_deref().unwrap_or_default()),
        flag: row.spare.unwrap_or(false),
    }))
}

/// A cell's mark, in the form the row gives: a reacting mark, a reach, a door, a slope or a
/// number. A key of one form given beside another's is refused.
fn mark(names: &Names, row: &CellRow) -> Mark {
    let number = row.number.unwrap_or(0);
    let meaning = meaning(names, row);
    let form = (meaning.is_some(), row.reach, row.door, row.shape.is_some());
    assert!(
        row.flag.is_none() || row.door.is_some(),
        "a flag is a door's, at {:?}",
        row.at
    );
    assert!(
        (row.flip.is_none() && row.spare.is_none()) || row.shape.is_some(),
        "a flip and a spare are a slope's, at {:?}",
        row.at
    );
    assert!(
        row.inside.is_none() || meaning.is_some(),
        "inside is a reacting mark's, at {:?}",
        row.at
    );
    match (form, meaning) {
        ((true, None, None, false), Some(means)) => Mark::Reacting(ReactingMark {
            number,
            means,
            inside: inside(row.inside.as_deref()),
        }),
        ((false, Some(reach), None, false), None) => Mark::Reach(reach),
        ((false, None, Some(door), false), None) => Mark::Door(DoorMark {
            door: DoorPlace::new(door).expect("a door's place, 0 to 127"),
            flag: row.flag.unwrap_or(false),
        }),
        ((false, None, None, true), None) => slope_mark(names, row).expect("a slope's shape"),
        ((false, None, None, false), None) => Mark::Number(number),
        _ => panic!("a cell's mark the format doesn't give at {:?}", row.at),
    }
}

/// A cell, refusing a scroll cell whose mark holds a place when she is inside it, which the format
/// never gives (`RoomStart`). A motion vector's cell gives no look: it shows picture 000.
fn room_cell(names: &Names, row: &CellRow) -> RoomCell {
    let cell = RoomCell {
        kind: kind(&row.kind),
        mark: mark(names, row),
        look: look(row.look.as_deref().unwrap_or("000")),
    };
    if let Mark::Reacting(reacting) = &cell.mark {
        assert!(
            !(reacting.means == MarkMeaning::Scroll && reacting.inside == Inside::HoldsPlace),
            "a scroll cell holding a place when she is inside it at {:?}",
            row.at
        );
    }
    cell
}

/// A cell no vector lists: plain air, marked with the number 0.
fn plain() -> RoomCell {
    RoomCell {
        kind: CellKind::Air,
        mark: Mark::Number(0),
        look: look("000"),
    }
}

/// The room's cells, `size` cells across and down, the rows given and plain air elsewhere.
fn room_cells(names: &Names, rows: &[CellRow], size: Pair<usize>) -> RoomCells {
    let width = u8::try_from(size.x).expect("a room 1 to 255 cells across");
    let count = size.x.checked_mul(size.y).expect("a room's count of cells");
    let mut cells = RoomCells::new(width, vec![plain(); count]).expect("a room the spec allows");
    for row in rows {
        *cells.get_mut(cell(row.at)).expect("in the room") = room_cell(names, row);
    }
    cells
}

/// A main vector's room: sized to reach every cell the vector lists.
fn room_size(vector: &Vector) -> Pair<usize> {
    let cells = vector.before.cells.iter().chain(&vector.after.cells);
    let (x, y) = cells.fold((0, 0), |(x, y), row| (x.max(row.at.0), y.max(row.at.1)));
    Pair {
        x: usize::from(x).saturating_add(1),
        y: usize::from(y).saturating_add(1),
    }
}

// The places and the screens.

fn changes(rows: &[ChangeRow]) -> Vec<ScreenChange> {
    rows.iter()
        .map(|row| ScreenChange {
            screen: cell(row.screen),
            becomes: screen_kind_named(&row.becomes),
        })
        .collect()
}

/// A running reaction, refusing a `remembers` missing from one whose script has a `Regrow` step,
/// or given on one whose script has none.
fn running(reactions: &Reactions, row: &RunningRow) -> Place {
    let name = named(reactions, &row.reaction);
    let script = script(&row.script);
    let grows_back_as = row.remembers.as_deref().map(remembers);
    assert_eq!(
        grows_back_as.is_some(),
        reactions[&name].regrows(script),
        "place {}: remembers is given exactly when the script has a Regrow step",
        row.place
    );
    let steps = &reactions[&name].scripts[script];
    let cursor = cursor(steps, row.next, frames(row.wait));
    assert_eq!(
        next_and_wait(cursor),
        (row.next, row.wait),
        "place {}: the cursor reads back as its next and wait",
        row.place
    );
    Place::Running(Running {
        reaction: name,
        script,
        grows_back_as,
        cell: cell(row.cell),
        cursor,
    })
}

/// The cursor a place's `next` and `wait` give (spec §1.2, "The vectors' places"): on step
/// `next − 1` when that step holds (a show, or a `Regrow`), and before step `next` otherwise;
/// its hold is `wait`, and its count none, for the blocks' content repeats nothing.
fn cursor(steps: &Program<Blocks>, next: usize, wait: Frames) -> Cursor {
    let on = next.checked_sub(1).filter(|&on| {
        matches!(
            steps.0.get(on),
            Some(program::Step::Show { .. } | program::Step::Family(OwnStep::Regrow))
        )
    });
    Cursor {
        at: on.map_or(At::Before(StepIndex(next)), |on| At::On(StepIndex(on))),
        hold: wait,
        counter: None,
    }
}

/// A cursor read back as a place's `next` and `wait`: on step `k` is `next = k + 1`, before step
/// `k` is `next = k`; the wait is its hold.
fn next_and_wait(cursor: Cursor) -> (usize, u16) {
    let next = match cursor.at {
        At::On(StepIndex(on)) => on.checked_add(1).expect("a step's number"),
        At::Before(StepIndex(before)) => before,
    };
    (next, cursor.hold.get())
}

fn scroll(row: &ScrollRow) -> Place {
    Place::Scroll(ScrollReaction {
        cell: cell(row.cell),
        changes: changes(&row.scroll),
        touched: if row.touched.unwrap_or(false) {
            Touched::Yes
        } else {
            Touched::No
        },
    })
}

/// Puts `place` at `number`, refusing a place given twice.
fn put(places: &mut Places, number: usize, place: Place) {
    let slot = &mut places.0[number];
    assert_eq!(*slot, Place::Free, "place {number} given twice");
    *slot = place;
}

fn places(
    reactions: &Reactions,
    rows: &[PlaceRow],
    other_parts: Option<&Vec<usize>>,
    held_until_run: Option<&Vec<usize>>,
) -> Places {
    let mut places = Places::default();
    for row in rows {
        match row {
            PlaceRow::Running(row) => put(&mut places, row.place, running(reactions, row)),
            PlaceRow::Scroll(row) => put(&mut places, row.place, scroll(row)),
        }
    }
    for &number in other_parts.into_iter().flatten() {
        put(&mut places, number, Place::OtherPart);
    }
    for &number in held_until_run.into_iter().flatten() {
        put(&mut places, number, Place::HeldUntilRun);
    }
    places
}

fn screen_kinds(letters: &str) -> Vec<ScreenKind> {
    letters.chars().map(screen_kind).collect()
}

/// All 50 screens' kinds, refusing more or fewer.
fn fifty(kinds: Vec<ScreenKind>) -> [ScreenKind; SCREEN_COUNT] {
    let count = kinds.len();
    kinds
        .try_into()
        .unwrap_or_else(|_| panic!("{count} screens, not 50"))
}

/// The room's screens: its own rows, refusing rows of unequal length, then the run after them to
/// the 50th. A vector that gives no screens has one closed screen; one that gives no run after
/// them has every screen of it closed.
fn screens(rows: Option<&Vec<String>>, run_after: Option<&String>) -> Screens {
    let rows: Vec<Vec<ScreenKind>> = rows
        .into_iter()
        .flatten()
        .map(|row| screen_kinds(row))
        .collect();
    let across = rows.first().map_or(1, Vec::len);
    assert!(
        rows.iter().all(|row| row.len() == across),
        "screens rows of equal length"
    );
    let down = rows.len().max(1);
    let size = ScreensSize::new(
        u8::try_from(across).expect("screens across"),
        u8::try_from(down).expect("screens down"),
    )
    .expect("a room's size in screens");
    let mut kinds: Vec<ScreenKind> = rows.into_iter().flatten().collect();
    match run_after {
        Some(letters) => kinds.extend(screen_kinds(letters)),
        None => kinds.resize(SCREEN_COUNT, ScreenKind::Closed),
    }
    if kinds.is_empty() {
        kinds.resize(SCREEN_COUNT, ScreenKind::Closed);
    }
    Screens {
        size,
        kinds: fifty(kinds),
    }
}

fn before(reactions: &Reactions, vector: &Vector) -> State {
    let side = &vector.before;
    let names = Names {
        reactions,
        shapes: BTreeMap::new(),
    };
    State {
        cells: room_cells(&names, &side.cells, room_size(vector)),
        places: places(
            reactions,
            &side.places,
            side.other_parts.as_ref(),
            side.held_until_run.as_ref(),
        ),
        screens: screens(side.screens.as_ref(), side.beyond.as_ref()),
    }
}

fn after(reactions: &Reactions, vector: &Vector) -> (State, Report) {
    let side = &vector.after;
    let names = Names {
        reactions,
        shapes: BTreeMap::new(),
    };
    let state = State {
        cells: room_cells(&names, &side.cells, room_size(vector)),
        places: places(
            reactions,
            &side.places,
            side.other_parts.as_ref(),
            side.held_until_run.as_ref(),
        ),
        screens: screens(side.screens.as_ref(), side.beyond.as_ref()),
    };
    let report = Report {
        answers: side.answers.iter().flatten().map(|a| answer(a)).collect(),
        written: side.written.iter().flatten().map(|&at| cell(at)).collect(),
        drawn: Vec::new(),
        sounds: side.sounds.iter().flatten().map(sound).collect(),
    };
    (state, report)
}

// The frame.

fn request(row: &RequestRow) -> Request {
    let (at, meeting) = match row {
        RequestRow::Inside(row) => (row.inside, Meeting::Inside(point(&row.point))),
        RequestRow::Touch(row) => (row.touch, Meeting::Touch(way(&row.way))),
        RequestRow::Hit(row) => (row.hit, Meeting::Hit(hit_by(&row.by))),
        RequestRow::Other(_) => return Request::OtherPart,
    };
    Request::Meets {
        cell: cell(at),
        meeting,
    }
}

fn placement(row: &PlacementRow) -> Placement {
    match row {
        PlacementRow::Scroll(row) => Placement::Scroll {
            cell: cell(row.cell),
            changes: changes(&row.scroll),
        },
        PlacementRow::StandIn(row) => Placement::StandIn {
            cell: cell(row.cell),
            way: stand_in(&row.stand_in),
            reach: row.reach,
        },
        PlacementRow::Other(_) => Placement::OtherPart,
    }
}

/// A room's screens as it starts, from its `room_screens`: a table or a preset, never both.
fn screens_at_start(row: &RoomScreensRow) -> ScreensAtStart {
    let size = ScreensSize::new(row.across, row.down).expect("a room's size in screens");
    match (&row.table, &row.preset) {
        (Some(table), None) => ScreensAtStart::Table {
            size,
            kinds: fifty(screen_kinds(table)),
        },
        (None, Some(preset)) => ScreensAtStart::Preset {
            size,
            own: screen_kinds(preset),
        },
        _ => panic!("room_screens gives a table or a preset"),
    }
}

fn moving(she: Option<&SheRow>) -> Set<Motion> {
    let mut moving = Set::default();
    if let Some(she) = she {
        moving[Motion::Dashing] = she.dashing.unwrap_or(false);
        moving[Motion::Shinesparking] = she.shinesparking.unwrap_or(false);
        moving[Motion::ScrewAttacking] = she.screw_attacking.unwrap_or(false);
    }
    moving
}

/// The view the blocks' vectors draw against, which none of them checks: the room's top-left.
const BLOCKS_VIEW: View = View(Pair { x: 0, y: 0 });

/// What the other parts queue and draw in the blocks' vectors: nothing.
const fn no_others() -> OtherParts {
    OtherParts {
        transfers_before: 0,
        draws: Vec::new(),
    }
}

/// The room's start in a vector's frame, if it gives one: its screens (as they were, if it gives
/// none: a preset room of the same own screens) and its placements.
fn start_room(state: &mut State, frame: &FrameRow) {
    if frame.placements.is_none() && frame.room_screens.is_none() {
        return;
    }
    let screens = frame.room_screens.as_ref().map_or_else(
        || ScreensAtStart::Preset {
            size: state.screens.size,
            own: state.screens.kinds.to_vec(),
        },
        screens_at_start,
    );
    let placements: Vec<Placement> = frame.placements.iter().flatten().map(placement).collect();
    state
        .start_room(&screens, &placements)
        .expect("placements in the room");
}

/// Runs one vector's frame through the model: the room's start first if it gives one, then the
/// frame's step. A vector without a frame is a frame with no requests, whose run isn't paused.
fn run_frame(
    rules: &Rules,
    content: &RoomContent,
    state: &mut State,
    frame: Option<&FrameRow>,
) -> Report {
    let others = no_others();
    let mut given = Frame {
        requests: &[],
        moving: Set::default(),
        run: Run::Runs,
        view: BLOCKS_VIEW,
        others: &others,
    };
    let requests: Vec<Request>;
    if let Some(frame) = frame {
        start_room(state, frame);
        requests = frame.requests.iter().flatten().map(request).collect();
        given.requests = &requests;
        given.moving = moving(frame.she.as_ref());
        if frame.paused.is_some() {
            given.run = Run::Paused;
        }
    }
    state
        .step(rules, content, given)
        .expect("requests in the room")
}

// The drawing frames.

/// A drawing vector's looks, by their labels. The labels are invented ("A01", "E22") and lie past
/// a picture's range, 000 to 3FF (a look, in the spec's Notation), so each label stands for a
/// picture of its own, given in the order the vector first names it: the drawing entries only
/// carry a line's looks, and tell two looks apart only by being equal or not, which this keeps.
type Labels = BTreeMap<String, Look>;

/// Every line a drawing frame gives, in either form.
fn given_lines(frame: &DrawFrameRow) -> impl Iterator<Item = &LineRow> {
    let in_order = frame.draws.iter().flatten().flat_map(|draw| match draw {
        DrawRow::Step(rows) => rows.as_slice(),
        DrawRow::Other(row) => row.lines.as_deref().unwrap_or_default(),
    });
    let by_place = frame
        .draws_by_place
        .iter()
        .flatten()
        .flat_map(|draw| draw.lines.as_deref().unwrap_or_default());
    in_order.chain(by_place)
}

/// Every line a drawing frame's run draws, as this domain's step, in either form.
fn step_lines(frame: &DrawFrameRow) -> impl Iterator<Item = &LineRow> {
    let in_order = frame.draws.iter().flatten().flat_map(|draw| match draw {
        DrawRow::Step(rows) => rows.as_slice(),
        DrawRow::Other(_) => &[],
    });
    let by_place = frame
        .draws_by_place
        .iter()
        .flatten()
        .filter(|draw| draw.other.is_none())
        .flat_map(|draw| draw.lines.as_deref().unwrap_or_default());
    in_order.chain(by_place)
}

fn labels(vector: &DrawingVector) -> Labels {
    let given = vector.frames.iter().flat_map(given_lines);
    let expected = vector
        .after
        .frames
        .iter()
        .flat_map(|frame| frame.drawn.iter().flatten());
    let mut labels = Labels::new();
    for label in given.chain(expected).flat_map(|row| &row.looks) {
        let next = u16::try_from(labels.len()).expect("few labels");
        labels
            .entry(label.clone())
            .or_insert_with(|| Look::unflipped(Picture::new(next).expect("a picture")));
    }
    labels
}

fn labelled(labels: &Labels, label: &str) -> Look {
    labels[label]
}

fn line(labels: &Labels, row: &LineRow) -> Line {
    Line {
        first: cell(row.at),
        direction: direction(&row.way),
        looks: row
            .looks
            .iter()
            .map(|seen| labelled(labels, seen))
            .collect(),
    }
}

fn lines(labels: &Labels, rows: &[LineRow]) -> Vec<Line> {
    rows.iter().map(|row| line(labels, row)).collect()
}

/// A step's draw as a reaction runs it: a reaction on the room's top-left cell whose only step
/// is a show of these lines, each from its cell as an offset from there, its cells becoming air;
/// the reaction's wait runs out in this frame's run. Returns its name and the reaction, and its
/// place.
fn drawing_reaction(labels: &Labels, rows: &[LineRow], number: usize) -> (Reaction, Place) {
    let pattern: Vec<PatternLine> = rows
        .iter()
        .map(|row| PatternLine {
            offset: Pair {
                x: i16::try_from(row.at.0).expect("a line's first column within an offset"),
                y: i16::try_from(row.at.1).expect("a line's first row within an offset"),
            },
            direction: direction(&row.way),
            cells: row
                .looks
                .iter()
                .map(|seen| PatternCell {
                    becomes: Becomes::Air,
                    look: labelled(labels, seen),
                })
                .collect(),
        })
        .collect();
    let reaction = Reaction {
        family: Family::Crumble,
        whole_look: None,
        first_wait: Frames::ONE,
        scripts: enum_map::enum_map! {
            Script::Broken => Program(vec![program::Step::Show {
                shows: pattern.clone(),
                hold: Frames::ONE,
            }]),
            Script::Revealed | Script::Touched => Program(Vec::new()),
        },
    };
    let place = Place::Running(Running {
        reaction: ReactionName(format!("the step at place {number}")),
        script: Script::Broken,
        grows_back_as: None,
        cell: Pair { x: 0, y: 0 },
        cursor: Cursor {
            at: At::Before(StepIndex(0)),
            hold: Frames::ONE,
            counter: None,
        },
    });
    (reaction, place)
}

/// The room's size in cells, reaching every cell of every line a frame's steps draw.
fn drawing_room_size(frame: &DrawFrameRow) -> Pair<usize> {
    step_lines(frame).fold(Pair { x: 1, y: 1 }, |size, row| {
        let length = row.looks.len();
        let (x, y) = (usize::from(row.at.0), usize::from(row.at.1));
        let (last_x, last_y) = match direction(&row.way) {
            Direction::Across => (x.saturating_add(length), y.saturating_add(1)),
            Direction::Down => (x.saturating_add(1), y.saturating_add(length)),
        };
        Pair {
            x: size.x.max(last_x),
            y: size.y.max(last_y),
        }
    })
}

/// A drawing frame's places, the room's content and the other parts' draws, as the frame's run
/// meets them.
struct DrawingRun {
    places: Places,
    content: RoomContent,
    others: OtherParts,
}

impl DrawingRun {
    /// This domain's step at place `number`, drawing `rows`.
    fn step_at(&mut self, labels: &Labels, number: usize, rows: &[LineRow]) {
        let (reaction, place) = drawing_reaction(labels, rows, number);
        if let Place::Running(running) = &place {
            self.content
                .reactions
                .insert(running.reaction.clone(), reaction);
        }
        put(&mut self.places, number, place);
    }

    /// Another part's draw at place `number`.
    fn other_at(&mut self, labels: &Labels, number: usize, transfers: u32, rows: &[LineRow]) {
        self.others.draws.push(OtherDraw {
            place: PlaceNumber::new(number).expect("a place"),
            transfers,
            lines: lines(labels, rows),
        });
    }
}

/// The places, content and other parts' draws of one drawing frame: its `draws` each at its place
/// in the run's order, from place 39 down, a step's draw as a running reaction and another part's
/// as its reaction's place with its draws; or its `draws_by_place` each at the place it names,
/// with the places `holding` another part's reaction.
fn drawing_run(labels: &Labels, frame: &DrawFrameRow) -> DrawingRun {
    let mut run = DrawingRun {
        places: Places::default(),
        content: content(&Reactions::new()),
        others: OtherParts {
            transfers_before: frame.others.unwrap_or(0),
            draws: Vec::new(),
        },
    };
    for (order, draw) in frame.draws.iter().flatten().enumerate() {
        let number = PLACE_COUNT
            .checked_sub(order.saturating_add(1))
            .expect("a draw for each place");
        match draw {
            DrawRow::Step(rows) => run.step_at(labels, number, rows),
            DrawRow::Other(row) => {
                let rows = row.lines.as_deref().unwrap_or_default();
                run.other_at(labels, number, row.transfers.unwrap_or(0), rows);
                put(&mut run.places, number, Place::OtherPart);
            }
        }
    }
    for &number in frame.holding.iter().flatten() {
        put(&mut run.places, number, Place::OtherPart);
    }
    for draw in frame.draws_by_place.iter().flatten() {
        let rows = draw.lines.as_deref().unwrap_or_default();
        if draw.other.is_some() {
            run.other_at(labels, draw.place, draw.transfers.unwrap_or(0), rows);
        } else {
            assert!(draw.transfers.is_none(), "transfers are another part's");
            run.step_at(labels, draw.place, rows);
        }
    }
    run
}

/// Runs one drawing frame through the model, with no requests, against its view. Returns the
/// lines drawn; a frame the model refuses must leave every part of the model as it was.
fn run_drawing_frame(
    rules: &Rules,
    labels: &Labels,
    frame: &DrawFrameRow,
) -> Result<Vec<Line>, Refused> {
    let run = drawing_run(labels, frame);
    let size = drawing_room_size(frame);
    let width = u8::try_from(size.x).expect("a room 1 to 255 cells across");
    let count = size.x.checked_mul(size.y).expect("a room's count of cells");
    let mut state = State {
        cells: RoomCells::new(width, vec![plain(); count]).expect("a room the spec allows"),
        places: run.places,
        screens: screens(None, None),
    };
    let unchanged = state.clone();
    let given = Frame {
        requests: &[],
        moving: Set::default(),
        run: Run::Runs,
        view: View(cell(frame.view)),
        others: &run.others,
    };
    let drawn = state.step(rules, &run.content, given);
    if drawn.is_err() {
        assert_eq!(state, unchanged, "a refused frame changes nothing");
    }
    drawn.map(|report| report.drawn)
}

fn check_drawing(rules: &Rules, vector: &DrawingVector) -> Vec<String> {
    assert_eq!(
        vector.frames.len(),
        vector.after.frames.len(),
        "{}: one drawn per frame",
        vector.id
    );
    let labels = labels(vector);
    let mut out = Vec::new();
    for (number, (frame, expected)) in vector.frames.iter().zip(&vector.after.frames).enumerate() {
        let drawn = run_drawing_frame(rules, &labels, frame);
        let expected = match (&expected.drawn, &expected.refused) {
            (Some(rows), None) => Some(lines(&labels, rows)),
            (None, Some(True)) => None,
            _ => panic!("{}: a frame is drawn or refused", vector.id),
        };
        differ(
            &format!("frame {number} drawn"),
            &drawn.ok(),
            &expected,
            &mut out,
        );
    }
    out
}

// The motion vectors.

fn slope_shape(row: &SlopeRow) -> SlopeShape {
    match row {
        SlopeRow::Square(row) => {
            let [upper_left, upper_right, lower_left, lower_right] = row.square;
            SlopeShape::Square([[upper_left, upper_right], [lower_left, lower_right]])
        }
        SlopeRow::Surface(row) => SlopeShape::Surface {
            depths: row
                .depths
                .map(|depth| SurfaceDepth::new(depth).expect("a depth, 0 to 31")),
            factor: SlopeFactor(row.factor),
        },
    }
}

/// A motion vector's room content: its reactions, its doors, and its slope shapes, numbered from
/// 0 in their names' order; with the numbers by the names.
fn motion_content(
    reactions: &Reactions,
    room: &MotionRoomRow,
) -> (RoomContent, BTreeMap<String, ShapeNumber>) {
    let mut content = content(reactions);
    content.doors = room
        .doors
        .iter()
        .flatten()
        .map(|&leads| {
            if leads {
                DoorLeads::ToAnotherRoom
            } else {
                DoorLeads::Nowhere
            }
        })
        .collect();
    let mut shapes = BTreeMap::new();
    for (number, (name, row)) in room.slopes.iter().flatten().enumerate() {
        let number = u8::try_from(number).expect("few shapes");
        shapes.insert(
            name.clone(),
            ShapeNumber::new(number).expect("a shape, 0 to 31"),
        );
        content.slopes.0[usize::from(number)] = slope_shape(row);
    }
    (content, shapes)
}

fn span(row: &AskRow) -> BodySpan {
    BodySpan {
        first: SpanStart::new(cell(row.at)).expect("a first cell, each 0 to 4,095"),
        way: span_way(&row.way),
        length: num::NonZeroU16::new(row.cells.unwrap_or(1)).expect("a span of 1 or more cells"),
    }
}

fn depths(row: [u8; 16]) -> [num::Wrapping<u16>; 16] {
    row.map(|depth| num::Wrapping(u16::from(depth)))
}

fn met(row: &MetRow) -> CellMet {
    let block = match row {
        MetRow::Word(word) => match word.as_str() {
            "Air" => Block::Air,
            "Solid" => Block::Solid,
            "Answered" => Block::Answered,
            "Outside" => return CellMet::Outside,
            other => panic!("unknown meets {other}"),
        },
        MetRow::Stepped(row) => {
            let [upper_left, upper_right, lower_left, lower_right] = row.stepped;
            Block::Stepped([[upper_left, upper_right], [lower_left, lower_right]])
        }
        MetRow::Floor(row) => Block::Slope(Slope {
            faces: SlopeFaces::Floor,
            depth: depths(row.floor),
            factor: SlopeFactor(row.factor),
        }),
        MetRow::Ceiling(row) => Block::Slope(Slope {
            faces: SlopeFaces::Ceiling,
            depth: depths(row.ceiling),
            factor: SlopeFactor(row.factor),
        }),
        MetRow::StandsFor(row) => Block::StandsFor(match &row.stands_for {
            StandsForTarget::Cell((x, y)) => {
                Some(GridCell::new(*x, *y).expect("a cell of the grid"))
            }
            StandsForTarget::Word(word) if word == "None" => None,
            StandsForTarget::Word(other) => panic!("unknown stands_for {other}"),
        }),
    };
    CellMet::Room(block)
}

fn check_motion(reactions: &Reactions, vector: &MotionVector) -> Vec<String> {
    let room = &vector.room;
    let (content, shapes) = motion_content(reactions, room);
    let names = Names { reactions, shapes };
    let size = Pair {
        x: usize::from(room.width),
        y: usize::from(room.height),
    };
    let cells = room_cells(&names, &room.cells, size);
    assert_eq!(
        vector.asks.len(),
        vector.after.meets.len(),
        "{}: one meets per ask",
        vector.id
    );
    let mut out = Vec::new();
    for (number, (ask, expected)) in vector.asks.iter().zip(&vector.after.meets).enumerate() {
        let actual = cells.meets(&content, span(ask));
        let expected: Vec<CellMet> = expected.iter().map(met).collect();
        differ(&format!("ask {number} meets"), &actual, &expected, &mut out);
    }
    out
}

// The comparison.

fn differ<T: PartialEq + Debug>(field: &str, actual: &T, expected: &T, out: &mut Vec<String>) {
    if actual != expected {
        out.push(format!(
            "  {field}: expected {expected:?}\n  {field}:   actual {actual:?}"
        ));
    }
}

fn differ_cells(actual: &RoomCells, expected: &RoomCells, out: &mut Vec<String>) {
    let width = usize::from(actual.width());
    for (count, (got, want)) in actual.cells().iter().zip(expected.cells()).enumerate() {
        let at = (count.checked_rem(width), count.checked_div(width));
        differ(&format!("cell {at:?}"), got, want, out);
    }
}

fn check(rules: &Rules, reactions: &Reactions, vector: &Vector) -> Vec<String> {
    let mut state = before(reactions, vector);
    let report = run_frame(
        rules,
        &content(reactions),
        &mut state,
        vector.frame.as_ref(),
    );
    let (expected, expected_report) = after(reactions, vector);
    let mut out = Vec::new();
    differ_cells(&state.cells, &expected.cells, &mut out);
    for (number, (got, want)) in state.places.0.iter().zip(&expected.places.0).enumerate() {
        differ(&format!("place {number}"), got, want, &mut out);
    }
    differ("screens", &state.screens, &expected.screens, &mut out);
    differ(
        "answers",
        &report.answers,
        &expected_report.answers,
        &mut out,
    );
    differ(
        "written",
        &report.written,
        &expected_report.written,
        &mut out,
    );
    differ("sounds", &report.sounds, &expected_report.sounds, &mut out);
    differ(
        "saved and loaded",
        &saved_and_loaded(&state),
        &state,
        &mut out,
    );
    out
}

/// The state saved, as the game holds it, and loaded back.
fn saved_and_loaded(state: &State) -> State {
    #[derive(serde::Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Saved {
        state: State,
    }
    let text = toml::to_string(&Saved {
        state: state.clone(),
    })
    .expect("the state saves");
    toml::from_str::<Saved>(&text)
        .expect("a saved state loads")
        .state
}

#[test]
fn every_vector_passes() {
    let file = parse();
    let reactions = reactions(&file);
    let mut failures = Vec::new();
    for vector in &file.vector {
        let id = vector.id();
        assert_eq!(vector.source(), "constructed", "{id}: unknown source");
        let rules = rules(vector.rules());
        let differences = match vector {
            VectorRow::Blocks(vector) => check(&rules, &reactions, vector),
            VectorRow::Drawing(vector) => check_drawing(&rules, vector),
            VectorRow::Motion(vector) => check_motion(&reactions, vector),
        };
        if !differences.is_empty() {
            failures.push(format!("{id}\n{}", differences.join("\n")));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} vectors fail:\n{}",
        failures.len(),
        file.vector.len(),
        failures.join("\n")
    );
}
