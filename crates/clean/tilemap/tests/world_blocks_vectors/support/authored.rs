use core::num;
use core::ops::ControlFlow;

use crate::{
    MetRow, SlopeRow, SquareRow, SurfaceRow, VectorPoint, differ, met, plain, slope_shape,
};
use player::pose::{Body, LandedFrom, Turn};
use serde::{Deserialize, Serialize};
use tilemap::{
    DoorContact, DoorExit, DoorExits, DoorLeads, DoorRefusal, DoorStamp, MissingShape,
    MotionRefusal, PackedSlope, PackedSlopes, RoomCells, RoomContent, RoomWorld, SlopeRefusal,
    SlopeShapes,
};
use types::room_cell::{
    CellKind, DoorPlace, Mark, RoomCell, RoomMarkFlag, ShapeNumber, SlopeMark, TerrainGeometry,
};
use types::{
    Block, Cell, DoorwayId, Fixed, GridCell, Heading, Pair, Parts, Span, SpanLength, SpanWay,
    World, ZERO, fixed,
};
use vector_file::NonEmpty;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum JumpPress {
    Pressed,
    Absent,
}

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
            Self::AuthoredDoor(row) => row.check_contacts(unobserved),
            Self::AuthoredTerrain(row) => row.check(),
        }
    }
}

const fn unobserved(_: &[DoorContact], _: &TransitionRow) {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DoorsRow {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    size: RoomSize,
    version: String,
    placements: Vec<PlacementRow>,
    pub arrivals: Vec<ArrivalRow>,
    contacts: NonEmpty<ContactRow>,
    approaches: Vec<ApproachRow>,
    #[serde(rename = "move")]
    movement: DoorMove,
    stage: NonEmpty<DoorStage>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacementRow {
    key: DoorPlace,
    version: String,
    footprint: Vec<VectorPoint<u16>>,
    exit: ExitRow,
}

impl PlacementRow {
    fn stamp(&self, at: VectorPoint<u16>) -> DoorStamp {
        DoorStamp {
            door: self.key,
            at: at.pair(),
        }
    }

    fn declaration(&self) -> DoorExit {
        DoorExit {
            key: self.key,
            exit: self.exit.exit(),
        }
    }

    fn expected_contact(&self, check: Option<&ContactRow>) -> DoorContact {
        let place = self.key;
        match check.map(|row| row.exit) {
            Some(Some(exit)) => DoorContact::Passage { place, exit },
            authored => match (authored, self.exit.exit()) {
                (None, DoorLeads::ToAnotherRoom(exit)) => DoorContact::Passage { place, exit },
                (_, DoorLeads::Nowhere) => DoorContact::NoPassage(place),
                (Some(_), DoorLeads::ToAnotherRoom(_)) => DoorContact::NotDoor,
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ExitRow {
    Passage(DoorwayId),
    NoPassage(NoPassage),
}

#[derive(Deserialize)]
enum NoPassage {
    NoPassage,
}

impl ExitRow {
    const fn exit(&self) -> DoorLeads {
        match self {
            &Self::Passage(exit) => DoorLeads::ToAnotherRoom(exit),
            Self::NoPassage(NoPassage::NoPassage) => DoorLeads::Nowhere,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrivalRow {
    pub doorway: u16,
    pub room: String,
    pub position: VectorPoint<u16>,
    pub way: Heading,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContactRow {
    at: VectorPoint<u16>,
    block: ContactBlock,
    exit: Option<DoorwayId>,
}

impl ContactRow {
    fn collision(&self, live: &RoomWorld<'_>) -> Option<String> {
        differ(
            &format!("collision {:?}", self.at),
            &live_block(live.cells, live.content, self.at),
            &Ok(self.block.expected()),
        )
    }
}

#[derive(Clone, Copy, Deserialize)]
enum ContactBlock {
    Air,
    Solid,
}

impl ContactBlock {
    const fn expected(self) -> Block {
        match self {
            Self::Air => Block::Air,
            Self::Solid => Block::Solid,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ApproachRow {
    name: String,
    position: VectorPoint<u16>,
    body: Body,
    action: DoorAction,
    radius: VectorPoint<u16>,
}

#[derive(Deserialize, PartialEq, Eq, Debug)]
enum DoorAction {
    Rolling,
    Running,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorMove {
    speed_x: Fixed,
    facing: Heading,
    pad: Vec<PadButton>,
    jump_pressed: JumpPress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PadButton {
    AimDown,
    Jump,
    Left,
    Right,
    Run,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorStage {
    redirect: Option<RedirectRow>,
    contacts: Option<NonEmpty<ContactRow>>,
    transition: NonEmpty<TransitionRow>,
    seal: Option<VectorPoint<u16>>,
    save: Option<CheckpointSave>,
    fresh: Option<FreshDoors>,
    restore: Option<CheckpointRestore>,
    unseal: Option<VectorPoint<u16>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RedirectRow {
    key: DoorPlace,
    exit: DoorwayId,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FreshDoors {
    contacts: NonEmpty<ContactRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransitionRow {
    pub approach: String,
    pub reached: Vec<VectorPoint<u16>>,
    pub doorway: Option<u16>,
    pub room: Option<String>,
    pub position: Option<VectorPoint<u16>>,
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

#[derive(Clone, Copy, Deserialize)]
struct RoomSize {
    width: u8,
    height: u16,
}

fn empty(size: RoomSize) -> RoomCells {
    RoomCells::new(
        size.width,
        Vec::from_iter(std::iter::repeat_n(
            plain(),
            usize::from(size.width)
                .checked_mul(usize::from(size.height))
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

fn live_block(
    cells: &RoomCells,
    content: &RoomContent,
    at: VectorPoint<u16>,
) -> Result<Block, MotionRefusal> {
    let room = world(cells, content);
    room.inside_sample(GridCell::try_from(at.pair()).unwrap())
        .map(|met| met.block)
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

impl DoorsRow {
    fn placements(&self) -> Vec<&PlacementRow> {
        self.placements
            .iter()
            .filter(|row| row.version == self.version)
            .collect()
    }

    fn content(&self) -> RoomContent {
        let exits = self.placements().into_iter().map(PlacementRow::declaration);
        RoomContent {
            doors: DoorExits::new(exits.collect()).unwrap(),
            ..RoomContent::default()
        }
    }

    fn prepare(&self) -> RoomCells {
        let mut cells = empty(self.size);
        let footprints = self
            .placements()
            .into_iter()
            .flat_map(|row| row.footprint.iter().copied().map(|at| row.stamp(at)))
            .collect::<Vec<DoorStamp>>();
        cells.place_doors(&footprints).unwrap();
        cells
    }

    fn placement_at(&self, at: VectorPoint<u16>) -> Option<&PlacementRow> {
        self.placements()
            .into_iter()
            .find(|row| row.footprint.contains(&at))
    }

    fn expected_contact(&self, at: VectorPoint<u16>, answer: Option<&ContactRow>) -> DoorContact {
        match self.placement_at(at) {
            Some(door) => door.expected_contact(answer),
            None => DoorContact::NotDoor,
        }
    }

    fn contacts(&self, live: &RoomWorld<'_>, expected: &NonEmpty<ContactRow>) -> Vec<String> {
        let reached = expected
            .iter()
            .map(|check| check.at.pair())
            .collect::<Vec<Cell>>();
        let contacts: Vec<DoorContact> = expected
            .iter()
            .map(|check| self.expected_contact(check.at, Some(check)))
            .collect();
        let ordered = differ(
            "ordered contacts",
            &live.door_contacts(&reached),
            &Ok(contacts),
        );
        expected
            .iter()
            .filter_map(|check| check.collision(live))
            .chain(ordered)
            .collect()
    }

    fn check_unlisted(&self, cells: &RoomCells, content: &RoomContent) {
        let door = self.placements().into_iter().next().unwrap();
        let key = door.key;
        let &first = door
            .footprint
            .first()
            .expect("door footprint for unlisted check");
        let at = first.pair();
        let unlisted = RoomContent {
            reactions: content.reactions.clone(),
            doors: DoorExits::new(Vec::from_iter(
                content
                    .doors
                    .exits()
                    .iter()
                    .filter(|placed| placed.key != key)
                    .cloned(),
            ))
            .unwrap(),
        };
        let live = world(cells, &unlisted);
        let span = Span::one(GridCell::try_from(at).unwrap());
        let refusal = DoorRefusal::Unlisted(key);
        assert_eq!(live.span(span)().map(|met| met.block), Ok(Block::Solid));
        assert_eq!(cells.door_contact(&unlisted, at), Err(refusal));
        let outside = Pair {
            x: u16::from(self.size.width),
            y: 0,
        };
        assert_eq!(live.door_contacts(&[outside, at]), Err(refusal));
        let contact = self.expected_contact(first, None);
        assert_eq!(
            cells.door_contact(content, outside),
            Ok(DoorContact::NotDoor)
        );
        assert_eq!(
            world(cells, content).door_contacts(&[at, outside, at]),
            Ok(vec![contact, DoorContact::NotDoor, contact])
        );
    }

    fn leading_edge(&self, approach: &ApproachRow) -> Span {
        let movement = &self.movement;
        assert_eq!(movement.facing, Heading::Right);
        assert_eq!(movement.pad, [PadButton::Right]);
        assert_eq!(movement.jump_pressed, JumpPress::Absent);
        match approach.action {
            DoorAction::Rolling => assert_eq!(approach.body, Body::SpringBall),
            DoorAction::Running => assert_eq!(approach.body, Body::Upright),
        }
        let VectorPoint { x, y } = approach.position;
        let VectorPoint { x: wide, y: high } = approach.radius;
        let edge = (types::px(num::Wrapping(x) + num::Wrapping(wide)) + movement.speed_x).pixel();
        let top = num::Wrapping(y) - num::Wrapping(high);
        let room_bottom = self
            .size
            .height
            .checked_mul(16)
            .unwrap()
            .checked_sub(1)
            .unwrap();
        let bottom = (num::Wrapping(y) + num::Wrapping(high) - num::Wrapping(1))
            .min(num::Wrapping(room_bottom));
        Span {
            first: GridCell::holding(Pair { x: edge, y: top }),
            way: SpanWay::Down,
            length: SpanLength::across(top, bottom),
        }
    }

    fn reached(&self, live: &RoomWorld, approach: &ApproachRow) -> Reach {
        let span = self.leading_edge(approach);
        let mut answer = live.span(span);
        let visit = |reached: Vec<Cell>, offset| {
            let mut cells = reached;
            cells.push(Cell {
                x: span.first.x(),
                y: span.first.y().checked_add(offset).unwrap(),
            });
            let met = answer()
                .expect("an approach within the authored room")
                .block;
            approach_step(met, cells)
        };
        match (0..span.length.get()).try_fold(Vec::new(), visit) {
            ControlFlow::Continue(cells) => Reach {
                cells,
                end: ApproachEnd::Clear,
            },
            ControlFlow::Break(cells) => Reach {
                cells,
                end: ApproachEnd::Blocked,
            },
        }
    }

    pub(crate) fn check_contacts(
        &self,
        mut observe: impl FnMut(&[DoorContact], &TransitionRow),
    ) -> Vec<String> {
        let mut run = DoorRun {
            row: self,
            content: self.content(),
            edited: self.prepare(),
            restored: None,
            checkpoint: None,
            sealed: None,
            expected: self.contacts.clone(),
        };
        let first = self.contacts(&world(&run.edited, &run.content), &run.expected);
        self.check_unlisted(&run.edited, &run.content);
        let staged: Vec<String> = self
            .stage
            .iter()
            .flat_map(|stage| run.stage(stage, &mut observe))
            .collect();
        first.into_iter().chain(staged).collect()
    }
}

#[derive(Serialize, Deserialize)]
struct SavedDoorRoom {
    cells: RoomCells,
    content: RoomContent,
}

impl RedirectRow {
    fn exits(&self, content: &RoomContent) -> DoorExits {
        let key = self.key;
        let _ = content.door(key).expect("redirected door");
        let exits = content.doors.exits().iter().map(|row| DoorExit {
            key: row.key,
            exit: if row.key == key {
                DoorLeads::ToAnotherRoom(self.exit)
            } else {
                row.exit
            },
        });
        DoorExits::new(exits.collect()).unwrap()
    }
}

struct CheckedApproach {
    contacts: Vec<DoorContact>,
    differences: Vec<String>,
}

struct DoorRun<'r> {
    row: &'r DoorsRow,
    content: RoomContent,
    edited: RoomCells,
    restored: Option<SavedDoorRoom>,
    checkpoint: Option<String>,
    sealed: Option<RoomCell>,
    expected: NonEmpty<ContactRow>,
}

impl DoorRun<'_> {
    fn saved(&self) -> String {
        toml::to_string(&SavedDoorRoom {
            cells: self.edited.clone(),
            content: self.content.clone(),
        })
        .unwrap()
    }

    fn stage(
        &mut self,
        stage: &DoorStage,
        observe: &mut impl FnMut(&[DoorContact], &TransitionRow),
    ) -> Vec<String> {
        self.edit(stage);
        let fresh = self.refresh(stage);
        self.settle(stage);
        let edited = world(&self.edited, &self.content);
        let restored = self
            .restored
            .iter()
            .map(|room| world(&room.cells, &room.content));
        let worlds: Vec<String> = core::iter::once(edited)
            .chain(restored)
            .flat_map(|active_world| self.in_world(&active_world, stage, observe))
            .collect();
        fresh.into_iter().chain(worlds).collect()
    }

    fn in_world(
        &self,
        active_world: &RoomWorld<'_>,
        stage: &DoorStage,
        observe: &mut impl FnMut(&[DoorContact], &TransitionRow),
    ) -> Vec<String> {
        let contacts = self.row.contacts(active_world, &self.expected);
        let approaches = stage
            .transition
            .iter()
            .flat_map(|row| self.approach(active_world, row, observe));
        contacts.into_iter().chain(approaches).collect()
    }

    fn edit(&mut self, stage: &DoorStage) {
        if let Some(redirect) = &stage.redirect {
            self.content.doors = redirect.exits(&self.content);
        }
        if let Some(at) = stage.seal {
            let target = self.edited.get(at.pair()).unwrap();
            let solid = RoomCell {
                kind: CellKind::Solid,
                ..target.clone()
            };
            self.sealed = self.edited.replace(at.pair(), solid);
        }
        if stage.save.is_some() {
            self.checkpoint = Some(self.saved());
        }
    }

    fn refresh(&mut self, stage: &DoorStage) -> Vec<String> {
        match &stage.fresh {
            Some(fresh) => {
                let room = self.row.prepare();
                let found = self
                    .row
                    .contacts(&world(&room, &self.content), &fresh.contacts);
                self.restored = Some(self.reopened(stage, room));
                found
            }
            None => Vec::new(),
        }
    }

    fn settle(&mut self, stage: &DoorStage) {
        if let Some(at) = stage.unseal {
            self.unseal(at.pair());
        }
        if let Some(contacts) = &stage.contacts {
            self.expected = contacts.clone();
        }
    }

    fn approach(
        &self,
        live: &RoomWorld<'_>,
        row: &TransitionRow,
        observe: &mut impl FnMut(&[DoorContact], &TransitionRow),
    ) -> Vec<String> {
        let CheckedApproach {
            contacts,
            differences,
        } = self.check_approach(live, row);
        observe(&contacts, row);
        differences
    }

    fn check_approach(&self, live: &RoomWorld, row: &TransitionRow) -> CheckedApproach {
        let approach = self
            .row
            .approaches
            .iter()
            .find(|candidate| candidate.name == row.approach)
            .unwrap();
        let reach = self.row.reached(live, approach);
        let reached = self.check_reach(&reach, row);
        let actual = live.door_contacts(&reach.cells).unwrap();
        let expected: Vec<DoorContact> = reach
            .cells
            .iter()
            .copied()
            .map(VectorPoint::from)
            .map(|at| self.row.expected_contact(at, self.answer_at(at)))
            .collect();
        let ordered = differ(
            &format!("{} ordered contacts", row.approach),
            &actual,
            &expected,
        );
        CheckedApproach {
            contacts: actual,
            differences: reached.into_iter().chain(ordered).collect(),
        }
    }

    fn answer_at(&self, at: VectorPoint<u16>) -> Option<&ContactRow> {
        self.expected.iter().find(|check| check.at == at)
    }

    fn check_reach(&self, reach: &Reach, row: &TransitionRow) -> Vec<String> {
        let footprint: Vec<VectorPoint<u16>> = reach
            .cells
            .iter()
            .copied()
            .map(VectorPoint::from)
            .filter(|&at| self.row.placement_at(at).is_some())
            .collect();
        let reached = differ(
            &format!("{} reached footprint", row.approach),
            &footprint,
            &row.reached,
        );
        let solid = row
            .reached
            .iter()
            .copied()
            .filter_map(|at| self.answer_at(at))
            .find(|answer| matches!(answer.block, ContactBlock::Solid));
        let authored_end = match solid {
            Some(_) => ApproachEnd::Blocked,
            None => ApproachEnd::Clear,
        };
        let blocked = differ(
            &format!("{} blocked", row.approach),
            &reach.end,
            &authored_end,
        );
        reached.into_iter().chain(blocked).collect()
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
        let _ = self.edited.replace(at, original.clone()).unwrap();
        if let Some(room) = &mut self.restored {
            let _ = room.cells.replace(at, original).unwrap();
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GeometryCheck {
    at: VectorPoint<u16>,
    meets: MetRow,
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
    size: RoomSize,
    #[serde(rename = "version")]
    _version: String,
    terrain: Vec<TerrainRow>,
    cells: Vec<TerrainCell>,
    outcome: TerrainExpectation,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TerrainExpectation {
    Loaded(Box<LoadedTerrainChecks>),
    Refused(MissingTerrain),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MissingTerrain {
    missing_shape: ShapeNumber,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadedTerrainChecks {
    geometry: NonEmpty<GeometryCheck>,
    probe: NonEmpty<ProbeRow>,
    movement: TerrainMove,
    stage: NonEmpty<TerrainStage>,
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
    key: ShapeNumber,
    square: [types::Quarter; 4],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainSurface {
    key: ShapeNumber,
    depths: [u8; 16],
    factor: u16,
}

impl TerrainRow {
    const fn key(&self) -> ShapeNumber {
        match self {
            Self::Square(row) => row.key,
            Self::Surface(row) => row.key,
        }
    }

    fn slope(&self) -> tilemap::SlopeShape {
        slope_shape(&match self {
            Self::Square(row) => SlopeRow::Square(SquareRow { square: row.square }),
            Self::Surface(row) => SlopeRow::Surface(SurfaceRow {
                depths: row.depths,
                factor: row.factor,
            }),
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainCell {
    at: VectorPoint<u16>,
    shape: ShapeNumber,
    flip: types::Flip,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainStage {
    replace: Option<ReplaceTerrain>,
    at: Option<VectorPoint<u16>>,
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
    at: VectorPoint<u16>,
    stepped: [types::Quarter; 4],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProbeRow {
    at: VectorPoint<u16>,
    before: BeforeMove,
    pose: TerrainPose,
    pad: Vec<PadButton>,
    #[serde(default)]
    pressed: Vec<PadButton>,
    jump_pressed: JumpPress,
    after: ProbeCut,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BeforeMove {
    position: [Fixed; 2],
    speed_x: Option<Fixed>,
    speed_y: Option<Fixed>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainPose {
    body: Body,
    action: TerrainAction,
    facing: types::Facing,
    radius: VectorPoint<u16>,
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
    x: Fixed,
    y: Fixed,
    speed_x: Option<Fixed>,
    speed_y: Option<Fixed>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TerrainMove {
    before: BeforeMove,
    pose: TerrainPose,
    next_pose: TerrainPose,
    pad: Vec<PadButton>,
    jump_pressed: JumpPress,
    after: BeforeMove,
}

impl TerrainRoomRow {
    fn prepare(&self) -> Result<RoomCells, MissingShape> {
        let mut cells = empty(self.size);
        let shapes = SlopeShapes(
            self.terrain
                .iter()
                .map(|row| (row.key(), row.slope()))
                .collect(),
        );
        let slopes = PackedSlopes(
            self.cells
                .iter()
                .map(|row| PackedSlope {
                    at: row.at.pair(),
                    shape: row.shape,
                    flip: row.flip,
                    flag: RoomMarkFlag::Clear,
                })
                .collect(),
        );
        match shapes.place_packed(&mut cells, &slopes) {
            Ok(()) => Ok(cells),
            Err(SlopeRefusal::MissingShape(shape)) => Err(shape),
            Err(SlopeRefusal::Outside(at)) => panic!("terrain fixture outside room: {at:?}"),
        }
    }

    fn check(&self) -> Vec<String> {
        let room = self.prepare();
        match &self.outcome {
            TerrainExpectation::Loaded(checks) => self.check_loaded(room.unwrap(), checks),
            TerrainExpectation::Refused(load) => {
                assert_eq!(room.unwrap_err(), MissingShape(load.missing_shape));
                Vec::new()
            }
        }
    }

    fn check_loaded(&self, loaded: RoomCells, checks: &LoadedTerrainChecks) -> Vec<String> {
        let content = RoomContent::default();
        let geometry: Vec<String> = checks
            .geometry
            .iter()
            .filter_map(|check| check.difference(&loaded, &content))
            .collect();
        for probe in &checks.probe {
            probe.check(&loaded, &content);
        }
        [geometry, check_stages(self, checks, loaded, &content)].concat()
    }
}

impl GeometryCheck {
    fn difference(&self, loaded: &RoomCells, content: &RoomContent) -> Option<String> {
        differ(
            &format!("geometry {:?}", self.at),
            &live_block(loaded, content, self.at),
            &met(&self.meets),
        )
    }
}

fn check_stages(
    row: &TerrainRoomRow,
    checks: &LoadedTerrainChecks,
    room: RoomCells,
    content: &RoomContent,
) -> Vec<String> {
    let start = TerrainRun {
        content: content.clone(),
        room,
        checkpoint: None,
        out: Vec::new(),
    };
    checks
        .stage
        .iter()
        .fold(start, |run, stage| run.stage(stage, row, &checks.movement))
        .out
}

impl FreshTerrain {
    fn difference(
        &self,
        room: &RoomCells,
        content: &RoomContent,
        at: VectorPoint<u16>,
    ) -> Option<String> {
        differ(
            "fresh geometry",
            &live_block(room, content, at),
            &met(&self.meets),
        )
    }
}

struct TerrainRun {
    content: RoomContent,
    room: RoomCells,
    checkpoint: Option<String>,
    out: Vec<String>,
}

impl TerrainRun {
    fn stage(mut self, stage: &TerrainStage, row: &TerrainRoomRow, movement: &TerrainMove) -> Self {
        let at = stage.apply(&mut self.room);
        let mut room = match &stage.fresh {
            Some(_) => row.prepare().unwrap(),
            None => self.room,
        };
        let fresh = stage
            .fresh
            .as_ref()
            .and_then(|fresh| fresh.difference(&room, &self.content, at));
        if stage.restore.is_some() {
            restore(&mut room, self.checkpoint.as_deref().unwrap());
        }
        let live = differ(
            "live geometry",
            &live_block(&room, &self.content, at),
            &met(&stage.meets),
        );
        if stage.movement.is_some() {
            movement.check(&room, &self.content);
        }
        let checkpoint = match stage.save {
            Some(_) => Some(save(&room)),
            None => self.checkpoint,
        };
        Self {
            room,
            checkpoint,
            out: self.out.into_iter().chain(fresh).chain(live).collect(),
            ..self
        }
    }
}

impl TerrainStage {
    fn apply(&self, room: &mut RoomCells) -> VectorPoint<u16> {
        match &self.replace {
            Some(replacement) => replacement.apply(room),
            None => self.at.unwrap(),
        }
    }
}

fn terrain_mark(mark: &Mark) -> Option<SlopeMark> {
    match mark {
        &Mark::Slope(slope) => Some(slope),
        Mark::Number(_) | Mark::Door(_) | Mark::Reach(_) | Mark::Reacting(_) => None,
    }
}

fn surface(block: Block) -> Option<types::Slope> {
    match block {
        Block::Slope(surface) => Some(surface),
        Block::Air | Block::Solid | Block::Answered | Block::Stepped(_) | Block::StandsFor(_) => {
            None
        }
    }
}

fn stepped(block: Block) -> Option<[[types::Quarter; 2]; 2]> {
    match block {
        Block::Stepped(quarters) => Some(quarters),
        Block::Air | Block::Solid | Block::Answered | Block::Slope(_) | Block::StandsFor(_) => None,
    }
}

impl ReplaceTerrain {
    fn apply(&self, room: &mut RoomCells) -> VectorPoint<u16> {
        let [upper_left, upper_right, lower_left, lower_right] = self.stepped;
        let target = room.get(self.at.pair()).unwrap();
        let mark = terrain_mark(&target.mark).expect("expected terrain");
        let stepped = RoomCell {
            mark: Mark::Slope(SlopeMark {
                geometry: TerrainGeometry::Quarters([
                    [upper_left, upper_right],
                    [lower_left, lower_right],
                ]),
                ..mark
            }),
            ..target.clone()
        };
        let _ = room.replace(self.at.pair(), stepped);
        self.at
    }
}

impl ProbeRow {
    fn check(&self, room: &RoomCells, content: &RoomContent) {
        let surface = live_block(room, content, self.at)
            .ok()
            .and_then(surface)
            .expect("expected surface");
        assert_eq!(self.jump_pressed, JumpPress::Absent);
        assert_eq!(self.pose.body, Body::Upright);
        match &self.pose.action {
            TerrainAction::Turning => self.check_turning(&surface),
            other @ (TerrainAction::Spinning | TerrainAction::Falling | TerrainAction::Landing) => {
                assert_eq!(
                    other,
                    &TerrainAction::Spinning,
                    "unexpected probe pose {other:?}"
                );
                self.check_spinning(&surface);
            }
        }
    }

    fn check_turning(&self, surface: &types::Slope) {
        let [x, _] = self.before.position;
        assert_eq!(self.pose.turn, Some(Turn::Ground));
        assert_eq!(self.pose.facing, types::Facing::Right);
        assert_eq!(
            self.pad,
            [PadButton::Run, PadButton::Right, PadButton::AimDown]
        );
        assert_eq!(self.pressed, [PadButton::AimDown]);
        assert_eq!(surface.faces, types::SlopeFaces::Floor);
        let speed = self.after.speed_x.unwrap();
        let num::Wrapping(speed_units) = speed;
        let types::SlopeFactor(factor) = surface.factor;
        let scaled = num::Wrapping(speed_units.checked_mul(u32::from(factor)).unwrap() / 256);
        assert_eq!(x + scaled, self.after.x);
    }

    fn check_spinning(&self, surface: &types::Slope) {
        const CELL_PIXELS: u16 = 16;
        let [x, y] = self.before.position;
        assert_eq!(self.pose.facing, types::Facing::Left);
        assert_eq!(self.pad, [PadButton::Left, PadButton::Jump]);
        assert_eq!(self.pressed, []);
        assert_eq!(surface.faces, types::SlopeFaces::Ceiling);
        let moved = x + self.before.speed_x.unwrap();
        assert_eq!(moved, self.after.x);
        let num::Wrapping(moved_pixel) = moved.pixel();
        let column = usize::from(moved_pixel % CELL_PIXELS);
        let num::Wrapping(depth) = surface
            .depth
            .get(column)
            .copied()
            .expect("a column of the surface");
        let num::Wrapping(top_pixel) = y.pixel() - num::Wrapping(self.pose.radius.y);
        let top = top_pixel % CELL_PIXELS;
        let ceiling = CELL_PIXELS.saturating_sub(depth);
        let correction = ceiling.saturating_sub(top);
        assert_eq!(y + types::px(num::Wrapping(correction)), self.after.y);
        assert_eq!(self.before.speed_y.unwrap(), ZERO);
        assert!(
            Some(self.after.speed_y.unwrap())
                .filter(types::Parts::is_negative)
                .eq(&None),
            "the speed after the block is not negative"
        );
    }
}

impl TerrainMove {
    fn check(&self, room: &RoomCells, content: &RoomContent) {
        assert_eq!(self.pose.action, TerrainAction::Falling);
        assert_eq!(self.next_pose.action, TerrainAction::Landing);
        assert_eq!(self.next_pose.landed_from, Some(LandedFrom::Jump));
        assert_eq!(self.pad, []);
        assert_eq!(self.jump_pressed, JumpPress::Absent);
        let [x, y] = self.before.position;
        let speed = self.before.speed_y.unwrap();
        let foot = y + speed + types::px(core::num::Wrapping(self.pose.radius.y));
        let first = GridCell::holding(Pair {
            x: x.pixel(),
            y: foot.pixel(),
        });
        let terrain = world(room, content)
            .inside_sample(first)
            .map(|met| met.block);
        let quarters = terrain
            .ok()
            .and_then(stepped)
            .expect("expected stepped terrain");
        let num::Wrapping(x_pixel) = x.pixel();
        let num::Wrapping(foot_pixel) = foot.pixel();
        let column = usize::from(x_pixel % 16 / 8);
        let row = usize::from(foot_pixel % 16 / 8);
        assert_eq!(
            quarters
                .get(row)
                .and_then(|quarter_row| quarter_row.get(column)),
            Some(&types::Quarter::Solid)
        );
        let surface = foot_pixel & !7;
        let landing = fixed(
            num::Wrapping(surface) - num::Wrapping(self.pose.radius.y),
            u16::MAX,
        );
        assert_eq!([x, landing], self.after.position);
        assert_eq!(self.after.speed_y.unwrap(), ZERO);
        assert_eq!(self.after.speed_x.unwrap(), ZERO);
    }
}

fn door_case(contacts: &str) -> Result<DoorsRow, toml::de::Error> {
    toml::from_str(&format!(
        r#"
id = "door"
source = "constructed"
entries = ["DoorCells"]
size = [1, 1]
version = "Open"
placements = [{{ key = 0, version = "Open", footprint = [[0, 0]], exit = 1 }}]
arrivals = []
approaches = [{{ name = "Approach", position = [9, 8], body = "SpringBall", action = "Rolling", radius = [5, 7] }}]
move = {{ speed_x = 0x00020000, facing = "Right", pad = ["right"], jump_pressed = "Absent" }}
contacts = {contacts}

[[stage]]
transition = [{{ approach = "Approach", reached = [], passage = "NoPassage" }}]
"#
    ))
}

#[test]
fn door_contacts_require_one_check_with_a_cell_and_block() {
    for contacts in ["[]", "[{ at = [0, 0] }]", r#"[{ block = "Air" }]"#] {
        assert_ne!(door_case(contacts).err(), None, "{contacts}");
    }
}

#[test]
fn door_contacts_compare_against_the_authored_block() {
    let correct = door_case(r#"[{ at = [0, 0], block = "Air", exit = 1 }]"#).unwrap();
    let room = correct.prepare();
    let content = correct.content();
    let live = world(&room, &content);
    assert_eq!(
        correct.contacts(&live, &correct.contacts),
        Vec::<String>::new()
    );

    let wrong = door_case(r#"[{ at = [0, 0], block = "Solid", exit = 1 }]"#).unwrap();
    let differences = wrong.contacts(&live, &wrong.contacts);
    assert_eq!(differences.len(), 1);
    assert_eq!(
        differences
            .first()
            .and_then(|difference| difference.split_once(':'))
            .map(|(head, _)| head),
        Some("  collision (0, 0)")
    );
}

fn terrain_case(outcome: &str) -> Result<TerrainRoomRow, toml::de::Error> {
    toml::from_str(&format!(
        r#"
id = "terrain"
source = "constructed"
entries = ["SlopeCells"]
size = [1, 1]
version = "Open"
terrain = []
cells = [{{ at = [0, 0], shape = 33, flip = "None" }}]
{outcome}
"#
    ))
}

#[test]
fn terrain_requires_a_load_refusal_or_the_loaded_checks() {
    for outcome in [
        "",
        "outcome = {}",
        "outcome = { missing_shape = 33, geometry = [] }",
    ] {
        assert_ne!(terrain_case(outcome).err(), None, "{outcome}");
    }
    let refused = terrain_case("outcome = { missing_shape = 33 }").unwrap();
    assert_eq!(refused.check(), Vec::<String>::new());
}

#[test]
#[should_panic(expected = "MissingShape(ShapeNumber(34))")]
fn terrain_compares_against_the_authored_missing_shape() {
    let _ = terrain_case("outcome = { missing_shape = 34 }")
        .unwrap()
        .check();
}

fn approach_step(met: Block, cells: Vec<Cell>) -> ControlFlow<Vec<Cell>, Vec<Cell>> {
    match met {
        Block::Air => ControlFlow::Continue(cells),
        other @ (Block::Solid
        | Block::Answered
        | Block::Slope(_)
        | Block::Stepped(_)
        | Block::StandsFor(_)) => {
            assert_eq!(other, Block::Solid, "door approach met {other:?}");
            ControlFlow::Break(cells)
        }
    }
}
