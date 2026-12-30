#![cfg(test)]

use std::collections::BTreeMap;
use std::fmt::{Debug, Formatter};

use core::num;

use serde::Deserialize;
use sound::{CueId, EffectOccasion, EffectOffer};
use tilemap::block_program::{
    Becomes, Blocks, ContentRefusal, Direction, LookReplacement, LookSlot, OwnStep, PatternCell,
    PatternLine, Reaction, content_frames,
};
use tilemap::{
    Answer, Bodies, Change, DoorExits, DoorLeads, DrawLimits, Family, FirstStep, Frame, HitBy,
    HitRule, Line, MarkedNothing, Meeting, Motion, MotionRefusal, OtherDraw, OtherParts,
    PLACE_COUNT, Place, PlaceNumber, Placement, Places, Refused, Report, Request, RoomCells,
    RoomContent, RoomWorld, Row, Rules, Run, Running, SCREEN_COUNT, ScreenChange, Screens,
    ScreensAtStart, ScreensSize, Script, ScrollReaction, SlopeShape, SpanWay, Start, Starter,
    State, SurfaceDepth, TouchRule, Touched, View,
};
use types::program::{self, At, Cursor, Frames, Program, StepIndex};
use types::room_cell::{
    CellKind, DoorMark, DoorPlace, Inside, Mark, MarkMeaning, OtherMetAs, ReactingBody,
    ReactingKind, ReactingMark, ReactionName, ReactsTo, RoomCell, RoomMarkFlag, SlopeMark,
    StandInWay,
};
use types::{
    Block, Flip, GridCell, Heading, InsidePoint, Look, MetAs, Pair, Picture, ScreenKind, Set,
    Slope, SlopeFaces, SlopeFactor, Span, SpanLength, Way, World,
};
use vector_file::NonEmpty;

pub mod support {
    pub mod authored;
}
use support::authored;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct VectorPoint<T> {
    x: T,
    y: T,
}

impl<T: Debug> Debug for VectorPoint<T> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_tuple("")
            .field(&self.x)
            .field(&self.y)
            .finish()
    }
}

impl<T> VectorPoint<T> {
    fn pair(self) -> Pair<T> {
        let Self { x, y } = self;
        Pair { x, y }
    }
}

impl<T> From<Pair<T>> for VectorPoint<T> {
    fn from(Pair { x, y }: Pair<T>) -> Self {
        Self { x, y }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    reaction: BTreeMap<String, ReactionRow>,
    vector: NonEmpty<VectorRow>,
    look_rejection: NonEmpty<LookRejectionRow>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum VectorRow {
    Blocks(Box<Vector>),
    Drawing(Box<DrawingVector>),
    Motion(Box<MotionVector>),
    Authored(authored::Authored),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReactionRow {
    family: String,
    look: Option<Picture>,
    first_wait: Frames,
    broken: Option<Vec<StepRow>>,
    touched: Option<Vec<StepRow>>,
    revealed: Option<Vec<StepRow>>,
    #[serde(default)]
    look_overrides: Vec<ReplacementRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplacementRow {
    script: String,
    step: usize,
    line: usize,
    cell: usize,
    look: Look,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LookRejectionRow {
    id: String,
    reaction: String,
    look_overrides: Vec<ReplacementRow>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StepRow {
    Sound(SoundRow),
    Show(ShowRow),
    ShowLines(ShowLinesRow),
    Action(StepAction),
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
    show: Vec<ShownCell>,
    frames: Frames,
}

#[derive(Deserialize)]
struct ShownCell {
    x: i16,
    y: i16,
    to: String,
    seen: Look,
}

#[derive(Deserialize)]
struct LineCell {
    to: String,
    seen: Look,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShowLinesRow {
    show_lines: Vec<PatternLineRow>,
    frames: Frames,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PatternLineRow {
    offset: VectorPoint<i16>,
    direction: Direction,
    cells: Vec<LineCell>,
}

#[derive(Deserialize)]
enum StepAction {
    Regrow,
    End,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    entries: Vec<String>,
    rules: Option<RulesRow>,
    before: Before,
    frame: Option<FrameRow>,
    after: After,
}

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MarkedNothingRows {
    bomb: Option<RuleRow>,
    crumble: Option<RuleRow>,
    shot: Option<RuleRow>,
}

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
    Named(String),
    Motions(Vec<String>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleHit {
    by: Vec<String>,
    on: String,
    start: Option<RuleStart>,
}

#[derive(Debug, PartialEq, Deserialize)]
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
    trailing_screens: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    cells: Vec<CellRow>,
    places: Vec<PlaceRow>,
    other_parts: Option<Vec<usize>>,
    held_until_run: Option<Vec<usize>>,
    screens: Option<Vec<String>>,
    trailing_screens: Option<String>,
    answers: Option<Vec<String>>,
    written: Option<Vec<VectorPoint<u16>>>,
    sounds: Option<Vec<SoundRow>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CellRow {
    at: VectorPoint<u16>,
    kind: String,
    look: Option<Look>,
    reaction: Option<String>,
    mark: Option<String>,
    met_as: Option<String>,
    inside: Option<String>,
    number: Option<u8>,
    reach: Option<i8>,
    door: Option<u16>,
    flag: Option<RoomMarkFlag>,
    shape: Option<String>,
    flip: Option<Flip>,
    spare: Option<RoomMarkFlag>,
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
    cell: VectorPoint<u16>,
    next: usize,
    wait: u16,
    remembers: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScrollRow {
    place: usize,
    scroll: Vec<ChangeRow>,
    cell: VectorPoint<u16>,
    touched: Option<Touched>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangeRow {
    screen: VectorPoint<u16>,
    becomes: String,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameRow {
    moving: Option<Vec<Motion>>,
    requests: Option<Vec<RequestRow>>,
    run: Option<Run>,
    placements: Option<Vec<PlacementRow>>,
    room_screens: Option<RoomScreensRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomScreensRow {
    across: u8,
    down: u8,
    table: Option<String>,
    preset: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RequestRow {
    Inside(InsideRow),
    Touch(TouchRow),
    Hit(HitRow),
    Other(OtherPart),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InsideRow {
    inside: VectorPoint<u16>,
    point: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TouchRow {
    touch: VectorPoint<u16>,
    way: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HitRow {
    hit: VectorPoint<u16>,
    by: String,
}

#[derive(Deserialize)]
enum OtherPart {
    OtherPart,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PlacementRow {
    Scroll(ScrollPlacementRow),
    StandIn(StandInRow),
    Other(OtherPart),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScrollPlacementRow {
    scroll: Vec<ChangeRow>,
    cell: VectorPoint<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StandInRow {
    stand_in: String,
    reach: i8,
    cell: VectorPoint<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawingVector {
    id: String,
    source: String,
    entries: Vec<String>,
    rules: Option<RulesRow>,
    frames: NonEmpty<DrawCheck>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawCheck {
    frame: DrawFrameRow,
    after: DrawnRow,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawFrameRow {
    view: VectorPoint<u16>,
    others: Option<u32>,
    draws: Option<Vec<DrawRow>>,
    holding: Option<Vec<usize>>,
    draws_by_place: Option<Vec<PlacedDrawRow>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacedDrawRow {
    place: usize,
    source: Option<OtherPart>,
    transfers: Option<u32>,
    lines: Option<Vec<LineRow>>,
}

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
    at: VectorPoint<u16>,
    way: Direction,
    looks: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum DrawnRow {
    Drawn(DrawnLines),
    Refused(DrawRefusal),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawnLines {
    drawn: Vec<LineRow>,
}

#[derive(Deserialize)]
enum DrawRefusal {
    Refused,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MotionVector {
    id: String,
    source: String,
    entries: Vec<String>,
    room: MotionRoomRow,
    asks: NonEmpty<MotionCheck>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MotionCheck {
    ask: AskRow,
    meets: NonEmpty<MetRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MotionRoomRow {
    width: u8,
    height: u16,
    doors: Option<Vec<DoorLeads>>,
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
    square: [types::Quarter; 4],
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
    at: RecordedCell,
    way: SpanWay,
    cells: Option<SpanLength>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "VectorPoint<u16>")]
struct RecordedCell {
    cell: GridCell,
}

impl TryFrom<VectorPoint<u16>> for RecordedCell {
    type Error = types::ShapeError;

    fn try_from(at: VectorPoint<u16>) -> Result<Self, Self::Error> {
        GridCell::try_from(at.pair()).map(|cell| Self { cell })
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum MetRow {
    Word(MetWord),
    Stepped(SteppedRow),
    Floor(FloorRow),
    Ceiling(CeilingRow),
    StandsFor(StandsForRow),
}

#[derive(Deserialize)]
enum MetWord {
    Air,
    Solid,
    Answered,
    Outside,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SteppedRow {
    stepped: [types::Quarter; 4],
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
    Cell(RecordedCell),
    Word(NoTarget),
}

#[derive(Deserialize)]
enum NoTarget {
    None,
}

#[derive(Deserialize)]
enum ByBody {
    ByBody,
}

fn parse() -> VectorFile {
    let file: VectorFile = vector_file::load("world-blocks").expect("the vector file reads");
    let ids: Vec<&str> = file.vector.iter().map(VectorRow::id).collect();
    let duplicates: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|&id| ids.iter().filter(|&&other| other == id).count() > 1)
        .collect();
    assert_eq!(duplicates, Vec::<&str>::new(), "duplicate vector ids");
    file
}

impl VectorRow {
    fn blocks(&self) -> Option<&Vector> {
        match self {
            Self::Blocks(vector) => Some(vector),
            Self::Drawing(_) | Self::Motion(_) | Self::Authored(_) => None,
        }
    }

    fn authored(&self) -> Option<&authored::Authored> {
        match self {
            Self::Authored(vector) => Some(vector),
            Self::Blocks(_) | Self::Drawing(_) | Self::Motion(_) => None,
        }
    }

    fn id(&self) -> &str {
        match self {
            Self::Blocks(vector) => &vector.id,
            Self::Drawing(vector) => &vector.id,
            Self::Motion(vector) => &vector.id,
            Self::Authored(vector) => vector.id(),
        }
    }

    fn source(&self) -> &str {
        match self {
            Self::Blocks(vector) => &vector.source,
            Self::Drawing(vector) => &vector.source,
            Self::Motion(vector) => &vector.source,
            Self::Authored(vector) => vector.source(),
        }
    }

    fn rules(&self) -> Option<&RulesRow> {
        match self {
            Self::Blocks(vector) => vector.rules.as_ref(),
            Self::Drawing(vector) => vector.rules.as_ref(),
            Self::Motion(_) | Self::Authored(_) => None,
        }
    }
}

fn family(name: &str) -> Family {
    known(
        "family",
        name,
        match name {
            "Bomb" => Some(Family::Bomb),
            "Crumble" => Some(Family::Crumble),
            "PowerBomb" => Some(Family::PowerBomb),
            "Shot" => Some(Family::Shot),
            "Speed" => Some(Family::Speed),
            "SuperMissile" => Some(Family::SuperMissile),
            _ => None,
        },
    )
}

fn met_as(name: &str) -> MetAs {
    known(
        "met_as",
        name,
        match name {
            "Bomb" => Some(MetAs::Bomb),
            "Crumble" => Some(MetAs::Crumble),
            "Shot" => Some(MetAs::Shot),
            _ => None,
        },
    )
}

fn script(name: &str) -> Script {
    known(
        "script",
        name,
        match name {
            "broken" => Some(Script::Broken),
            "revealed" => Some(Script::Revealed),
            "touched" => Some(Script::Touched),
            _ => None,
        },
    )
}

fn reacting_kind(name: &str) -> Option<ReactingKind> {
    match name {
        "BombAir" => Some(ReactingKind {
            reacts_to: ReactsTo::Bombs,
            body: ReactingBody::Air,
        }),
        "BombBlock" => Some(ReactingKind {
            reacts_to: ReactsTo::Bombs,
            body: ReactingBody::Block,
        }),
        "ShotAir" => Some(ReactingKind {
            reacts_to: ReactsTo::Shots,
            body: ReactingBody::Air,
        }),
        "ShotBlock" => Some(ReactingKind {
            reacts_to: ReactsTo::Shots,
            body: ReactingBody::Block,
        }),
        "TouchAir" => Some(ReactingKind {
            reacts_to: ReactsTo::Touches,
            body: ReactingBody::Air,
        }),
        "TouchBlock" => Some(ReactingKind {
            reacts_to: ReactsTo::Touches,
            body: ReactingBody::Block,
        }),
        _ => None,
    }
}

fn kind(name: &str) -> CellKind {
    match reacting_kind(name) {
        Some(reacting) => CellKind::Reacting(reacting),
        None => plain_kind(name),
    }
}

fn plain_kind(name: &str) -> CellKind {
    known(
        "kind",
        name,
        match name {
            "Air" => Some(CellKind::Air),
            "AirWithSpikes" => Some(CellKind::AirWithSpikes),
            "Door" => Some(CellKind::Door),
            "GrappleBlock" => Some(CellKind::GrappleBlock),
            "PlainAir" => Some(CellKind::PlainAir),
            "Slope" => Some(CellKind::Slope),
            "Solid" => Some(CellKind::Solid),
            "Spikes" => Some(CellKind::Spikes),
            "StandInAcross" => Some(CellKind::StandIn(StandInWay::Across)),
            "StandInDown" => Some(CellKind::StandIn(StandInWay::Down)),
            _ => None,
        },
    )
}

fn becomes(name: &str) -> Becomes {
    known(
        "pattern cell",
        name,
        match name {
            "Air" => Some(Becomes::Air),
            "BombBlock" => Some(Becomes::Block(ReactsTo::Bombs)),
            "ShotBlock" => Some(Becomes::Block(ReactsTo::Shots)),
            "TouchBlock" => Some(Becomes::Block(ReactsTo::Touches)),
            "StandInAcross" => Some(Becomes::StandIn(StandInWay::Across)),
            "StandInDown" => Some(Becomes::StandIn(StandInWay::Down)),
            _ => None,
        },
    )
}

fn remembers(name: &str) -> ReactingKind {
    known("remembers", name, reacting_kind(name))
}

fn known<T>(what: &str, name: &str, found: Option<T>) -> T {
    assert_eq!(
        found.as_ref().map(|_| name),
        Some(name),
        "unknown {what} {name}"
    );
    found.expect("a known name")
}

fn screen_kind(name: char) -> ScreenKind {
    known(
        "screen",
        &name.to_string(),
        match name {
            'C' => Some(ScreenKind::Closed),
            'O' => Some(ScreenKind::Open),
            'S' => Some(ScreenKind::Short),
            _ => None,
        },
    )
}

fn screen_kind_named(name: &str) -> ScreenKind {
    known(
        "screen kind",
        name,
        match name {
            "Closed" => Some(ScreenKind::Closed),
            "Open" => Some(ScreenKind::Open),
            "Short" => Some(ScreenKind::Short),
            _ => None,
        },
    )
}

fn point(name: &str) -> InsidePoint {
    known(
        "point",
        name,
        match name {
            "Top" => Some(InsidePoint::Top),
            "Centre" => Some(InsidePoint::Centre),
            "Bottom" => Some(InsidePoint::Bottom),
            _ => None,
        },
    )
}

fn way(name: &str) -> Way {
    known(
        "way",
        name,
        match name {
            "Down" => Some(Way::Move(Heading::Down)),
            "Left" => Some(Way::Move(Heading::Left)),
            "Look" => Some(Way::Look),
            "Right" => Some(Way::Move(Heading::Right)),
            "Up" => Some(Way::Move(Heading::Up)),
            _ => None,
        },
    )
}

fn hit_by(name: &str) -> HitBy {
    known(
        "hit",
        name,
        match name {
            "Beam" => Some(HitBy::Beam),
            "Bomb" => Some(HitBy::Bomb),
            "Grapple" => Some(HitBy::Grapple),
            "Missile" => Some(HitBy::Missile),
            "PowerBomb" => Some(HitBy::PowerBomb),
            "SuperMissile" => Some(HitBy::SuperMissile),
            _ => None,
        },
    )
}

fn motion(name: &str) -> Motion {
    known(
        "motion",
        name,
        match name {
            "Dashing" => Some(Motion::Dashing),
            "Shinesparking" => Some(Motion::Shinesparking),
            "ScrewAttacking" => Some(Motion::ScrewAttacking),
            _ => None,
        },
    )
}

fn first_step(name: &str) -> FirstStep {
    known(
        "from",
        name,
        match name {
            "First" => Some(FirstStep::First),
            "PastSound" => Some(FirstStep::PastLeadingSound),
            _ => None,
        },
    )
}

fn change(name: &str) -> Change {
    known(
        "change",
        name,
        match name {
            "Plain" => Some(Change::StopsReacting),
            "Air" => Some(Change::BecomesAir),
            "AsItIs" => Some(Change::Stays),
            _ => None,
        },
    )
}

fn bodies(name: &str) -> Bodies {
    known(
        "on",
        name,
        match name {
            "Both" => Some(Bodies::Either),
            "Block" => Some(Bodies::BlockOnly),
            _ => None,
        },
    )
}

fn answer(name: &str) -> Answer {
    known(
        "answer",
        name,
        match name {
            "Air" => Some(Answer::Air),
            "Solid" => Some(Answer::Solid),
            "Other" => Some(Answer::Other),
            _ => None,
        },
    )
}

fn stand_in(name: &str) -> StandInWay {
    known(
        "stand-in",
        name,
        match name {
            "Across" => Some(StandInWay::Across),
            "Down" => Some(StandInWay::Down),
            _ => None,
        },
    )
}

fn frames(count: u16) -> Frames {
    content_frames(count).expect("frames within the content's bound, 1 to 32,767")
}

fn sample_offer(row: &SoundRow) -> EffectOffer {
    known(
        "invented sound pair",
        &format!("{} / {}", row.sound, row.queue_limit),
        match (row.sound.as_str(), row.queue_limit) {
            ("Crack", 2) => Some(EffectOffer::new(
                CueId::BlockCrumbles,
                EffectOccasion::BombBlock,
            )),
            ("Pop", 4) => Some(EffectOffer::new(
                CueId::BlockCrumbles,
                EffectOccasion::SuperMissileBlock,
            )),
            ("Shatter", 5) => Some(EffectOffer::usual(CueId::BlockBreaks)),
            _ => None,
        },
    )
}

fn pattern_cell(to: &str, look: Look) -> PatternCell {
    PatternCell {
        becomes: becomes(to),
        look,
    }
}

impl PatternLineRow {
    fn line(&self) -> PatternLine {
        PatternLine {
            offset: self.offset.pair(),
            direction: self.direction,
            cells: self
                .cells
                .iter()
                .map(|cell| pattern_cell(&cell.to, cell.seen))
                .collect(),
        }
    }
}

fn step(row: &StepRow) -> program::Step<Blocks> {
    match row {
        StepRow::Sound(sound) => program::Step::Signal(sample_offer(sound)),
        StepRow::Show(shown) => program::Step::Show {
            shows: shown
                .show
                .iter()
                .map(|cell| PatternLine {
                    offset: Pair {
                        x: cell.x,
                        y: cell.y,
                    },
                    direction: Direction::Across,
                    cells: Vec::from([pattern_cell(&cell.to, cell.seen)]),
                })
                .collect(),
            hold: shown.frames,
        },
        StepRow::ShowLines(lines) => program::Step::Show {
            shows: lines.show_lines.iter().map(PatternLineRow::line).collect(),
            hold: lines.frames,
        },
        StepRow::Action(StepAction::Regrow) => program::Step::Family(OwnStep::Regrow),
        StepRow::Action(StepAction::End) => program::Step::End,
    }
}

fn steps(rows: Option<&Vec<StepRow>>) -> Program<Blocks> {
    Program(
        rows.map(|steps| steps.iter().map(step).collect())
            .unwrap_or_default(),
    )
}

impl ReplacementRow {
    fn replacement(&self) -> LookReplacement {
        LookReplacement {
            slot: LookSlot {
                script: script(&self.script),
                step: StepIndex(self.step),
                line: self.line,
                cell: self.cell,
            },
            look: self.look,
        }
    }
}

impl ReactionRow {
    fn rows(&self) -> Reaction {
        Reaction {
            family: family(&self.family),
            whole_look: self.look,
            first_wait: self.first_wait,
            scripts: enum_map::EnumMap::from_array([
                steps(self.broken.as_ref()),
                steps(self.revealed.as_ref()),
                steps(self.touched.as_ref()),
            ]),
        }
    }

    fn admitted(&self, name: &str) -> Reaction {
        let admitted = self.admit(&self.look_overrides);
        assert_eq!(
            admitted.as_ref().err(),
            None,
            "{name}: imported reaction refused"
        );
        admitted.expect("an admitted reaction")
    }

    fn admit(&self, replacements: &[ReplacementRow]) -> Result<Reaction, ContentRefusal> {
        self.rows()
            .admit(replacements.iter().map(ReplacementRow::replacement))
    }
}

fn reactions(file: &VectorFile) -> BTreeMap<ReactionName, Reaction> {
    file.reaction
        .iter()
        .map(|(name, row)| (ReactionName(name.clone()), row.admitted(name)))
        .collect()
}

fn content(reactions: &BTreeMap<ReactionName, Reaction>) -> RoomContent {
    RoomContent {
        reactions: reactions.clone(),
        doors: DoorExits::empty(),
    }
}

fn family_act(start: Option<&RuleStart>) -> Start {
    let initial = start.expect("a family's touch and hits each give a start");
    Start {
        script: script(&initial.script),
        from: first_step(&initial.from),
        change: change(&initial.change),
    }
}

fn marked_nothing_act(start: Option<&RuleStart>) -> MarkedNothing {
    assert_eq!(start, None, "a row of marked_nothing has no start");
    MarkedNothing::HoldUntilRun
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
        RuleTouch::ByBody(ByBody::ByBody) => TouchRule::ByBody,
        RuleTouch::Reacts(reacts) => TouchRule::Reacts {
            when: starter(&reacts.when),
            act: act(reacts.start.as_ref()),
        },
    }
}

fn adjusted<K, A: Clone>(
    defaults: Row<K, A>,
    given: Option<&RuleRow>,
    act: impl Fn(Option<&RuleStart>) -> A,
) -> Row<K, A> {
    let Some(supplied) = given else {
        return defaults;
    };
    let touch = match &supplied.touch {
        Some(touch) => touch_rule(touch, &act),
        None => defaults.touch,
    };
    let hits = match &supplied.hits {
        Some(hits) => hits
            .iter()
            .map(|hit| HitRule {
                by: hit.by.iter().map(|by| hit_by(by)).collect(),
                on: bodies(&hit.on),
                act: act(hit.start.as_ref()),
            })
            .collect(),
        None => defaults.hits,
    };
    Row {
        member: defaults.member,
        touch,
        hits,
    }
}

impl RulesRow {
    fn family_override(&self, family: Family) -> Option<&RuleRow> {
        match family {
            Family::Bomb => &self.bomb,
            Family::Crumble => &self.crumble,
            Family::PowerBomb => &self.power_bomb,
            Family::Shot => &self.shot,
            Family::Speed => &self.speed,
            Family::SuperMissile => &self.super_missile,
        }
        .as_ref()
    }
}

impl MarkedNothingRows {
    fn adjusted(
        &self,
        contact: MetAs,
        row: Row<MetAs, MarkedNothing>,
    ) -> Row<MetAs, MarkedNothing> {
        adjusted(row, self.contact_override(contact), marked_nothing_act)
    }

    fn contact_override(&self, contact: MetAs) -> Option<&RuleRow> {
        match contact {
            MetAs::Bomb => &self.bomb,
            MetAs::Crumble => &self.crumble,
            MetAs::Shot => &self.shot,
        }
        .as_ref()
    }
}

fn rules(given: Option<&RulesRow>) -> Rules {
    let defaults = Rules::default();
    let Some(supplied) = given else {
        return defaults;
    };
    let DrawLimits {
        row: row_limit,
        crossing_row,
        column,
        buffer_blocks,
    } = defaults.limits;
    let families = defaults
        .families
        .map(|family, row| adjusted(row, supplied.family_override(family), family_act));
    let marked_nothing = match &supplied.marked_nothing {
        Some(authored) => defaults
            .marked_nothing
            .map(|contact, row| authored.adjusted(contact, row)),
        None => defaults.marked_nothing,
    };
    Rules {
        families,
        marked_nothing,
        limits: DrawLimits {
            row: supplied.row.unwrap_or(row_limit),
            crossing_row: supplied.crossing_row.unwrap_or(crossing_row),
            column: supplied.column.unwrap_or(column),
            buffer_blocks: supplied.buffer_blocks.unwrap_or(buffer_blocks),
        },
    }
}

fn named(reactions: &BTreeMap<ReactionName, Reaction>, name: &str) -> ReactionName {
    let reaction_name = ReactionName(name.to_owned());
    assert_ne!(
        reactions.get(&reaction_name),
        None,
        "unknown reaction {}",
        reaction_name.0
    );
    reaction_name
}

struct Names {
    reactions: BTreeMap<ReactionName, Reaction>,
    shapes: BTreeMap<String, SlopeShape>,
}

#[derive(Debug, PartialEq)]
struct UnknownMark;

fn meaning(names: &Names, row: &CellRow) -> Option<MarkMeaning> {
    let read = read_meaning(names, row);
    assert_eq!(
        read.as_ref().err(),
        None,
        "a reacting mark the format doesn't give at {:?}",
        row.at
    );
    read.ok().flatten()
}

fn read_meaning(names: &Names, row: &CellRow) -> Result<Option<MarkMeaning>, UnknownMark> {
    match (
        row.reaction.as_deref(),
        row.mark.as_deref(),
        row.met_as.as_deref(),
    ) {
        (Some(name), None, None) => Ok(Some(MarkMeaning::Reaction(named(&names.reactions, name)))),
        (None, Some("Scroll"), None) => Ok(Some(MarkMeaning::Scroll)),
        (None, Some("Nothing"), Some(family)) => Ok(Some(MarkMeaning::Nothing(met_as(family)))),
        (None, Some("Inert"), None) => Ok(Some(MarkMeaning::Inert)),
        (None, Some("Other"), None) => Ok(Some(MarkMeaning::Other(OtherMetAs::NoFamily))),
        (None, Some("Other"), Some("Crumble")) => Ok(Some(MarkMeaning::Other(OtherMetAs::Crumble))),
        (None, None, None) => Ok(None),
        _ => Err(UnknownMark),
    }
}

fn inside(name: Option<&str>) -> Inside {
    match name {
        None => Inside::HoldsNoPlace,
        Some(other) => known(
            "inside",
            other,
            match other {
                "HoldsPlace" => Some(Inside::HoldsPlace),
                _ => None,
            },
        ),
    }
}

fn slope_mark(names: &Names, row: &CellRow) -> Option<Mark> {
    let shape = row.shape.as_deref()?;
    Some(Mark::Slope(SlopeMark {
        geometry: names
            .shapes
            .get(shape)
            .expect("a slope shape the vector names")
            .oriented(row.flip.unwrap_or(Flip::None)),
        flag: row.spare.unwrap_or(RoomMarkFlag::Clear),
    }))
}

fn check_mark_fields(row: &CellRow, meaning: Option<&MarkMeaning>) {
    assert_eq!(
        row.flag.filter(|_| row.door.is_none()),
        None,
        "a flag is a door's, at {:?}",
        row.at
    );
    assert_eq!(
        row.flip.filter(|_| row.shape.is_none()),
        None,
        "a flip and a spare are a slope's, at {:?}",
        row.at
    );
    assert_eq!(
        row.spare.filter(|_| row.shape.is_none()),
        None,
        "a flip and a spare are a slope's, at {:?}",
        row.at
    );
    assert_eq!(
        row.inside.as_deref().filter(|_| meaning.is_none()),
        None,
        "inside is a reacting mark's, at {:?}",
        row.at
    );
}

fn mark(names: &Names, row: &CellRow) -> Mark {
    let given = given_mark(names, row);
    assert_ne!(
        given, None,
        "a cell's mark the format doesn't give at {:?}",
        row.at
    );
    given.unwrap()
}

fn given_mark(names: &Names, row: &CellRow) -> Option<Mark> {
    let number = row.number.unwrap_or(0);
    let meaning = meaning(names, row);
    check_mark_fields(row, meaning.as_ref());
    match (meaning, row.reach, row.door, row.shape.as_deref()) {
        (Some(means), None, None, None) => Some(Mark::Reacting(ReactingMark {
            number,
            means,
            inside: inside(row.inside.as_deref()),
        })),
        (None, Some(reach), None, None) => Some(Mark::Reach(reach)),
        (None, None, Some(door), None) => Some(Mark::Door(DoorMark {
            door: DoorPlace(door),
            flag: row.flag.unwrap_or(RoomMarkFlag::Clear),
        })),
        (None, None, None, Some(_)) => Some(slope_mark(names, row).expect("a slope's shape")),
        (None, None, None, None) => Some(Mark::Number(number)),
        _ => None,
    }
}

fn room_cell(names: &Names, row: &CellRow) -> RoomCell {
    let cell = RoomCell {
        kind: kind(&row.kind),
        mark: mark(names, row),
        look: row.look.unwrap_or_default(),
    };
    if let Mark::Reacting(reacting) = &cell.mark {
        assert_ne!(
            (&reacting.means, &reacting.inside),
            (&MarkMeaning::Scroll, &Inside::HoldsPlace),
            "a scroll cell holding a place when she is inside it at {:?}",
            row.at
        );
    }
    cell
}

fn plain() -> RoomCell {
    RoomCell {
        kind: CellKind::Air,
        mark: Mark::Number(0),
        look: Look::default(),
    }
}

fn room_cells(names: &Names, rows: &[CellRow], size: Pair<usize>) -> RoomCells {
    let width = u8::try_from(size.x).expect("a room 1 to 255 cells across");
    let count = size.x.checked_mul(size.y).expect("a room's count of cells");
    let mut cells = RoomCells::new(width, Vec::from_iter(std::iter::repeat_n(plain(), count)))
        .expect("a room the spec allows");
    for row in rows {
        let _ = cells
            .replace(row.at.pair(), room_cell(names, row))
            .expect("in the room");
    }
    cells
}

fn room_size(vector: &Vector) -> Pair<usize> {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    let cells = vector.before.cells.iter().chain(&vector.after.cells);
    let last = cells.fold(Pair { x: 0, y: 0 }, |last, row| Pair {
        x: last.x.max(row.at.x),
        y: last.y.max(row.at.y),
    });
    Pair {
        x: usize::from(last.x).saturating_add(1),
        y: usize::from(last.y).saturating_add(1),
    }
}

fn changes(rows: &[ChangeRow]) -> Vec<ScreenChange> {
    rows.iter()
        .map(|row| ScreenChange {
            screen: row.screen.pair(),
            becomes: screen_kind_named(&row.becomes),
        })
        .collect()
}

fn running(reactions: &BTreeMap<ReactionName, Reaction>, row: &RunningRow) -> Place {
    let name = named(reactions, &row.reaction);
    let script = script(&row.script);
    let grows_back_as = row.remembers.as_deref().map(remembers);
    let reaction = reactions
        .get(&name)
        .expect("a reaction that named admitted");
    assert_eq!(
        grows_back_as.is_some(),
        reaction.has_regrow_step(script),
        "place {}: remembers is given exactly when the script has a Regrow step",
        row.place
    );
    let steps = &reaction.scripts[script];
    let cursor = cursor(steps, row.next, frames(row.wait));
    let CursorReading { next, wait } = read_cursor(cursor);
    assert_eq!(
        (next, wait),
        (row.next, row.wait),
        "place {}: the cursor reads back as its next and wait",
        row.place
    );
    Place::Running(Running {
        reaction: name,
        script,
        grows_back_as,
        cell: row.cell.pair(),
        cursor,
    })
}

fn is_held_on(steps: &Program<Blocks>, on: usize) -> bool {
    matches!(
        steps.steps().get(on),
        Some(program::Step::Show { .. } | program::Step::Family(OwnStep::Regrow))
    )
}

fn cursor(steps: &Program<Blocks>, next: usize, wait: Frames) -> Cursor {
    Cursor {
        at: match next.checked_sub(1).filter(|&on| is_held_on(steps, on)) {
            Some(on) => At::On(StepIndex(on)),
            None => At::Before(StepIndex(next)),
        },
        hold: wait,
        counter: None,
    }
}

struct CursorReading {
    next: usize,
    wait: u16,
}

fn read_cursor(cursor: Cursor) -> CursorReading {
    let next = match cursor.at {
        At::On(StepIndex(on)) => on.checked_add(1).expect("a step's number"),
        At::Before(StepIndex(before)) => before,
    };
    CursorReading {
        next,
        wait: cursor.hold.get(),
    }
}

fn scroll(row: &ScrollRow) -> Place {
    Place::Scroll(ScrollReaction {
        cell: row.cell.pair(),
        changes: changes(&row.scroll),
        touched: row.touched.unwrap_or(Touched::No),
    })
}

fn put(places: &mut Places, number: usize, place: Place) {
    let Places(pool) = places;
    let previous = pool
        .get_mut(number)
        .map(|slot| core::mem::replace(slot, place));
    assert_eq!(previous, Some(Place::Free), "place {number} given twice");
}

fn places(
    reactions: &BTreeMap<ReactionName, Reaction>,
    rows: &[PlaceRow],
    other_parts: Option<&Vec<usize>>,
    held_until_run: Option<&Vec<usize>>,
) -> Places {
    let mut places = Places::default();
    for row in rows {
        match row {
            PlaceRow::Running(running_row) => put(
                &mut places,
                running_row.place,
                running(reactions, running_row),
            ),
            PlaceRow::Scroll(scroll_row) => put(&mut places, scroll_row.place, scroll(scroll_row)),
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

fn fifty(kinds: Vec<ScreenKind>) -> [ScreenKind; SCREEN_COUNT] {
    let count = kinds.len();
    assert_eq!(count, SCREEN_COUNT, "{count} screens, not 50");
    kinds.try_into().expect("50 screens")
}

fn screens(rows: Option<&Vec<String>>, run_after: Option<&String>) -> Screens {
    let screen_rows: Vec<Vec<ScreenKind>> = rows
        .into_iter()
        .flatten()
        .map(|row| screen_kinds(row))
        .collect();
    let across = match screen_rows.as_slice() {
        [first, ..] => first.len(),
        [] => 1,
    };
    assert_eq!(
        screen_rows.iter().find(|row| row.len() != across),
        None,
        "screens rows of equal length"
    );
    let down = screen_rows.len().max(1);
    let size = ScreensSize::new(
        u8::try_from(across).expect("screens across"),
        u8::try_from(down).expect("screens down"),
    )
    .expect("a room's size in screens");
    let listed: Vec<ScreenKind> = screen_rows.into_iter().flatten().collect();
    let given: Vec<ScreenKind> = match run_after {
        Some(letters) => listed.into_iter().chain(screen_kinds(letters)).collect(),
        None => closed_to_fifty(listed),
    };
    let kinds = if given.is_empty() {
        closed_to_fifty(given)
    } else {
        given
    };
    Screens {
        size,
        kinds: fifty(kinds),
    }
}

fn closed_to_fifty(kinds: Vec<ScreenKind>) -> Vec<ScreenKind> {
    kinds
        .into_iter()
        .chain(std::iter::repeat(ScreenKind::Closed))
        .take(SCREEN_COUNT)
        .collect()
}

fn before(reactions: &BTreeMap<ReactionName, Reaction>, vector: &Vector) -> State {
    let side = &vector.before;
    let names = Names {
        reactions: reactions.clone(),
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
        screens: screens(side.screens.as_ref(), side.trailing_screens.as_ref()),
    }
}

struct ExpectedFrame {
    state: State,
    report: Report,
}

fn after(reactions: &BTreeMap<ReactionName, Reaction>, vector: &Vector) -> ExpectedFrame {
    let side = &vector.after;
    let names = Names {
        reactions: reactions.clone(),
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
        screens: screens(side.screens.as_ref(), side.trailing_screens.as_ref()),
    };
    let report = Report {
        answers: side.answers.iter().flatten().map(|a| answer(a)).collect(),
        written: side.written.iter().flatten().map(|&at| at.pair()).collect(),
        drawn: Vec::new(),
        sounds: side.sounds.iter().flatten().map(sample_offer).collect(),
    };
    ExpectedFrame { state, report }
}

fn request(row: &RequestRow) -> Request {
    match row {
        RequestRow::Inside(inside) => Request::Meets {
            cell: inside.inside.pair(),
            meeting: Meeting::Inside(point(&inside.point)),
        },
        RequestRow::Touch(touch) => Request::Meets {
            cell: touch.touch.pair(),
            meeting: Meeting::Touch(way(&touch.way)),
        },
        RequestRow::Hit(hit) => Request::Meets {
            cell: hit.hit.pair(),
            meeting: Meeting::Hit(hit_by(&hit.by)),
        },
        RequestRow::Other(OtherPart::OtherPart) => Request::OtherPart,
    }
}

fn placement(row: &PlacementRow) -> Placement {
    match row {
        PlacementRow::Scroll(scroll) => Placement::Scroll {
            cell: scroll.cell.pair(),
            changes: changes(&scroll.scroll),
        },
        PlacementRow::StandIn(proxy) => Placement::StandIn {
            cell: proxy.cell.pair(),
            way: stand_in(&proxy.stand_in),
            reach: proxy.reach,
        },
        PlacementRow::Other(OtherPart::OtherPart) => Placement::OtherPart,
    }
}

struct ScreenStart {
    size: ScreensSize,
    screens: ScreensAtStart,
}

fn screens_at_start(row: &RoomScreensRow) -> ScreenStart {
    let size = ScreensSize::new(row.across, row.down).expect("a room's size in screens");
    let screens = authored_screens(row).expect("room_screens gives a table or a preset");
    ScreenStart { size, screens }
}

fn authored_screens(row: &RoomScreensRow) -> Option<ScreensAtStart> {
    match (&row.table, &row.preset) {
        (Some(table), None) => Some(ScreensAtStart::Table(fifty(screen_kinds(table)))),
        (None, Some(preset)) => Some(ScreensAtStart::Preset(screen_kinds(preset))),
        _ => None,
    }
}

const BLOCKS_VIEW: View = View(Pair { x: 0, y: 0 });

const fn no_others() -> OtherParts {
    OtherParts {
        transfers_before: 0,
        draws: Vec::new(),
    }
}

fn start_room(state: &mut State, frame: &FrameRow) {
    if frame.placements.is_some() || frame.room_screens.is_some() {
        start_given_room(state, frame);
    }
}

fn start_given_room(state: &mut State, frame: &FrameRow) {
    let ScreenStart { size, screens } = match frame.room_screens.as_ref() {
        Some(room_screens) => screens_at_start(room_screens),
        None => ScreenStart {
            size: state.screens.size,
            screens: ScreensAtStart::Preset(state.screens.kinds.to_vec()),
        },
    };
    let placements: Vec<Placement> = frame.placements.iter().flatten().map(placement).collect();
    state.start_screens(size, &screens);
    state
        .start_placements(&placements)
        .expect("placements in the room");
}

fn run_frame(
    rules: &Rules,
    content: &RoomContent,
    state: &mut State,
    frame: Option<&FrameRow>,
) -> Report {
    let others = no_others();
    let idle = FrameRow::default();
    let current = frame.unwrap_or(&idle);
    start_room(state, current);
    let requests: Vec<Request> = current.requests.iter().flatten().map(request).collect();
    let given = Frame {
        requests,
        moving: current.moving.iter().flatten().copied().collect(),
        run: current.run.unwrap_or(Run::Runs),
        view: BLOCKS_VIEW,
        others,
    };
    state
        .step(rules, content, given)
        .expect("requests in the room")
}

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

fn step_lines(frame: &DrawFrameRow) -> impl Iterator<Item = &LineRow> {
    let in_order = frame.draws.iter().flatten().flat_map(|draw| match draw {
        DrawRow::Step(rows) => rows.as_slice(),
        DrawRow::Other(_) => &[],
    });
    let by_place = frame
        .draws_by_place
        .iter()
        .flatten()
        .filter(|draw| draw.source.is_none())
        .flat_map(|draw| draw.lines.as_deref().unwrap_or_default());
    in_order.chain(by_place)
}

impl DrawnRow {
    fn lines(&self) -> Option<&[LineRow]> {
        match self {
            Self::Drawn(row) => Some(&row.drawn),
            Self::Refused(DrawRefusal::Refused) => None,
        }
    }
}

fn labels(vector: &DrawingVector) -> BTreeMap<String, Look> {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    let given = vector
        .frames
        .iter()
        .flat_map(|check| given_lines(&check.frame));
    let expected = vector
        .frames
        .iter()
        .filter_map(|check| check.after.lines())
        .flatten();
    given
        .chain(expected)
        .flat_map(|row| &row.looks)
        .fold(BTreeMap::new(), |labels, label| with_label(labels, label))
}

fn with_label(mut labels: BTreeMap<String, Look>, label: &str) -> BTreeMap<String, Look> {
    let next = u16::try_from(labels.len()).expect("few labels");
    if !labels.contains_key(label) {
        let look = Look::unflipped(Picture::new(next).expect("a picture"));
        let _ = labels.insert(label.to_owned(), look);
    }
    labels
}

fn labelled(labels: &BTreeMap<String, Look>, label: &str) -> Look {
    labels
        .get(label)
        .copied()
        .expect("a look the vector labels")
}

fn line(labels: &BTreeMap<String, Look>, row: &LineRow) -> Line {
    Line {
        first: row.at.pair(),
        direction: row.way,
        looks: row
            .looks
            .iter()
            .map(|seen| labelled(labels, seen))
            .collect(),
    }
}

fn lines(labels: &BTreeMap<String, Look>, rows: &[LineRow]) -> Vec<Line> {
    rows.iter().map(|row| line(labels, row)).collect()
}

struct DrawingStep {
    reaction: Reaction,
    running: Running,
}

fn pattern_line(labels: &BTreeMap<String, Look>, row: &LineRow) -> PatternLine {
    PatternLine {
        offset: Pair {
            x: i16::try_from(row.at.x).expect("a line's first column within an offset"),
            y: i16::try_from(row.at.y).expect("a line's first row within an offset"),
        },
        direction: row.way,
        cells: row
            .looks
            .iter()
            .map(|seen| PatternCell {
                becomes: Becomes::Air,
                look: labelled(labels, seen),
            })
            .collect(),
    }
}

fn drawing_reaction(
    labels: &BTreeMap<String, Look>,
    rows: &[LineRow],
    number: usize,
) -> DrawingStep {
    let pattern: Vec<PatternLine> = rows.iter().map(|row| pattern_line(labels, row)).collect();
    let reaction = Reaction {
        family: Family::Crumble,
        whole_look: None,
        first_wait: Frames::ONE,
        scripts: enum_map::EnumMap::from_array([
            Program(Vec::from([program::Step::Show {
                shows: pattern,
                hold: Frames::ONE,
            }])),
            Program(Vec::new()),
            Program(Vec::new()),
        ]),
    };
    let running = Running {
        reaction: ReactionName(format!("the step at place {number}")),
        script: Script::Broken,
        grows_back_as: None,
        cell: Pair { x: 0, y: 0 },
        cursor: Cursor {
            at: At::Before(StepIndex(0)),
            hold: Frames::ONE,
            counter: None,
        },
    };
    DrawingStep { reaction, running }
}

fn drawing_room_size(frame: &DrawFrameRow) -> Pair<usize> {
    step_lines(frame)
        .map(line_end)
        .fold(Pair { x: 1, y: 1 }, |size, end| Pair {
            x: size.x.max(end.x),
            y: size.y.max(end.y),
        })
}

fn line_end(row: &LineRow) -> Pair<usize> {
    let length = row.looks.len();
    let x = usize::from(row.at.x);
    let y = usize::from(row.at.y);
    match row.way {
        Direction::Across => Pair {
            x: x.saturating_add(length),
            y: y.saturating_add(1),
        },
        Direction::Down => Pair {
            x: x.saturating_add(1),
            y: y.saturating_add(length),
        },
    }
}

struct DrawingRun {
    places: Places,
    content: RoomContent,
    others: OtherParts,
}

impl DrawingRun {
    fn step_at(&mut self, labels: &BTreeMap<String, Look>, number: usize, rows: &[LineRow]) {
        let DrawingStep { reaction, running } = drawing_reaction(labels, rows, number);
        let _ = self
            .content
            .reactions
            .insert(running.reaction.clone(), reaction);
        put(&mut self.places, number, Place::Running(running));
    }
}

fn other_draw(
    labels: &BTreeMap<String, Look>,
    number: usize,
    transfers: Option<u32>,
    rows: &[LineRow],
) -> OtherDraw {
    OtherDraw {
        place: PlaceNumber::new(number).expect("a place"),
        transfers: transfers.unwrap_or(0),
        lines: lines(labels, rows),
    }
}

fn drawing_run(labels: &BTreeMap<String, Look>, frame: &DrawFrameRow) -> DrawingRun {
    let mut run = DrawingRun {
        places: Places::default(),
        content: content(&BTreeMap::new()),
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
                run.others
                    .draws
                    .push(other_draw(labels, number, row.transfers, rows));
                put(&mut run.places, number, Place::OtherPart);
            }
        }
    }
    for &number in frame.holding.iter().flatten() {
        put(&mut run.places, number, Place::OtherPart);
    }
    for draw in frame.draws_by_place.iter().flatten() {
        run.draw_at_place(labels, draw);
    }
    run
}

impl DrawingRun {
    fn draw_at_place(&mut self, labels: &BTreeMap<String, Look>, draw: &PlacedDrawRow) {
        let rows = draw.lines.as_deref().unwrap_or_default();
        match draw.source {
            Some(_) => self
                .others
                .draws
                .push(other_draw(labels, draw.place, draw.transfers, rows)),
            None => {
                assert_eq!(draw.transfers, None, "transfers are another part's");
                self.step_at(labels, draw.place, rows);
            }
        }
    }
}

fn run_drawing_frame(
    rules: &Rules,
    labels: &BTreeMap<String, Look>,
    frame: &DrawFrameRow,
) -> Result<Vec<Line>, Refused> {
    let run = drawing_run(labels, frame);
    let size = drawing_room_size(frame);
    let width = u8::try_from(size.x).expect("a room 1 to 255 cells across");
    let count = size.x.checked_mul(size.y).expect("a room's count of cells");
    let mut state = State {
        cells: RoomCells::new(width, Vec::from_iter(std::iter::repeat_n(plain(), count)))
            .expect("a room the spec allows"),
        places: run.places,
        screens: screens(None, None),
    };
    let unchanged = state.clone();
    let given = Frame {
        requests: Vec::new(),
        moving: Set::default(),
        run: Run::Runs,
        view: View(frame.view.pair()),
        others: run.others.clone(),
    };
    let drawn = state.step(rules, &run.content, given);
    if drawn.is_err() {
        assert_eq!(state, unchanged, "a refused frame changes nothing");
    }
    drawn.map(|report| report.drawn)
}

fn check_drawing(rules: &Rules, vector: &DrawingVector) -> Vec<String> {
    let labels = labels(vector);
    vector
        .frames
        .iter()
        .enumerate()
        .filter_map(|(number, check)| check.difference(rules, &labels, number))
        .collect()
}

impl DrawCheck {
    fn difference(
        &self,
        rules: &Rules,
        labels: &BTreeMap<String, Look>,
        number: usize,
    ) -> Option<String> {
        let drawn = run_drawing_frame(rules, labels, &self.frame);
        let expected = self.after.lines().map(|rows| lines(labels, rows));
        differ(&format!("frame {number} drawn"), &drawn.ok(), &expected)
    }
}

fn slope_shape(row: &SlopeRow) -> SlopeShape {
    match row {
        SlopeRow::Square(square) => {
            let [upper_left, upper_right, lower_left, lower_right] = square.square;
            SlopeShape::Square([[upper_left, upper_right], [lower_left, lower_right]])
        }
        SlopeRow::Surface(surface) => SlopeShape::Surface {
            depths: surface
                .depths
                .map(|depth| SurfaceDepth::new(depth).expect("a depth, 0 to 31")),
            factor: SlopeFactor(surface.factor),
        },
    }
}

fn motion_content(
    reactions: &BTreeMap<ReactionName, Reaction>,
    room: &MotionRoomRow,
) -> RoomContent {
    let content = content(reactions);
    let doors = room
        .doors
        .iter()
        .flatten()
        .enumerate()
        .map(|(key, &exit)| tilemap::DoorExit {
            key: DoorPlace(u16::try_from(key).expect("a room-local door key")),
            exit,
        });
    RoomContent {
        doors: DoorExits::new(doors.collect()).unwrap(),
        ..content
    }
}

fn span(row: &AskRow) -> Span {
    Span {
        first: row.at.cell,
        way: row.way,
        length: row.cells.unwrap_or(SpanLength::ONE),
    }
}

fn depths(row: [u8; 16]) -> [num::Wrapping<u16>; 16] {
    row.map(|depth| num::Wrapping(u16::from(depth)))
}

fn met(row: &MetRow) -> Result<Block, MotionRefusal> {
    match row {
        MetRow::Word(word) => match word {
            MetWord::Air => Ok(Block::Air),
            MetWord::Solid => Ok(Block::Solid),
            MetWord::Answered => Ok(Block::Answered),
            MetWord::Outside => Err(MotionRefusal::Outside),
        },
        MetRow::Stepped(step) => {
            let [upper_left, upper_right, lower_left, lower_right] = step.stepped;
            Ok(Block::Stepped([
                [upper_left, upper_right],
                [lower_left, lower_right],
            ]))
        }
        MetRow::Floor(floor) => Ok(Block::Slope(Slope {
            faces: SlopeFaces::Floor,
            depth: depths(floor.floor),
            factor: SlopeFactor(floor.factor),
        })),
        MetRow::Ceiling(ceiling) => Ok(Block::Slope(Slope {
            faces: SlopeFaces::Ceiling,
            depth: depths(ceiling.ceiling),
            factor: SlopeFactor(ceiling.factor),
        })),
        MetRow::StandsFor(substitute) => Ok(Block::StandsFor(match &substitute.stands_for {
            &StandsForTarget::Cell(RecordedCell { cell }) => Some(cell),
            StandsForTarget::Word(NoTarget::None) => None,
        })),
    }
}

fn check_motion(
    reactions: &BTreeMap<ReactionName, Reaction>,
    vector: &MotionVector,
) -> Vec<String> {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    let room = &vector.room;
    let content = motion_content(reactions, room);
    let names = Names {
        reactions: reactions.clone(),
        shapes: room
            .slopes
            .iter()
            .flatten()
            .map(|(name, row)| (name.clone(), slope_shape(row)))
            .collect(),
    };
    let size = Pair {
        x: usize::from(room.width),
        y: usize::from(room.height),
    };
    let cells = room_cells(&names, &room.cells, size);
    let world = authored::world(&cells, &content);
    vector
        .asks
        .iter()
        .enumerate()
        .filter_map(|(number, check)| check.difference(&world, number))
        .collect()
}

impl MotionCheck {
    fn difference(&self, world: &RoomWorld, number: usize) -> Option<String> {
        let span = span(&self.ask);
        let actual = Vec::from_iter(
            (0..usize::from(span.length.get()))
                .map(|cell| world.span_cell(span, cell).map(|met| met.block)),
        );
        let expected = Vec::from_iter(self.meets.iter().map(met));
        differ(&format!("ask {number} meets"), &actual, &expected)
    }
}

fn differ<T: PartialEq + Debug>(field: &str, actual: &T, expected: &T) -> Option<String> {
    if actual == expected {
        None
    } else {
        Some(format!(
            "  {field}: expected {expected:?}\n  {field}:   actual {actual:?}"
        ))
    }
}

fn cell_differences(actual: &RoomCells, expected: &RoomCells) -> impl Iterator<Item = String> {
    let width = usize::from(actual.width());
    [
        differ("room width", &actual.width(), &expected.width()),
        differ("room height", &actual.height(), &expected.height()),
    ]
    .into_iter()
    .chain(
        actual
            .cells()
            .iter()
            .enumerate()
            .map(move |(count, got)| cell_difference(width, count, got, expected)),
    )
    .flatten()
}

fn cell_difference(
    width: usize,
    count: usize,
    got: &RoomCell,
    expected: &RoomCells,
) -> Option<String> {
    differ(
        &format!(
            "cell ({:?}, {:?})",
            count.checked_rem(width),
            count.checked_div(width)
        ),
        &Some(got),
        &expected.cells().get(count),
    )
}

fn check(
    rules: &Rules,
    reactions: &BTreeMap<ReactionName, Reaction>,
    vector: &Vector,
) -> Vec<String> {
    let mut state = before(reactions, vector);
    let report = run_frame(
        rules,
        &content(reactions),
        &mut state,
        vector.frame.as_ref(),
    );
    let ExpectedFrame {
        state: expected,
        report: expected_report,
    } = after(reactions, vector);
    let places = state.places.iter().enumerate().filter_map(|(number, got)| {
        differ(
            &format!("place {number}"),
            &Some(got),
            &expected.places.iter().as_slice().get(number),
        )
    });
    cell_differences(&state.cells, &expected.cells)
        .chain(places)
        .chain(
            [
                differ("screens", &state.screens, &expected.screens),
                differ("answers", &report.answers, &expected_report.answers),
                differ("written", &report.written, &expected_report.written),
                differ("sounds", &report.sounds, &expected_report.sounds),
                differ("saved and loaded", &round_trip_save(&state), &state),
            ]
            .into_iter()
            .flatten(),
        )
        .collect()
}

fn round_trip_save(state: &State) -> State {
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

fn run_vector(vector: &VectorRow, reactions: &BTreeMap<ReactionName, Reaction>) -> Vec<String> {
    let id = vector.id();
    assert_eq!(vector.source(), "constructed", "{id}: unknown source");
    let rules = rules(vector.rules());
    match vector {
        VectorRow::Blocks(blocks) => check(&rules, reactions, blocks),
        VectorRow::Drawing(drawing) => check_drawing(&rules, drawing),
        VectorRow::Motion(motion) => check_motion(reactions, motion),
        VectorRow::Authored(authored) => authored.check(),
    }
}

fn run_selected(id: &str) {
    let file = parse();
    let rows: Vec<&VectorRow> = file.vector.iter().filter(|row| row.id() == id).collect();
    assert_eq!(rows.len(), 1, "expected exactly one authored row for {id}");
    assert_eq!(
        rows.iter()
            .find_map(|row| row.authored())
            .map(authored::Authored::id),
        Some(id),
        "{id} is not authored"
    );
    let differences: Vec<String> = rows
        .iter()
        .flat_map(|row| run_vector(row, &reactions(&file)))
        .collect();
    assert_eq!(differences, [""; 0], "{id}:\n{}", differences.join("\n"));
}

#[test]
fn c_door_wide() {
    run_selected("C-door-wide");
}

#[test]
fn c_terrain_wide() {
    run_selected("C-terrain-wide");
}

#[test]
fn c_terrain_missing() {
    run_selected("C-terrain-missing");
}

fn with_first_wait(reaction: Reaction, first_wait: Frames) -> Reaction {
    Reaction {
        first_wait,
        ..reaction
    }
}

fn with_second_hold(mut reaction: Reaction, frames: Frames) -> Reaction {
    let hold = reaction.scripts[Script::Broken]
        .step_mut(StepIndex(1))
        .and_then(|step| match step {
            program::Step::Show { hold, .. } => Some(hold),
            program::Step::Goto(_)
            | program::Step::Repeat { .. }
            | program::Step::Signal(_)
            | program::Step::Spawn(_)
            | program::Step::Family(_)
            | program::Step::End => None,
        })
        .expect("expected the show after the leading sound");
    *hold = frames;
    reaction
}

#[test]
fn imported_timing_uses_frames_with_the_content_bound() {
    assert_eq!(content_frames(0), None);
    assert_eq!(content_frames(1), Some(Frames::ONE));
    let longest = frames(32_767);
    assert_eq!(longest.get(), 32_767);
    assert_eq!(content_frames(32_768), None);
    let too_long = Frames::new(32_768).unwrap();
    let waited = {
        let authored = parse()
            .reaction
            .get("power-bomb-with-looks")
            .expect("the power-bomb-with-looks reaction")
            .rows();
        let reaction = with_first_wait(authored, too_long);
        assert_eq!(
            reaction.clone().admit([]),
            Err(ContentRefusal::FirstWait(too_long))
        );
        with_first_wait(reaction, longest)
    };
    let held_too_long = with_second_hold(waited, too_long);
    assert_eq!(
        held_too_long.clone().admit([]),
        Err(ContentRefusal::ShowHold {
            script: Script::Broken,
            show: StepIndex(1),
            hold: too_long
        }),
    );
    let reaction = with_second_hold(held_too_long, longest);
    assert_eq!(reaction.clone().admit([]), Ok(reaction.clone()));
    assert_eq!(reaction.first_wait_of(Script::Broken), longest);
    assert_eq!(reaction.first_wait_of(Script::Touched), longest);
    assert_eq!(reaction.first_wait_of(Script::Revealed), Frames::ONE);
}

fn replaced_lines() -> [Line; 2] {
    [
        Line {
            first: Pair { x: 4, y: 7 },
            direction: Direction::Down,
            looks: Vec::from([
                Look {
                    picture: Picture::new(0x371).unwrap(),
                    flip: Flip::None,
                },
                Look {
                    picture: Picture::new(0x381).unwrap(),
                    flip: Flip::Across,
                },
            ]),
        },
        Line {
            first: Pair { x: 5, y: 7 },
            direction: Direction::Across,
            looks: Vec::from([Look {
                picture: Picture::new(0x382).unwrap(),
                flip: Flip::Both,
            }]),
        },
    ]
}

#[test]
fn replacement_looks_draw_in_the_imported_lines() {
    let file = parse();
    let reactions = reactions(&file);
    let blocks = file
        .vector
        .iter()
        .find(|row| row.id() == "C-pattern-replaced-looks")
        .and_then(VectorRow::blocks)
        .expect("missing C-pattern-replaced-looks block vector");
    let report = run_frame(
        &rules(blocks.rules.as_ref()),
        &content(&reactions),
        &mut before(&reactions, blocks),
        blocks.frame.as_ref(),
    );
    assert_eq!(report.drawn, replaced_lines());
}

fn check_look_rejection(file: &VectorFile, row: &LookRejectionRow) {
    let slot = row
        .look_overrides
        .last()
        .expect("a refused replacement")
        .replacement()
        .slot;
    let refusal = known(
        "replacement rejection",
        &row.id,
        match row.id.as_str() {
            "C-pattern-look-missing-show"
            | "C-pattern-look-missing-line"
            | "C-pattern-look-missing-cell" => Some(ContentRefusal::MissingSlot(slot)),
            "C-pattern-look-duplicate-slot" => Some(ContentRefusal::DuplicateSlot(slot)),
            _ => None,
        },
    );
    assert_eq!(
        file.reaction
            .get(&row.reaction)
            .expect("the row's reaction")
            .admit(&row.look_overrides),
        Err(refusal),
        "{}",
        row.id,
    );
}

#[test]
fn every_vector_passes() {
    let file = parse();
    let reactions = reactions(&file);
    for row in &file.look_rejection {
        check_look_rejection(&file, row);
    }
    let _ = vector_file::check_cases(
        file.vector
            .iter()
            .map(|vector| vector_file::case_result(vector.id(), &run_vector(vector, &reactions))),
    )
    .expect("every vector case passes");
}

fn drawing_case(frames: &str) -> Result<DrawingVector, toml::de::Error> {
    toml::from_str(&format!(
        "id = \"drawing\"\nsource = \"constructed\"\nentries = [\"LinesInView\"]\nframes = {frames}"
    ))
}

#[test]
fn drawing_requires_paired_frames_and_expectations() {
    for frames in [
        "[]",
        "[{ frame = { view = [0, 0] } }]",
        "[{ after = { drawn = [] } }]",
    ] {
        assert_ne!(drawing_case(frames).err(), None, "{frames}");
    }
}

#[test]
fn drawing_can_expect_no_lines_and_detects_a_wrong_expectation() {
    let vector = drawing_case("[{ frame = { view = [0, 0] }, after = { drawn = [] } }]").unwrap();
    assert_eq!(check_drawing(&rules(None), &vector), Vec::<String>::new());

    let wrong = drawing_case(r#"[{ frame = { view = [0, 0] }, after = "Refused" }]"#).unwrap();
    let differences = check_drawing(&rules(None), &wrong);
    assert_eq!(differences.len(), 1);
    assert_eq!(
        differences
            .first()
            .and_then(|difference| difference.split_once(':'))
            .map(|(head, _)| head),
        Some("  frame 0 drawn")
    );
}

fn motion_case(asks: &str) -> Result<MotionVector, toml::de::Error> {
    toml::from_str(&format!(
        "id = \"motion\"\nsource = \"constructed\"\nentries = [\"Motion\"]\nroom = {{ width = 1, height = 1, cells = [] }}\nasks = {asks}"
    ))
}

#[test]
fn motion_requires_paired_spans_and_expectations() {
    for asks in [
        "[]",
        r#"[{ ask = { at = [0, 0], way = "Right" } }]"#,
        r#"[{ meets = ["Air"] }]"#,
        r#"[{ ask = { at = [0, 0], way = "Right" }, meets = [] }]"#,
        r#"[{ ask = { at = [0, 0], way = "Right", cells = 0 }, meets = ["Air"] }]"#,
        r#"[{ ask = { at = [4096, 0], way = "Right" }, meets = ["Air"] }]"#,
    ] {
        assert_ne!(motion_case(asks).err(), None, "{asks}");
    }
}

#[test]
fn motion_compares_each_span_against_the_authored_expectation() {
    let vector =
        motion_case(r#"[{ ask = { at = [0, 0], way = "Right" }, meets = ["Air"] }]"#).unwrap();
    assert_eq!(
        check_motion(&BTreeMap::new(), &vector),
        Vec::<String>::new()
    );

    let wrong =
        motion_case(r#"[{ ask = { at = [0, 0], way = "Right" }, meets = ["Solid"] }]"#).unwrap();
    let differences = check_motion(&BTreeMap::new(), &wrong);
    assert_eq!(differences.len(), 1);
    assert_eq!(
        differences
            .first()
            .and_then(|difference| difference.split_once(':'))
            .map(|(head, _)| head),
        Some("  ask 0 meets")
    );
}

fn stand_in_room() -> RoomCells {
    let look = Look::unflipped(Picture::new(0).unwrap());
    let tiles = (0..4097)
        .map(|row| match row {
            4095 => RoomCell {
                kind: CellKind::StandIn(StandInWay::Down),
                mark: Mark::Reach(1),
                look,
            },
            _ => RoomCell {
                kind: CellKind::Air,
                mark: Mark::Number(0),
                look,
            },
        })
        .collect();
    RoomCells::new(1, tiles).unwrap()
}

#[test]
fn tall_span_answers_keep_room_coordinates_and_the_stand_in_limit() {
    use types::SpanCell;

    let from = GridCell::new(4095, 0).unwrap();
    let room = stand_in_room();
    let content = RoomContent::default();
    let world = authored::world(&room, &content);
    let span = Span {
        length: SpanLength::new(3).unwrap(),
        ..Span::one(from)
    };
    assert_eq!(
        world.span_cell(span, 0),
        Ok(SpanCell {
            cell: Pair { x: 0, y: 4095 },
            block: Block::StandsFor(None)
        })
    );
    assert_eq!(
        world.span_cell(span, 1),
        Ok(SpanCell {
            cell: Pair { x: 0, y: 4096 },
            block: Block::Air
        })
    );
    assert_eq!(world.span_cell(span, 2), Err(MotionRefusal::Outside));
}
