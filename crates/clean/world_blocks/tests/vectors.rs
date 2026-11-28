//! The spec's vectors (`scenarios/vectors/world-blocks.toml`) run through the model, and the catalogue
//! checked against the vectors. The file's shape is declared once below; every table refuses a
//! key it doesn't name, and every name is read by a table of the names the format allows.

#![cfg(test)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use std::sync::Arc;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use types::{
    Cell, Checked, Family, Flip, Heading, HitBy, Look, MetAs, Motion, Pair, Picture, Point,
    ScreenKind, Script, Set, Way,
};
use world_blocks::{
    Answer, Becomes, Bodies, CATALOGUE, CellKind, Change, Direction, FirstStep, Frames, Grid,
    HitRule, HoldUntilRun, Inside, Line, Mark, Meeting, OtherDraw, OtherMetAs, OtherParts,
    PLACE_COUNT, PatternCell, PatternLine, Place, PlaceNumber, Placement, Places, ReactingBody,
    Reaction, ReactionName, Report, Request, Row, Rules, Run, Running, ScreenChange,
    ScrollReaction, SoundRequest, StandIn, Start, Starter, State, Step, Tile, TouchRule, Touched,
    View,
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

/// A vector of the blocks' frames, or a drawing vector, told apart by its `frames`.
#[derive(Deserialize)]
#[serde(untagged)]
enum VectorRow {
    Blocks(Box<Vector>),
    Drawing(Box<DrawingVector>),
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
    entries: Vec<String>,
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
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    cells: Vec<CellRow>,
    places: Vec<PlaceRow>,
    other_parts: Option<Vec<usize>>,
    held_until_run: Option<Vec<usize>>,
    screens: Option<Vec<String>>,
    answers: Option<Vec<String>>,
    written: Option<Vec<(u16, u16)>>,
    sounds: Option<Vec<SoundRow>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CellRow {
    at: (u16, u16),
    kind: String,
    look: String,
    reaction: Option<String>,
    mark: Option<String>,
    met_as: Option<String>,
    reach: Option<i16>,
    inside: Option<String>,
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
    reach: i16,
    cell: (u16, u16),
}

/// A drawing vector: frames of draws, each against its view, and the lines each frame draws.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawingVector {
    id: String,
    source: String,
    entries: Vec<String>,
    rules: Option<RulesRow>,
    frames: Vec<DrawFrameRow>,
    after: DrawnFrames,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawFrameRow {
    view: (u16, u16),
    others: Option<u32>,
    draws: Vec<DrawRow>,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawnRow {
    drawn: Vec<LineRow>,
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
        }
    }

    fn source(&self) -> &str {
        match self {
            Self::Blocks(vector) => &vector.source,
            Self::Drawing(vector) => &vector.source,
        }
    }

    fn entries(&self) -> &[String] {
        match self {
            Self::Blocks(vector) => &vector.entries,
            Self::Drawing(vector) => &vector.entries,
        }
    }

    fn rules(&self) -> Option<&RulesRow> {
        match self {
            Self::Blocks(vector) => vector.rules.as_ref(),
            Self::Drawing(vector) => vector.rules.as_ref(),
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

fn kind(name: &str) -> CellKind {
    match name {
        "Air" => CellKind::Air,
        "Block" => CellKind::Reacting(ReactingBody::Block),
        "ReactingAir" => CellKind::Reacting(ReactingBody::Air),
        "Solid" => CellKind::Solid,
        "StandInAcross" => CellKind::StandIn(StandIn::Across),
        "StandInDown" => CellKind::StandIn(StandIn::Down),
        other => panic!("unknown kind {other}"),
    }
}

fn becomes(name: &str) -> Becomes {
    match name {
        "Air" => Becomes::Air,
        "Block" => Becomes::Block,
        "StandInAcross" => Becomes::StandInAcross,
        "StandInDown" => Becomes::StandInDown,
        other => panic!("unknown pattern cell {other}"),
    }
}

fn remembers(name: &str) -> ReactingBody {
    match name {
        "Block" => ReactingBody::Block,
        "ReactingAir" => ReactingBody::Air,
        other => panic!("unknown remembers {other}"),
    }
}

fn inside(name: Option<&str>) -> Inside {
    match name {
        None => Inside::HoldsNoPlace,
        Some("HoldsPlace") => Inside::HoldsPlace,
        Some(other) => panic!("unknown inside {other}"),
    }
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

fn stand_in(name: &str) -> StandIn {
    match name {
        "Across" => StandIn::Across,
        "Down" => StandIn::Down,
        other => panic!("unknown stand-in {other}"),
    }
}

/// A picture's index in hex; a flip is refused.
fn picture(text: &str) -> Picture {
    let index = u16::from_str_radix(text, HEX).expect("a picture's index is hex, never flipped");
    Picture::new(index).expect("a picture of the tileset")
}

fn look(text: &str) -> Look {
    let (index, flip) = text.split_once(':').unwrap_or((text, ""));
    let flip = match flip {
        "" => Flip::None,
        "x" => Flip::Across,
        "y" => Flip::Down,
        "xy" => Flip::Both,
        other => panic!("unknown flip {other}"),
    };
    Look {
        picture: picture(index),
        flip,
    }
}

const fn cell((x, y): (u16, u16)) -> Cell {
    Pair { x, y }
}

/// Frames the spec allows, 1 to 32,767; any other count is refused.
fn frames(count: u16) -> Frames {
    Frames::new(count).expect("frames the spec allows, 1 to 32,767")
}

// The reactions.

/// The room's reactions, by name.
type Reactions = BTreeMap<String, Arc<Reaction>>;

fn sound(row: &SoundRow) -> SoundRequest {
    SoundRequest {
        sound: row.sound.clone(),
        queue_limit: row.queue_limit,
    }
}

fn step(row: &StepRow) -> Step {
    match row {
        StepRow::Sound(row) => Step::Sound(sound(row)),
        // A show here lists its cells in order; its split into lines is the drawing vectors'
        // (the file's header), so each cell is a line of its own.
        StepRow::Show(row) => Step::Show {
            pattern: row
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
            frames: frames(row.frames),
        },
        StepRow::Regrow(_) => Step::Regrow,
        StepRow::End(_) => Step::End,
    }
}

fn steps(rows: Option<&Vec<StepRow>>) -> Vec<Step> {
    rows.map(|rows| rows.iter().map(step).collect())
        .unwrap_or_default()
}

fn reactions(file: &VectorFile) -> Reactions {
    file.reaction
        .iter()
        .map(|(name, row)| {
            let mut reaction = Reaction {
                name: ReactionName(name.clone()),
                family: family(&row.family),
                whole_look: row.look.as_deref().map(picture),
                first_wait: frames(row.first_wait),
                scripts: enum_map::EnumMap::default(),
            };
            reaction.scripts[Script::Broken] = steps(row.broken.as_ref());
            reaction.scripts[Script::Revealed] = steps(row.revealed.as_ref());
            reaction.scripts[Script::Touched] = steps(row.touched.as_ref());
            (name.clone(), Arc::new(reaction))
        })
        .collect()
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

// The state.

/// The reaction a mark or a place names: one of the room's, as the room's loading guarantees.
fn named(reactions: &Reactions, name: &str) -> Arc<Reaction> {
    Arc::clone(
        reactions
            .get(name)
            .unwrap_or_else(|| panic!("unknown reaction {name}")),
    )
}

fn mark(reactions: &Reactions, row: &CellRow) -> Mark {
    let given = (
        row.reaction.as_deref(),
        row.mark.as_deref(),
        row.met_as.as_deref(),
        row.reach,
    );
    match given {
        (Some(name), None, None, None) => Mark::Reaction(named(reactions, name)),
        (None, Some("Scroll"), None, None) => Mark::Scroll,
        (None, Some("Nothing"), Some(family), None) => Mark::Nothing(met_as(family)),
        (None, Some("Inert"), None, None) => Mark::Inert,
        (None, Some("Other"), None, None) => Mark::Other(OtherMetAs::NoFamily),
        (None, Some("Other"), Some("Crumble"), None) => Mark::Other(OtherMetAs::Crumble),
        (None, None, None, Some(reach)) => Mark::Reach(reach),
        (None, None, None, None) => Mark::Unmarked,
        _ => panic!("a cell's mark the format doesn't give at {:?}", row.at),
    }
}

/// A cell, refusing a scroll cell whose mark holds a place when she is inside it, which the format
/// never gives (`RoomStart`).
fn tile(reactions: &Reactions, row: &CellRow) -> Tile {
    let tile = Tile {
        kind: kind(&row.kind),
        mark: mark(reactions, row),
        look: look(&row.look),
        inside: inside(row.inside.as_deref()),
    };
    assert!(
        !(tile.mark == Mark::Scroll && tile.inside == Inside::HoldsPlace),
        "a scroll cell holding a place when she is inside it at {:?}",
        row.at
    );
    tile
}

/// A cell no vector lists: plain air.
fn plain() -> Tile {
    Tile {
        kind: CellKind::Air,
        mark: Mark::Unmarked,
        look: look("000"),
        inside: Inside::HoldsNoPlace,
    }
}

/// The room's cells, sized to reach every cell the vector lists.
fn tiles(reactions: &Reactions, rows: &[CellRow], size: Pair<usize>) -> Grid<Tile> {
    let mut grid = Grid::new(vec![vec![plain(); size.x]; size.y]).expect("rows of one length");
    for row in rows {
        *grid.get_mut(cell(row.at)).expect("in the room") = tile(reactions, row);
    }
    grid
}

fn room_size(vector: &Vector) -> Pair<usize> {
    let cells = vector.before.cells.iter().chain(&vector.after.cells);
    let (x, y) = cells.fold((0, 0), |(x, y), row| (x.max(row.at.0), y.max(row.at.1)));
    Pair {
        x: usize::from(x).saturating_add(1),
        y: usize::from(y).saturating_add(1),
    }
}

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
    let reaction = named(reactions, &row.reaction);
    let script = script(&row.script);
    let grows_back_as = row.remembers.as_deref().map(remembers);
    assert_eq!(
        grows_back_as.is_some(),
        reaction.regrows(script),
        "place {}: remembers is given exactly when the script has a Regrow step",
        row.place
    );
    Place::Running(Running {
        reaction,
        script,
        grows_back_as,
        cell: cell(row.cell),
        next: row.next,
        wait: frames(row.wait),
    })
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

fn places(
    reactions: &Reactions,
    rows: &[PlaceRow],
    other_parts: Option<&Vec<usize>>,
    held_until_run: Option<&Vec<usize>>,
) -> Places {
    let mut places = Places::default();
    let mut put = |number: usize, place: Place| {
        let slot = &mut places.0[number];
        assert_eq!(*slot, Place::Free, "place {number} given twice");
        *slot = place;
    };
    for row in rows {
        match row {
            PlaceRow::Running(row) => put(row.place, running(reactions, row)),
            PlaceRow::Scroll(row) => put(row.place, scroll(row)),
        }
    }
    for &number in other_parts.into_iter().flatten() {
        put(number, Place::OtherPart);
    }
    for &number in held_until_run.into_iter().flatten() {
        put(number, Place::HeldUntilRun);
    }
    places
}

/// The room's screens, refusing rows of unequal length.
fn screens(rows: Option<&Vec<String>>) -> Grid<ScreenKind> {
    let rows = rows
        .into_iter()
        .flatten()
        .map(|row| row.chars().map(screen_kind).collect())
        .collect();
    Grid::new(rows).expect("screens rows of equal length")
}

fn before(reactions: &Reactions, vector: &Vector) -> State {
    let side = &vector.before;
    State {
        tiles: tiles(reactions, &side.cells, room_size(vector)),
        places: places(
            reactions,
            &side.places,
            side.other_parts.as_ref(),
            side.held_until_run.as_ref(),
        ),
        screens: screens(side.screens.as_ref()),
    }
}

fn after(reactions: &Reactions, vector: &Vector) -> (State, Report) {
    let side = &vector.after;
    let state = State {
        tiles: tiles(reactions, &side.cells, room_size(vector)),
        places: places(
            reactions,
            &side.places,
            side.other_parts.as_ref(),
            side.held_until_run.as_ref(),
        ),
        screens: screens(side.screens.as_ref()),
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
fn no_others() -> OtherParts {
    OtherParts {
        transfers_before: 0,
        draws: Vec::new(),
    }
}

/// Runs one vector's frame through the model: the room's start first if it has placements, then
/// the frame's step. A vector without a frame is a frame with no requests, whose run isn't
/// paused.
fn run_frame(rules: &Rules, state: &mut State, frame: Option<&FrameRow>) -> Report {
    let Some(frame) = frame else {
        return state
            .step(
                rules,
                &[],
                Set::default(),
                Run::Runs,
                BLOCKS_VIEW,
                &no_others(),
            )
            .expect("no request");
    };
    state
        .start_room(frame.placements.iter().flatten().map(placement))
        .expect("placements in the room");
    let requests: Vec<Request> = frame.requests.iter().flatten().map(request).collect();
    let run = if frame.paused.is_some() {
        Run::Paused
    } else {
        Run::Runs
    };
    state
        .step(
            rules,
            &requests,
            moving(frame.she.as_ref()),
            run,
            BLOCKS_VIEW,
            &no_others(),
        )
        .expect("requests in the room")
}

// The drawing frames.

/// A drawing vector's looks, by their labels. The labels are invented ("A01", "E22") and lie past
/// a picture's range, 000 to 3FF (a look, in the spec's Notation), so each label stands for a picture of its own, given
/// in the order the vector first names it: the drawing entries only carry a line's looks, and
/// tell two looks apart only by being equal or not, which this keeps.
type Labels = BTreeMap<String, Look>;

fn labels(vector: &DrawingVector) -> Labels {
    let drawn = vector.frames.iter().flat_map(|frame| &frame.draws);
    let given = drawn.flat_map(|draw| match draw {
        DrawRow::Step(rows) => rows.as_slice(),
        DrawRow::Other(row) => row.lines.as_deref().unwrap_or_default(),
    });
    let expected = vector.after.frames.iter().flat_map(|frame| &frame.drawn);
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
/// the reaction's wait runs out in this frame's run.
fn drawing_reaction(labels: &Labels, rows: &[LineRow]) -> Place {
    let pattern = rows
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
    let mut reaction = Reaction {
        name: ReactionName("a drawing vector's step".to_owned()),
        family: Family::Crumble,
        whole_look: None,
        first_wait: Frames::ONE,
        scripts: enum_map::EnumMap::default(),
    };
    reaction.scripts[Script::Broken] = vec![Step::Show {
        pattern,
        frames: Frames::ONE,
    }];
    Place::Running(Running {
        reaction: Arc::new(reaction),
        script: Script::Broken,
        grows_back_as: None,
        cell: Pair { x: 0, y: 0 },
        next: 0,
        wait: Frames::ONE,
    })
}

/// The room's size in cells, reaching every cell of every line a frame draws.
fn drawing_room_size(frame: &DrawFrameRow) -> Pair<usize> {
    let step_lines = frame.draws.iter().flat_map(|draw| match draw {
        DrawRow::Step(rows) => rows.as_slice(),
        DrawRow::Other(_) => &[],
    });
    step_lines.fold(Pair { x: 1, y: 1 }, |size, row| {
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

/// Runs one drawing frame through the model: each draw at its place in the run's order, from
/// place 39 down, a step's draw as a running reaction and another part's as its reaction's place
/// with its draws; then the frame's step, with no requests, against its view.
fn run_drawing_frame(rules: &Rules, labels: &Labels, frame: &DrawFrameRow) -> Vec<Line> {
    let mut places = Places::default();
    let mut others = OtherParts {
        transfers_before: frame.others.unwrap_or(0),
        draws: Vec::new(),
    };
    for (order, draw) in frame.draws.iter().enumerate() {
        let number = PLACE_COUNT
            .checked_sub(order.saturating_add(1))
            .expect("a draw for each place");
        places.0[number] = match draw {
            DrawRow::Step(rows) => drawing_reaction(labels, rows),
            DrawRow::Other(row) => {
                others.draws.push(OtherDraw {
                    place: PlaceNumber::new(number).expect("a place"),
                    transfers: row.transfers.unwrap_or(0),
                    lines: lines(labels, row.lines.as_deref().unwrap_or_default()),
                });
                Place::OtherPart
            }
        };
    }
    let size = drawing_room_size(frame);
    let mut state = State {
        tiles: Grid::new(vec![vec![plain(); size.x]; size.y]).expect("rows of one length"),
        places,
        screens: Grid::new(Vec::new()).expect("no screens"),
    };
    let view = View(cell(frame.view));
    state
        .step(rules, &[], Set::default(), Run::Runs, view, &others)
        .expect("no request")
        .drawn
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
        differ(
            &format!("frame {number} drawn"),
            &drawn,
            &lines(&labels, &expected.drawn),
            &mut out,
        );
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

fn differ_grid<T: PartialEq + Debug>(
    field: &str,
    actual: &Grid<T>,
    expected: &Grid<T>,
    out: &mut Vec<String>,
) {
    if actual.rows().len() != expected.rows().len() {
        differ(field, &actual.rows(), &expected.rows(), out);
        return;
    }
    for (y, (got, want)) in actual.rows().iter().zip(expected.rows()).enumerate() {
        for (x, (got, want)) in got.iter().zip(want).enumerate() {
            differ(&format!("{field} ({x}, {y})"), got, want, out);
        }
    }
}

fn check(rules: &Rules, reactions: &Reactions, vector: &Vector) -> Vec<String> {
    let mut state = before(reactions, vector);
    let report = run_frame(rules, &mut state, vector.frame.as_ref());
    let (expected, expected_report) = after(reactions, vector);
    let mut out = Vec::new();
    differ_grid("cell", &state.tiles, &expected.tiles, &mut out);
    for (number, (got, want)) in state.places.0.iter().zip(&expected.places.0).enumerate() {
        differ(&format!("place {number}"), got, want, &mut out);
    }
    differ_grid("screen", &state.screens, &expected.screens, &mut out);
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
    out
}

fn known_entry(name: &str) -> bool {
    CATALOGUE
        .iter()
        .any(|behaviour| format!("{:?}", behaviour.id) == name)
}

#[test]
fn every_vector_passes() {
    let file = parse();
    let reactions = reactions(&file);
    let mut failures = Vec::new();
    for vector in &file.vector {
        let id = vector.id();
        assert_eq!(vector.source(), "constructed", "{id}: unknown source");
        for entry in vector.entries() {
            assert!(known_entry(entry), "{id}: unknown entry {entry}");
        }
        let rules = rules(vector.rules());
        let differences = match vector {
            VectorRow::Blocks(vector) => check(&rules, &reactions, vector),
            VectorRow::Drawing(vector) => check_drawing(&rules, vector),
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

#[test]
fn every_entry_checked_by_vectors_has_one() {
    let file = parse();
    for behaviour in CATALOGUE {
        let name = format!("{:?}", behaviour.id);
        let entries = CATALOGUE.iter().filter(|other| other.id == behaviour.id);
        assert_eq!(entries.count(), 1, "{name} is catalogued once");
        if behaviour.checked == Checked::ByVectors {
            let checked = file
                .vector
                .iter()
                .any(|vector| vector.entries().contains(&name));
            assert!(checked, "{name} is checked by vectors but none names it");
        }
    }
}
