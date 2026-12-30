#![cfg(test)]

use core::num::Wrapping;
use data::level::{
    self, BlockKind,
    slope::{Slopes, Square, Surface},
};
use game::production::{
    played::{self, passage},
    room_loading::LoadFault,
    world::MovementWorld,
};
use player::movement::{Choices, Phase, Samus};
use player::pose::{Action, Body, LandedFrom, Pose, Turn};
use serde::Deserialize;
use types::{
    Block, Facing, Fixed, Flip, GridCell, Pair, Parts, Position, Quarter, Radius, Side, Slope,
    SlopeFaces, SlopeFactor, Span, World, ZERO,
};

use tilemap::{SlopeShape, SlopeShapes};
use types::room_cell::{RoomMarkFlag, ShapeNumber};
use vector_file::NonEmpty;

use super::movement::{Button, JumpPress, MovementTurn, NextPose, Pad, PoseChange, advance};

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum LoadExpectation {
    Admitted(Box<LoadedChecks>),
    Refused {
        #[serde(rename = "missing_shape")]
        _missing_shape: ShapeNumber,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadedChecks {
    geometry: NonEmpty<GeometryCheck>,
    probe: NonEmpty<Movement>,
    movement: Movement,
    stage: NonEmpty<Stage>,
}

#[derive(Deserialize)]
pub(crate) struct Terrain {
    id: String,
    size: [u16; 2],
    #[serde(rename = "version")]
    _version: TerrainVersion,
    #[serde(rename = "terrain")]
    shapes: Vec<Shape>,
    cells: Vec<Placement>,
    outcome: LoadExpectation,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GeometryCheck {
    at: [u16; 2],
    meets: Geometry,
}

#[derive(Deserialize)]
enum TerrainVersion {
    HallOpen,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Shape {
    Surface {
        key: u16,
        depths: [u8; 16],
        factor: u16,
    },
    Square {
        key: u16,
        square: [Quarter; 4],
    },
}

impl Shape {
    const fn key(self) -> u16 {
        match self {
            Self::Surface { key, .. } | Self::Square { key, .. } => key,
        }
    }
}

#[derive(Deserialize)]
struct Placement {
    at: [u16; 2],
    shape: u16,
    flip: Flip,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Geometry {
    Floor { floor: [u16; 16], factor: u16 },
    Ceiling { ceiling: [u16; 16], factor: u16 },
    Stepped { stepped: [Quarter; 4] },
}

impl Geometry {
    fn block(self) -> Block {
        match self {
            Self::Floor { floor, factor } => slope(SlopeFaces::Floor, floor, factor),
            Self::Ceiling { ceiling, factor } => slope(SlopeFaces::Ceiling, ceiling, factor),
            Self::Stepped {
                stepped: [a, b, c, d],
            } => Block::Stepped([[a, b], [c, d]]),
        }
    }
}

fn slope(faces: SlopeFaces, depth: [u16; 16], factor: u16) -> Block {
    Block::Slope(Slope {
        faces,
        depth: depth.map(Wrapping),
        factor: SlopeFactor(factor),
    })
}

#[derive(Clone, Copy, Deserialize)]
enum MovementCheck {
    Compare,
    Skip,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Stage {
    Replace(ReplaceStage),
    Restore(RestoreStage),
}

impl Stage {
    fn rule(&self) -> TerrainRule {
        match self {
            Self::Replace(replaced) => TerrainRule {
                movement: replaced.movement,
                meets: replaced.meets.block(),
            },
            Self::Restore(restored) => TerrainRule {
                movement: restored.movement,
                meets: restored.meets.block(),
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplaceStage {
    replace: Replacement,
    save: SaveCheck,
    meets: Geometry,
    movement: MovementCheck,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replacement {
    at: [u16; 2],
    stepped: [Quarter; 4],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fresh {
    meets: Geometry,
}

#[derive(Deserialize)]
struct Movement {
    at: Option<[u16; 2]>,
    before: Before,
    pose: SizedPose,
    next_pose: Option<SizedPose>,
    #[serde(rename = "pad")]
    held: Vec<Button>,
    #[serde(default)]
    pressed: Vec<Button>,
    jump_pressed: JumpPress,
    after: After,
}

#[derive(Deserialize)]
struct Before {
    position: [Fixed; 2],
    speed_x: Option<Fixed>,
    speed_y: Option<Fixed>,
}

#[derive(Deserialize)]
struct After {
    position: Option<[Fixed; 2]>,
    x: Option<Fixed>,
    y: Option<Fixed>,
    speed_x: Option<Fixed>,
    speed_y: Option<Fixed>,
}

#[derive(Deserialize)]
struct SizedPose {
    body: Body,
    action: MovingAction,
    facing: Facing,
    radius: [u16; 2],
    turn: Option<Turn>,
    landed_from: Option<LandedFrom>,
}

#[derive(Deserialize)]
enum MovingAction {
    Falling,
    Landing,
    Spinning,
    Turning,
}

impl SizedPose {
    fn pose(&self, template: Pose) -> Pose {
        Pose {
            body: self.body,
            action: match self.action {
                MovingAction::Falling => Action::Falling,
                MovingAction::Landing => Action::Landing(self.landed_from.unwrap()),
                MovingAction::Spinning => Action::Spinning,
                MovingAction::Turning => Action::Turning(self.turn.unwrap()),
            },
            facing: self.facing,
            ..template
        }
    }

    fn radius(&self) -> Radius {
        let [x, y] = self.radius.map(Wrapping);
        Pair { x, y }
    }
}

fn position([x, y]: [Fixed; 2]) -> Position {
    Position { x, y }
}

fn authored_samus(frame: &Movement) -> Samus {
    let start = Samus::appears(position(frame.before.position), frame.pose.facing).samus;
    let Samus {
        run: starting_run,
        vertical: starting_vertical,
        ..
    } = start;
    let pose = frame.pose.pose(start.pose);
    let choices = Choices::starting_in(pose);
    let run = match frame.before.speed_x {
        Some(speed) => player::movement::Run {
            speed: speed.size(),
            way: if speed.is_negative() {
                Side::Left
            } else {
                Side::Right
            },
            ..starting_run
        },
        None => starting_run,
    };
    let vertical = player::movement::Vertical {
        speed: frame.before.speed_y.unwrap_or(ZERO),
        phase: if matches!(pose.action, Action::Falling | Action::Spinning) {
            Phase::Falling
        } else {
            starting_vertical.phase
        },
        ..starting_vertical
    };
    Samus {
        pose,
        choices,
        run,
        vertical,
        ..start
    }
}

fn movement(frame: &Movement, world: &MovementWorld) -> Samus {
    let samus = authored_samus(frame);
    let next = frame.next_pose.as_ref().map(|pose| NextPose {
        pose: pose.pose(samus.pose),
        radius: pose.radius(),
    });
    let MovementTurn {
        samus: advanced, ..
    } = advance(
        samus,
        PoseChange {
            radius: frame.pose.radius(),
            next,
        },
        frame.pad(),
        world,
    );
    if let Some(NextPose { pose, .. }) = next {
        assert_eq!(advanced.pose, pose);
    }
    assert_movement(&advanced, &frame.after);
    advanced
}

fn assert_movement(samus: &Samus, after: &After) {
    if let Some(expected) = after.position {
        assert_eq!(samus.position, position(expected));
    }
    if let Some(expected) = after.x {
        assert_eq!(samus.position.x, expected);
    }
    if let Some(expected) = after.y {
        assert_eq!(samus.position.y, expected);
    }
    if let Some(expected) = after.speed_x {
        let speed = match samus.run.way {
            Side::Left => ZERO - samus.run.speed,
            Side::Right => samus.run.speed,
        };
        assert_eq!(speed, expected);
    }
    if let Some(expected) = after.speed_y {
        assert_eq!(samus.vertical.speed, expected);
    }
}

fn block_at(world: &MovementWorld, [x, y]: [u16; 2]) -> Block {
    world
        .room()
        .span_cell(Span::one(GridCell::new(x, y).unwrap()), 0)
        .unwrap()
        .block
}

fn slope_at(world: &MovementWorld, at: [u16; 2]) -> Option<Slope> {
    match block_at(world, at) {
        Block::Slope(slope) => Some(slope),
        Block::Air | Block::Solid | Block::Answered | Block::Stepped(_) | Block::StandsFor(_) => {
            None
        }
    }
}

fn place(
    level: &mut [data::level::Block],
    stride: usize,
    placement: &Placement,
) -> Result<(), LoadFault> {
    let [x, y] = placement.at.map(usize::from);
    if x >= stride {
        Err(LoadFault::Geometry)
    } else {
        let block = y
            .checked_mul(stride)
            .and_then(|row| row.checked_add(x))
            .and_then(|index| level.get_mut(index))
            .ok_or(LoadFault::Geometry)?;
        *block = data::level::Block {
            kind: BlockKind::Slope(level::Slope::packed(
                placement.shape,
                placement.flip,
                RoomMarkFlag::Clear,
            )),
            ..*block
        };
        Ok(())
    }
}

impl Terrain {
    fn shape_at(&self, slot: usize) -> Option<level::slope::Shape> {
        self.shapes
            .iter()
            .rev()
            .find(|shape| usize::from(shape.key()) == slot)
            .map(|&shape| slope_shape(shape))
    }
}

fn slope_shape(shape: Shape) -> level::slope::Shape {
    match shape {
        Shape::Surface { depths, factor, .. } => level::slope::Shape::Surface(Surface {
            tops: depths,
            factor,
        }),
        Shape::Square { square, .. } => level::slope::Shape::Square(Square { quarters: square }),
    }
}

fn load(case: &Terrain, assets: &data::assets::Content) -> Result<passage::Room, played::Fault> {
    let [width, height] = case.size;
    let rooms = assets.rooms.clone();
    let mut room = super::authored_room(&rooms, width, height);
    let blank = level::slope::Shape::Square(Square {
        quarters: [Quarter::Open; 4],
    });
    let slots = case
        .shapes
        .iter()
        .map(|shape| shape.key())
        .max()
        .map(usize::from)
        .unwrap()
        .checked_add(1)
        .unwrap();
    let shapes: Vec<level::slope::Shape> = (0..slots)
        .map(|slot| case.shape_at(slot).unwrap_or(blank))
        .collect();

    let stride = usize::from(room.size.blocks_across());
    for placement in &case.cells {
        place(&mut room.default.level, stride, placement).map_err(played::Fault::Load)?;
    }
    let installed = super::install(
        data::assets::Rooms {
            slopes: Slopes::from_shapes(shapes),
            ..rooms
        },
        room,
        Vec::new(),
        Vec::new(),
    );
    super::load(&installed, &assets.looks.door_program)
}

fn replace_terrain(world: &MovementWorld, replace: &Replacement) -> MovementWorld {
    let [x, y] = replace.at;
    let [top_left, top_right, bottom_left, bottom_right] = replace.stepped;
    let key = ShapeNumber(0);
    let shape = SlopeShape::Square([[top_left, top_right], [bottom_left, bottom_right]]);
    let shapes = SlopeShapes([(key, shape)].into());
    let mut cells = world.cells().clone();
    shapes
        .place_packed(
            &mut cells,
            &tilemap::PackedSlopes(Vec::from([tilemap::PackedSlope {
                at: types::Cell { x, y },
                shape: key,
                flip: types::Flip::None,
                flag: RoomMarkFlag::Clear,
            }])),
        )
        .unwrap();
    MovementWorld::new(cells, world.content().clone(), world.enemies().to_vec()).unwrap()
}

pub(crate) fn run(case: &Terrain) {
    let assets = super::assets();
    let loaded = load(case, &assets);
    match &case.outcome {
        LoadExpectation::Admitted(checks) => run_admitted(case, &assets, loaded.unwrap(), checks),
        LoadExpectation::Refused { .. } => assert_eq!(
            loaded.err(),
            Some(played::Fault::Load(LoadFault::Content(
                game::content::loader::ContentFault::Slope
            )))
        ),
    }
}

fn run_admitted(
    case: &Terrain,
    assets: &data::assets::Content,
    room: passage::Room,
    checks: &LoadedChecks,
) {
    for GeometryCheck { at, meets } in &checks.geometry {
        assert_eq!(
            block_at(&super::geometry(&room), *at),
            meets.block(),
            "{at:?}"
        );
    }
    for probe in &checks.probe {
        assert_ne!(slope_at(&super::geometry(&room), probe.at.unwrap()), None);
        let _ = movement(probe, &super::geometry(&room));
    }

    let mut replay = TerrainReplay {
        room,
        checkpoint: None,
        live_cut: None,
    };
    for stage in &checks.stage {
        let rule = stage.rule();
        match stage {
            Stage::Replace(replaced) => replay.replace(&replaced.replace, replaced.save, rule),
            Stage::Restore(restored) => {
                replay.restore(load(case, assets).unwrap(), restored, rule);
            }
        }
        replay.check_movement(stage, rule.movement, &checks.movement);
    }
}

struct TerrainReplay {
    room: passage::Room,
    checkpoint: Option<passage::RoomCheckpoint>,
    live_cut: Option<Samus>,
}

#[derive(Clone, Copy)]
struct TerrainRule {
    movement: MovementCheck,
    meets: Block,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestoreStage {
    fresh: Fresh,
    restore: RestoreCheck,
    at: [u16; 2],
    meets: Geometry,
    movement: MovementCheck,
}

#[derive(Clone, Copy, Deserialize)]
enum SaveCheck {
    Saved,
    Omitted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum RestoreCheck {
    Requested,
    Omitted,
}

impl TerrainReplay {
    fn replace(&mut self, replacement: &Replacement, save: SaveCheck, rule: TerrainRule) {
        self.room.blocks.hold_cells(
            replace_terrain(&super::geometry(&self.room), replacement)
                .cells()
                .clone(),
        );
        assert_eq!(
            block_at(&super::geometry(&self.room), replacement.at),
            rule.meets
        );
        if matches!(save, SaveCheck::Saved) {
            self.checkpoint = Some(self.room.checkpoint().unwrap());
        }
    }

    fn check_movement(&mut self, stage: &Stage, check: MovementCheck, frame: &Movement) {
        if matches!(check, MovementCheck::Compare) {
            let moved = movement(frame, &super::geometry(&self.room));
            match stage {
                Stage::Replace(_) => self.live_cut = Some(moved),
                Stage::Restore(_) => assert_eq!(Some(moved), self.live_cut),
            }
        }
    }

    fn restore(&self, mut target: passage::Room, stage: &RestoreStage, rule: TerrainRule) {
        assert_eq!(
            block_at(&super::geometry(&target), stage.at),
            stage.fresh.meets.block()
        );
        assert_eq!(stage.restore, RestoreCheck::Requested);
        target.restore(self.checkpoint.as_ref().unwrap()).unwrap();
        assert_eq!(block_at(&super::geometry(&target), stage.at), rule.meets);
        assert_eq!(target, self.room);
    }
}

#[cfg(test)]
mod tests;

impl Movement {
    fn pad(&self) -> Pad<'_> {
        Pad {
            held: &self.held,
            pressed: &self.pressed,
            jump_pressed: self.jump_pressed,
        }
    }
}

impl Terrain {
    pub(crate) fn id(&self) -> &str {
        &self.id
    }
}
