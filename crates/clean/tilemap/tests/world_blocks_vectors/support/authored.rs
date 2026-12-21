use core::num;
use std::collections::BTreeMap;

use crate::{MetRow, SlopeRow, SquareRow, SurfaceRow, cell, differ, flip, met, plain, slope_shape};
use player::pose::{Body, LandedFrom, Turn};
use serde::{Deserialize, Serialize};
use tilemap::{
    DoorContact, DoorExit, DoorLeads, DoorRefusal, MissingShape, MotionRefusal, PackedSlope,
    PackedSlopes, RoomCells, RoomContent, RoomWorld, SlopeRefusal, SlopeShapes,
};
use types::room_cell::{
    CellKind, DoorPlace, Mark, RoomCell, RoomMarkFlag, ShapeNumber, SlopeMark, TerrainGeometry,
};
use types::{
    Block, Cell, DoorwayId, Fixed, GridCell, Heading, Pair, Parts, Span, SpanLength, SpanWay,
    World, ZERO, fixed,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum JumpPress {
    Pressed,
    Absent,
}

type At = (u16, u16);

#[derive(Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum Authored {
    AuthoredDoor(Box<DoorsRow>),
    AuthoredTerrain(Box<TerrainRoomRow>),
}

impl Authored {
    pub(crate) fn id(&self) -> &str {
        match self {
            Self::AuthoredDoor(row) => &row.id,
            Self::AuthoredTerrain(row) => &row.id,
        }
    }

    pub(crate) fn source(&self) -> &str {
        match self {
            Self::AuthoredDoor(row) => &row.source,
            Self::AuthoredTerrain(row) => &row.source,
        }
    }

    pub(crate) fn check(&self) -> Vec<String> {
        match self {
            Self::AuthoredDoor(row) => row.check_contacts(|_, _| {}),
            Self::AuthoredTerrain(row) => row.check(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DoorsRow {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    size: (u8, u16),
    version: String,
    placements: Vec<PlacementRow>,
    pub arrivals: Vec<ArrivalRow>,
    asks: Vec<At>,
    contacts: Vec<ContactRow>,
    approaches: Vec<ApproachRow>,
    #[serde(rename = "move")]
    movement: DoorMove,
    stage: Vec<DoorStage>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacementRow {
    key: u16,
    version: String,
    footprint: Vec<At>,
    exit: ExitRow,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ExitRow {
    Passage(u16),
    NoPassage(NoPassage),
}

#[derive(Deserialize)]
enum NoPassage {
    NoPassage,
}

impl ExitRow {
    const fn exit(&self) -> DoorLeads {
        match *self {
            Self::Passage(exit) => DoorLeads::ToAnotherRoom(DoorwayId(exit)),
            Self::NoPassage(NoPassage::NoPassage) => DoorLeads::Nowhere,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrivalRow {
    pub doorway: u16,
    pub room: String,
    pub position: At,
    pub way: Heading,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ContactRow {
    Passage((String, u16)),
    NoExit((String,)),
}

impl ContactRow {
    fn answer(&self) -> (&str, Option<DoorwayId>) {
        match self {
            Self::Passage((block, exit)) => (block, Some(DoorwayId(*exit))),
            Self::NoExit((block,)) => (block, None),
        }
    }

    fn block(&self) -> Block {
        let (block, _) = self.answer();
        if block == "Air" {
            Block::Air
        } else {
            assert_eq!(block, "Solid");
            Block::Solid
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ApproachRow {
    name: String,
    position: At,
    body: Body,
    action: DoorAction,
    radius: At,
}

#[derive(Deserialize, PartialEq, Eq, Debug)]
enum DoorAction {
    Rolling,
    Running,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorMove {
    speed_x: String,
    facing: Heading,
    pad: Vec<String>,
    jump_pressed: JumpPress,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorStage {
    redirect: Option<RedirectRow>,
    contacts: Option<Vec<ContactRow>>,
    transition: Vec<TransitionRow>,
    seal: Option<At>,
    save: Option<CheckpointSave>,
    fresh: Option<FreshDoors>,
    restore: Option<CheckpointRestore>,
    unseal: Option<At>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RedirectRow {
    key: u16,
    exit: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FreshDoors {
    contacts: Vec<ContactRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransitionRow {
    pub approach: String,
    pub reached: Vec<At>,
    pub doorway: Option<u16>,
    pub room: Option<String>,
    pub position: Option<At>,
    pub travel: Option<Heading>,
    pub passage: Option<PassageOutcome>,
}

#[derive(Deserialize)]
pub enum PassageOutcome {
    NoPassage,
}

struct Reach {
    cells: Vec<Cell>,
    end: ApproachEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ApproachEnd {
    Clear,
    Blocked,
}

fn empty(size: (u8, u16)) -> RoomCells {
    RoomCells::new(
        size.0,
        Vec::from_iter(std::iter::repeat_n(
            plain(),
            usize::from(size.0)
                .checked_mul(usize::from(size.1))
                .unwrap(),
        )),
    )
    .unwrap()
}

pub(crate) fn world<'a>(cells: &'a RoomCells, content: &'a RoomContent) -> RoomWorld<'a> {
    RoomWorld {
        cells,
        content,
        enemies: &[],
    }
}

fn live_block(cells: &RoomCells, content: &RoomContent, at: At) -> Result<Block, MotionRefusal> {
    let room = world(cells, content);
    room.span(Span::one(GridCell::try_from(cell(at)).unwrap()))().map(|met| met.block)
}

#[derive(Serialize, Deserialize)]
struct SavedCells {
    cells: RoomCells,
}

fn save(cells: &RoomCells) -> String {
    toml::to_string(&SavedCells {
        cells: cells.clone(),
    })
    .unwrap()
}

fn restore(fresh: &mut RoomCells, saved: &str) {
    fresh.clone_from(&toml::from_str::<SavedCells>(saved).unwrap().cells);
}

fn fixed_value(value: &str) -> Fixed {
    let negative = value.starts_with('-');
    let (whole, sub) = value
        .trim_start_matches(['+', '-'])
        .split_once('.')
        .unwrap();
    let word = |s| u16::from_str_radix(s, 16).unwrap();
    let magnitude = fixed(core::num::Wrapping(word(whole)), word(sub));
    if negative { -magnitude } else { magnitude }
}

impl DoorsRow {
    fn placements(&self) -> impl Iterator<Item = &PlacementRow> {
        self.placements
            .iter()
            .filter(|row| row.version == self.version)
    }

    fn content(&self) -> RoomContent {
        RoomContent {
            reactions: BTreeMap::new(),
            doors: self
                .placements()
                .map(|row| DoorExit {
                    key: DoorPlace(row.key),
                    exit: row.exit.exit(),
                })
                .collect(),
        }
    }

    fn prepare(&self) -> RoomCells {
        let mut cells = empty(self.size);
        let footprints = self.placements().flat_map(|row| {
            row.footprint
                .iter()
                .copied()
                .map(|at| (DoorPlace(row.key), cell(at)))
        });
        cells.place_doors(footprints).unwrap();
        cells
    }

    fn placement_at(&self, at: At) -> Option<&PlacementRow> {
        self.placements().find(|row| row.footprint.contains(&at))
    }

    fn expected_contact(&self, at: At, answer: Option<&ContactRow>) -> DoorContact {
        let Some(door) = self.placement_at(at) else {
            return DoorContact::NotDoor;
        };
        let place = DoorPlace(door.key);
        if let Some(answer) = answer {
            return match answer.answer().1 {
                Some(exit) => DoorContact::Passage { place, exit },
                None if door.exit.exit() == DoorLeads::Nowhere => DoorContact::NoPassage(place),
                None => DoorContact::NotDoor,
            };
        }
        match door.exit.exit() {
            DoorLeads::ToAnotherRoom(exit) => DoorContact::Passage { place, exit },
            DoorLeads::Nowhere => DoorContact::NoPassage(place),
        }
    }

    fn contacts(&self, live: &RoomWorld<'_>, expected: &[ContactRow], out: &mut Vec<String>) {
        assert_eq!(self.asks.len(), expected.len());
        for (&at, want) in self.asks.iter().zip(expected) {
            differ(
                &format!("collision {at:?}"),
                &live_block(live.cells, live.content, at),
                &Ok(want.block()),
                out,
            );
        }
        let reached = self.asks.iter().copied().map(cell);
        let contacts: Vec<_> = self
            .asks
            .iter()
            .copied()
            .zip(expected)
            .map(|(at, answer)| self.expected_contact(at, Some(answer)))
            .collect();
        differ(
            "ordered contacts",
            &live.door_contacts(reached),
            &Ok(contacts),
            out,
        );
    }

    fn check_unlisted(&self, cells: &RoomCells, content: &RoomContent) {
        let door = self.placements().next().unwrap();
        let key = DoorPlace(door.key);
        let at = cell(door.footprint[0]);
        let mut unlisted = content.clone();
        unlisted.doors.retain(|placed| placed.key != key);
        let live = world(cells, &unlisted);
        let span = Span::one(GridCell::try_from(at).unwrap());
        let refusal = DoorRefusal::Unlisted(key);
        assert_eq!(live.span(span)().map(|met| met.block), Ok(Block::Solid));
        assert_eq!(cells.door_contact(&unlisted, at), Err(refusal));
        let outside = cell((u16::from(self.size.0), 0));
        assert_eq!(live.door_contacts([outside, at]), Err(refusal));
        let contact = self.expected_contact(door.footprint[0], None);
        assert_eq!(
            cells.door_contact(content, outside),
            Ok(DoorContact::NotDoor)
        );
        assert_eq!(
            world(cells, content).door_contacts([at, outside, at]),
            Ok(vec![contact, DoorContact::NotDoor, contact])
        );
    }

    fn leading_edge(&self, approach: &ApproachRow) -> Span {
        let movement = &self.movement;
        assert_eq!(movement.facing, Heading::Right);
        assert_eq!(movement.pad, ["right"]);
        assert_eq!(movement.jump_pressed, JumpPress::Absent);
        match approach.action {
            DoorAction::Rolling => assert_eq!(approach.body, Body::SpringBall),
            DoorAction::Running => assert_eq!(approach.body, Body::Upright),
        }
        let ((x, y), (wide, high)) = (approach.position, approach.radius);
        let edge = (types::px(num::Wrapping(x) + num::Wrapping(wide))
            + fixed_value(&movement.speed_x))
        .pixel();
        let top = num::Wrapping(y) - num::Wrapping(high);
        let room_bottom = self.size.1.checked_mul(16).unwrap().checked_sub(1).unwrap();
        let bottom = (num::Wrapping(y) + num::Wrapping(high) - num::Wrapping(1))
            .min(num::Wrapping(room_bottom));
        Span {
            first: GridCell::holding(Pair { x: edge, y: top }),
            way: SpanWay::Down,
            length: SpanLength::across(top, bottom),
        }
    }

    fn reached(&self, live: &impl World<Reason = MotionRefusal>, approach: &ApproachRow) -> Reach {
        let span = self.leading_edge(approach);
        let mut answer = live.span(span);
        let mut reach = Reach {
            cells: Vec::new(),
            end: ApproachEnd::Clear,
        };
        let mut offsets = 0..span.length.get();
        while reach.end == ApproachEnd::Clear
            && let Some(offset) = offsets.next()
        {
            reach.cells.push(Cell {
                x: span.first.x(),
                y: span.first.y().checked_add(offset).unwrap(),
            });
            reach.end = match answer()
                .expect("an approach within the authored room")
                .block
            {
                Block::Air => ApproachEnd::Clear,
                Block::Solid => ApproachEnd::Blocked,
                other @ (Block::Answered
                | Block::Slope(_)
                | Block::Stepped(_)
                | Block::StandsFor(_)) => panic!("door approach met {other:?}"),
            };
        }
        reach
    }

    fn approaches(
        &self,
        live: &RoomWorld<'_>,
        (rows, expected): (&[TransitionRow], &[ContactRow]),
        observe: &mut impl FnMut(&[DoorContact], &TransitionRow),
    ) -> Vec<String> {
        let mut out = Vec::new();
        let answer_at = |at| {
            self.asks
                .iter()
                .position(|&ask| ask == at)
                .map(|i| &expected[i])
        };
        for row in rows {
            let approach = self
                .approaches
                .iter()
                .find(|a| a.name == row.approach)
                .unwrap();
            let reach = self.reached(live, approach);
            let footprint: Vec<_> = reach
                .cells
                .iter()
                .map(|at| (at.x, at.y))
                .filter(|&at| self.placement_at(at).is_some())
                .collect();
            differ(
                &format!("{} reached footprint", row.approach),
                &footprint,
                &row.reached,
                &mut out,
            );
            let blocked = row
                .reached
                .iter()
                .copied()
                .filter_map(answer_at)
                .any(|answer| answer.answer().0 == "Solid");
            differ(
                &format!("{} blocked", row.approach),
                &(reach.end == ApproachEnd::Blocked),
                &blocked,
                &mut out,
            );
            let contacts = live.door_contacts(reach.cells.iter().copied()).unwrap();
            let expected_contacts: Vec<_> = reach
                .cells
                .iter()
                .map(|at| (at.x, at.y))
                .map(|at| self.expected_contact(at, answer_at(at)))
                .collect();
            differ(
                &format!("{} ordered contacts", row.approach),
                &contacts,
                &expected_contacts,
                &mut out,
            );
            observe(&contacts, row);
        }
        out
    }

    pub(crate) fn check_contacts(
        &self,
        mut observe: impl FnMut(&[DoorContact], &TransitionRow),
    ) -> Vec<String> {
        let mut out = Vec::new();
        let mut run = DoorRun {
            row: self,
            content: self.content(),
            edited: self.prepare(),
            restored: None,
            checkpoint: None,
            sealed: None,
            expected: &self.contacts,
        };
        self.contacts(&world(&run.edited, &run.content), run.expected, &mut out);
        self.check_unlisted(&run.edited, &run.content);
        for stage in &self.stage {
            run.stage(stage, &mut observe, &mut out);
        }
        out
    }
}

#[derive(Serialize, Deserialize)]
struct SavedDoorRoom {
    cells: RoomCells,
    content: RoomContent,
}

struct DoorRun<'r> {
    row: &'r DoorsRow,
    content: RoomContent,
    edited: RoomCells,
    restored: Option<SavedDoorRoom>,
    checkpoint: Option<String>,
    sealed: Option<RoomCell>,
    expected: &'r [ContactRow],
}

impl<'r> DoorRun<'r> {
    fn stage(
        &mut self,
        stage: &'r DoorStage,
        observe: &mut impl FnMut(&[DoorContact], &TransitionRow),
        out: &mut Vec<String>,
    ) {
        if let Some(redirect) = &stage.redirect {
            self.content
                .doors
                .iter_mut()
                .find(|door| door.key == DoorPlace(redirect.key))
                .unwrap()
                .exit = DoorLeads::ToAnotherRoom(DoorwayId(redirect.exit));
        }
        if let Some(at) = stage.seal {
            let target = self.edited.get_mut(cell(at)).unwrap();
            self.sealed = Some(target.clone());
            target.kind = CellKind::Solid;
        }
        if stage.save.is_some() {
            self.checkpoint = Some(
                toml::to_string(&SavedDoorRoom {
                    cells: self.edited.clone(),
                    content: self.content.clone(),
                })
                .unwrap(),
            );
        }
        if let Some(fresh) = &stage.fresh {
            let room = self.row.prepare();
            self.row
                .contacts(&world(&room, &self.content), &fresh.contacts, out);
            self.restored = Some(self.reopened(stage, room));
        }
        if let Some(at) = stage.unseal {
            self.unseal(cell(at));
        }
        if let Some(contacts) = &stage.contacts {
            self.expected = contacts;
        }
        let live = core::iter::once((&self.edited, &self.content)).chain(
            self.restored
                .iter()
                .map(|room| (&room.cells, &room.content)),
        );
        for (cells, content) in live {
            let live = world(cells, content);
            self.row.contacts(&live, self.expected, out);
            let differences =
                self.row
                    .approaches(&live, (&stage.transition, self.expected), observe);
            out.extend(differences);
        }
    }

    fn reopened(&self, stage: &DoorStage, fresh: RoomCells) -> SavedDoorRoom {
        match stage.restore {
            Some(_) => {
                toml::from_str::<SavedDoorRoom>(self.checkpoint.as_deref().unwrap()).unwrap()
            }
            None => SavedDoorRoom {
                cells: fresh,
                content: self.content.clone(),
            },
        }
    }

    fn unseal(&mut self, at: Cell) {
        let original = self.sealed.take().unwrap();
        *self.edited.get_mut(at).unwrap() = original.clone();
        if let Some(room) = &mut self.restored {
            *room.cells.get_mut(at).unwrap() = original;
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GeometryCheck {
    at: At,
    meets: MetRow,
}

#[derive(Deserialize)]
enum TerrainLoad {
    Refused,
}

#[derive(Deserialize)]
enum TerrainMovement {
    Compare,
}

#[derive(Deserialize)]
enum CheckpointSave {
    Saved,
}

#[derive(Deserialize)]
enum CheckpointRestore {
    Requested,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainRoomRow {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    size: (u8, u16),
    #[serde(rename = "version")]
    _version: String,
    terrain: Vec<TerrainRow>,
    cells: Vec<TerrainCell>,
    #[serde(default)]
    geometry: Vec<GeometryCheck>,
    load: Option<TerrainLoad>,
    #[serde(default)]
    probe: Vec<ProbeRow>,
    movement: Option<TerrainMove>,
    #[serde(default)]
    stage: Vec<TerrainStage>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TerrainRow {
    Square(TerrainSquare),
    Surface(TerrainSurface),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainSquare {
    key: u16,
    square: [types::Quarter; 4],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainSurface {
    key: u16,
    depths: [u8; 16],
    factor: u16,
}

impl TerrainRow {
    fn shape(&self) -> (ShapeNumber, tilemap::SlopeShape) {
        let (key, row) = match self {
            Self::Square(row) => (row.key, SlopeRow::Square(SquareRow { square: row.square })),
            Self::Surface(row) => (
                row.key,
                SlopeRow::Surface(SurfaceRow {
                    depths: row.depths,
                    factor: row.factor,
                }),
            ),
        };
        (ShapeNumber(key), slope_shape(&row))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainCell {
    at: At,
    shape: u16,
    flip: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainStage {
    replace: Option<ReplaceTerrain>,
    at: Option<At>,
    meets: MetRow,
    movement: Option<TerrainMovement>,
    save: Option<CheckpointSave>,
    fresh: Option<FreshTerrain>,
    restore: Option<CheckpointRestore>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FreshTerrain {
    meets: MetRow,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplaceTerrain {
    at: At,
    stepped: [types::Quarter; 4],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProbeRow {
    at: At,
    before: BeforeMove,
    pose: TerrainPose,
    pad: Vec<String>,
    #[serde(default)]
    pressed: Vec<String>,
    jump_pressed: JumpPress,
    after: ProbeCut,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BeforeMove {
    position: [String; 2],
    speed_x: Option<String>,
    speed_y: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainPose {
    body: Body,
    action: TerrainAction,
    facing: types::Facing,
    radius: At,
    turn: Option<Turn>,
    landed_from: Option<LandedFrom>,
}

#[derive(Deserialize, PartialEq, Eq, Debug)]
enum TerrainAction {
    Turning,
    Spinning,
    Falling,
    Landing,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProbeCut {
    x: String,
    y: String,
    speed_x: Option<String>,
    speed_y: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainMove {
    before: BeforeMove,
    pose: TerrainPose,
    next_pose: TerrainPose,
    pad: Vec<String>,
    jump_pressed: JumpPress,
    after: BeforeMove,
}

impl TerrainRoomRow {
    fn prepare(&self) -> Result<RoomCells, MissingShape> {
        let mut cells = empty(self.size);
        let shapes = SlopeShapes(self.terrain.iter().map(TerrainRow::shape).collect());
        let slopes = PackedSlopes(
            self.cells
                .iter()
                .map(|row| PackedSlope {
                    at: cell(row.at),
                    shape: ShapeNumber(row.shape),
                    flip: flip(&row.flip),
                    flag: RoomMarkFlag::Clear,
                })
                .collect(),
        );
        match shapes.place_packed(&mut cells, &slopes) {
            Ok(()) => (),
            Err(SlopeRefusal::MissingShape(shape)) => return Err(shape),
            Err(SlopeRefusal::Outside(at)) => panic!("terrain fixture outside room: {at:?}"),
        }
        Ok(cells)
    }

    fn check(&self) -> Vec<String> {
        let room = self.prepare();
        if self.load.is_some() {
            assert_eq!(
                room.unwrap_err(),
                MissingShape(ShapeNumber(self.cells[0].shape))
            );
            return Vec::new();
        }
        let room = room.unwrap();
        let content = RoomContent {
            doors: Vec::new(),
            reactions: BTreeMap::new(),
        };
        let mut out = Vec::new();
        for GeometryCheck { at, meets } in &self.geometry {
            differ(
                &format!("geometry {at:?}"),
                &live_block(&room, &content, *at),
                &met(meets),
                &mut out,
            );
        }
        for probe in &self.probe {
            probe.check(&room, &content);
        }
        out.extend(check_stages(self, room, &content));
        out
    }
}

fn check_stages(row: &TerrainRoomRow, mut room: RoomCells, content: &RoomContent) -> Vec<String> {
    let mut out = Vec::new();
    let mut checkpoint = None;
    for stage in &row.stage {
        let at = stage.apply(&mut room);
        if let Some(fresh) = &stage.fresh {
            room = row.prepare().unwrap();
            differ(
                "fresh geometry",
                &live_block(&room, content, at),
                &met(&fresh.meets),
                &mut out,
            );
        }
        if stage.restore.is_some() {
            restore(&mut room, checkpoint.as_deref().unwrap());
        }
        differ(
            "live geometry",
            &live_block(&room, content, at),
            &met(&stage.meets),
            &mut out,
        );
        if stage.movement.is_some() {
            row.movement.as_ref().unwrap().check(&room, content);
        }
        if stage.save.is_some() {
            checkpoint = Some(save(&room));
        }
    }
    out
}

impl TerrainStage {
    fn apply(&self, room: &mut RoomCells) -> At {
        let Some(row) = &self.replace else {
            return self.at.unwrap();
        };
        let [a, b, c, d] = row.stepped;
        let target = room.get_mut(cell(row.at)).unwrap();
        let Mark::Slope(mark) = target.mark else {
            panic!("expected terrain")
        };
        target.mark = Mark::Slope(SlopeMark {
            geometry: TerrainGeometry::Quarters([[a, b], [c, d]]),
            ..mark
        });
        row.at
    }
}

impl ProbeRow {
    fn check(&self, room: &RoomCells, content: &RoomContent) {
        let Ok(Block::Slope(surface)) = live_block(room, content, self.at) else {
            panic!("expected surface")
        };
        let [x, y] = self
            .before
            .position
            .each_ref()
            .map(|value| fixed_value(value));
        assert_eq!(self.jump_pressed, JumpPress::Absent);
        assert_eq!(self.pose.body, Body::Upright);
        match &self.pose.action {
            TerrainAction::Turning => {
                assert_eq!(self.pose.turn, Some(Turn::Ground));
                assert_eq!(self.pose.facing, types::Facing::Right);
                assert_eq!(self.pad, ["run", "right", "aim_down"]);
                assert_eq!(self.pressed, ["aim_down"]);
                assert_eq!(surface.faces, types::SlopeFaces::Floor);
                let speed = fixed_value(self.after.speed_x.as_deref().unwrap());
                let scaled =
                    num::Wrapping(speed.0.checked_mul(u32::from(surface.factor.0)).unwrap() / 256);
                assert_eq!(x + scaled, fixed_value(&self.after.x));
            }
            TerrainAction::Spinning => {
                const CELL_PIXELS: u16 = 16;
                assert_eq!(self.pose.facing, types::Facing::Left);
                assert_eq!(self.pad, ["left", "jump"]);
                assert_eq!(self.pressed, <[String; 0]>::default());
                assert_eq!(surface.faces, types::SlopeFaces::Ceiling);
                let moved = x + fixed_value(self.before.speed_x.as_deref().unwrap());
                assert_eq!(moved, fixed_value(&self.after.x));
                let column = usize::from(moved.pixel().0 % CELL_PIXELS);
                let depth = surface.depth[column].0;
                let top = (y.pixel() - num::Wrapping(self.pose.radius.1)).0 % CELL_PIXELS;
                let ceiling = CELL_PIXELS.saturating_sub(depth);
                let correction = ceiling.saturating_sub(top);
                assert_eq!(
                    y + types::px(num::Wrapping(correction)),
                    fixed_value(&self.after.y)
                );
                assert_eq!(fixed_value(self.before.speed_y.as_deref().unwrap()), ZERO);
                assert!(!fixed_value(self.after.speed_y.as_deref().unwrap()).negative());
            }
            other @ (TerrainAction::Falling | TerrainAction::Landing) => {
                panic!("unexpected probe pose {other:?}")
            }
        }
    }
}

impl TerrainMove {
    fn check(&self, room: &RoomCells, content: &RoomContent) {
        assert_eq!(self.pose.action, TerrainAction::Falling);
        assert_eq!(self.next_pose.action, TerrainAction::Landing);
        assert_eq!(self.next_pose.landed_from, Some(LandedFrom::Jump));
        assert_eq!(self.pad, <[String; 0]>::default());
        assert_eq!(self.jump_pressed, JumpPress::Absent);
        let [x, y] = self
            .before
            .position
            .each_ref()
            .map(|value| fixed_value(value));
        let speed = fixed_value(self.before.speed_y.as_deref().unwrap());
        let foot = y + speed + types::px(core::num::Wrapping(self.pose.radius.1));
        let first = GridCell::holding(Pair {
            x: x.pixel(),
            y: foot.pixel(),
        });
        let Ok(Block::Stepped(quarters)) = live_block(room, content, (first.x(), first.y())) else {
            panic!("expected stepped terrain")
        };
        let (column, row) = (
            usize::from(x.pixel().0 % 16 / 8),
            usize::from(foot.pixel().0 % 16 / 8),
        );
        assert_eq!(quarters[row][column], types::Quarter::Solid);
        let surface = foot.pixel().0 & !7;
        let landing = fixed(
            num::Wrapping(surface) - num::Wrapping(self.pose.radius.1),
            u16::MAX,
        );
        assert_eq!(
            [x, landing],
            self.after
                .position
                .each_ref()
                .map(|value| fixed_value(value))
        );
        assert_eq!(fixed_value(self.after.speed_y.as_deref().unwrap()), ZERO);
        assert_eq!(fixed_value(self.after.speed_x.as_deref().unwrap()), ZERO);
    }
}
