use core::num::Wrapping;
use data::level::{
    BlockKind, Slope as LevelSlope,
    slope::{Shape as LevelShape, Slopes, Square, Surface},
};
use game::production::{played::passage, room_loading::LoadFault, world::MovementWorld};
use player::movement::{Choices, Phase, Samus};
use player::pose::{Action, Body, LandedFrom, Pose, Turn};
use serde::Deserialize;
use types::{
    Block, Facing, Fixed, GridCell, Pair, Position, Radius, Side, Slope, SlopeFaces, SlopeFactor,
    Span, World, ZERO,
};

use tilemap::{SlopeShape, SlopeShapes};
use types::room_cell::{RoomMarkFlag, ShapeNumber};

use super::movement::{Pad, PoseChange, advance, fixed_value};

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(from = "bool")]
enum LoadExpectation {
    #[default]
    Admitted,
    Refused,
}

impl From<bool> for LoadExpectation {
    fn from(refused: bool) -> Self {
        if refused {
            Self::Refused
        } else {
            Self::Admitted
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct Terrain {
    size: [u16; 2],
    version: String,
    #[serde(rename = "terrain")]
    shapes: Vec<Shape>,
    cells: Vec<Placement>,
    #[serde(default)]
    asks: Vec<[u16; 2]>,
    #[serde(default)]
    geometry: Vec<Geometry>,
    #[serde(default)]
    probe: Vec<Movement>,
    movement: Option<Movement>,
    #[serde(default)]
    stage: Vec<Stage>,
    #[serde(default)]
    refused: LoadExpectation,
}

#[derive(Deserialize)]
struct Shape {
    key: u16,
    #[serde(flatten)]
    form: ShapeForm,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ShapeForm {
    Surface { depths: [u8; 16], factor: u16 },
    Square { square: [bool; 4] },
}

#[derive(Deserialize)]
struct Placement {
    at: [u16; 2],
    shape: u16,
    flip: Orientation,
}

#[derive(Clone, Copy, Deserialize)]
enum Orientation {
    #[serde(rename = "")]
    Plain,
    #[serde(rename = "x")]
    Across,
    #[serde(rename = "y")]
    Down,
    #[serde(rename = "xy")]
    Both,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Geometry {
    Floor { floor: [u16; 16], factor: u16 },
    Ceiling { ceiling: [u16; 16], factor: u16 },
    Stepped { stepped: [bool; 4] },
}

impl Geometry {
    fn block(&self) -> Block {
        match self {
            Self::Floor { floor, factor } => slope(SlopeFaces::Floor, *floor, *factor),
            Self::Ceiling { ceiling, factor } => slope(SlopeFaces::Ceiling, *ceiling, *factor),
            Self::Stepped {
                stepped: [a, b, c, d],
            } => Block::Stepped([[*a, *b], [*c, *d]]),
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
#[serde(from = "bool")]
enum MovementCheck {
    Compare,
    Skip,
}

impl From<bool> for MovementCheck {
    fn from(compared: bool) -> Self {
        if compared { Self::Compare } else { Self::Skip }
    }
}

#[derive(Deserialize)]
struct Stage {
    #[serde(flatten)]
    action: StageAction,
    meets: Geometry,
    movement: MovementCheck,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StageAction {
    Replace {
        replace: Replacement,
        save: SaveCheck,
    },
    Restore(RestoreStage),
}

#[derive(Deserialize)]
struct Replacement {
    at: [u16; 2],
    stepped: [bool; 4],
}

#[derive(Deserialize)]
struct Fresh {
    meets: Geometry,
}

#[derive(Deserialize)]
struct Movement {
    at: Option<[u16; 2]>,
    before: Before,
    pose: SizedPose,
    next_pose: Option<SizedPose>,
    #[serde(flatten)]
    pad: Pad,
    after: After,
}

#[derive(Deserialize)]
struct Before {
    position: [String; 2],
    speed_x: Option<String>,
    speed_y: Option<String>,
}

#[derive(Deserialize)]
struct After {
    position: Option<[String; 2]>,
    x: Option<String>,
    y: Option<String>,
    speed_x: Option<String>,
    speed_y: Option<String>,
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

fn position([x, y]: &[String; 2]) -> Position {
    Position {
        x: fixed_value(x),
        y: fixed_value(y),
    }
}

fn speed_y(encoded: Option<&str>) -> Fixed {
    let Some(encoded) = encoded else {
        return ZERO;
    };
    fixed_value(encoded)
}

fn movement(frame: &Movement, world: &MovementWorld) -> Samus {
    let mut samus = Samus::appears(position(&frame.before.position), frame.pose.facing).samus;
    samus.pose = frame.pose.pose(samus.pose);
    samus.choices = Choices::starting_in(samus.pose);
    if let Some(speed) = &frame.before.speed_x {
        samus.run.speed = fixed_value(speed.trim_start_matches('-'));
        samus.run.way = if speed.starts_with('-') {
            Side::Left
        } else {
            Side::Right
        };
    }
    samus.vertical.speed = speed_y(frame.before.speed_y.as_deref());
    if matches!(samus.pose.action, Action::Falling | Action::Spinning) {
        samus.vertical.phase = Phase::Falling;
    }
    let next = frame
        .next_pose
        .as_ref()
        .map(|pose| (pose.pose(samus.pose), pose.radius()));
    let (samus, _) = advance(
        samus,
        PoseChange {
            radius: frame.pose.radius(),
            next,
        },
        &frame.pad,
        world,
    );
    if let Some((pose, _)) = next {
        assert_eq!(samus.pose, pose);
    }
    assert_movement(&samus, &frame.after);
    samus
}

fn assert_movement(samus: &Samus, after: &After) {
    if let Some(expected) = &after.position {
        assert_eq!(samus.position, position(expected));
    }
    if let Some(expected) = &after.x {
        assert_eq!(samus.position.x, fixed_value(expected));
    }
    if let Some(expected) = &after.y {
        assert_eq!(samus.position.y, fixed_value(expected));
    }
    if let Some(expected) = &after.speed_x {
        let speed = match samus.run.way {
            Side::Left => ZERO - samus.run.speed,
            Side::Right => samus.run.speed,
        };
        assert_eq!(speed, fixed_value(expected));
    }
    if let Some(expected) = &after.speed_y {
        assert_eq!(samus.vertical.speed, fixed_value(expected));
    }
}

fn block_at(world: &MovementWorld, [x, y]: [u16; 2]) -> Block {
    world.room().span(Span::one(GridCell::new(x, y).unwrap()))().unwrap()
}

fn load(
    case: &Terrain,
    assets: &data::assets::Content,
) -> Result<passage::Room, game::production::played::Fault> {
    let [width, height] = case.size;
    let mut rooms = assets.rooms.clone();
    let mut room = super::authored_room(&rooms, width, height);
    assert_eq!(case.version, "HallOpen");
    let blank = LevelShape::Square(Square::default());
    let slots = case
        .shapes
        .iter()
        .map(|shape| shape.key)
        .max()
        .map(usize::from)
        .unwrap()
        .checked_add(1)
        .unwrap();
    let mut shapes = Vec::from_iter(std::iter::repeat_n(blank, slots));
    for shape in &case.shapes {
        shapes[usize::from(shape.key)] = match shape.form {
            ShapeForm::Surface { depths, factor } => LevelShape::Surface(Surface {
                tops: depths,
                factor,
            }),
            ShapeForm::Square { square } => LevelShape::Square(Square { solid: square }),
        };
    }

    let stride = usize::from(room.size.blocks_across());
    let mut place = |[x, y]: [u16; 2], shape, flip| {
        let index = usize::from(y)
            .checked_mul(stride)
            .and_then(|row| row.checked_add(usize::from(x)))
            .unwrap();
        room.default.level[index].kind = BlockKind::Slope(LevelSlope {
            shape,
            bit5: types::room_cell::RoomMarkFlag::Clear,
            x_flip: matches!(flip, Orientation::Across | Orientation::Both).into(),
            y_flip: matches!(flip, Orientation::Down | Orientation::Both).into(),
        });
    };
    for placement in &case.cells {
        place(placement.at, placement.shape, placement.flip);
    }
    rooms.slopes = Slopes::from_shapes(shapes);
    super::install(&mut rooms, room, Vec::new(), Vec::new());
    super::load(&rooms, &assets.looks.door_program)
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
            &tilemap::PackedSlopes(vec![tilemap::PackedSlope {
                at: types::Cell { x, y },
                shape: key,
                flip: types::Flip::None,
                flag: RoomMarkFlag::Clear,
            }]),
        )
        .unwrap();
    MovementWorld::new(cells, world.content().clone(), world.enemies().to_vec()).unwrap()
}

pub(crate) fn run(case: &Terrain) {
    let assets = super::assets();
    let loaded = load(case, &assets);
    if matches!(case.refused, LoadExpectation::Refused) {
        assert!(matches!(
            loaded,
            Err(game::production::played::Fault::Load(LoadFault::Content(
                game::content::loader::ContentFault::Slope
            )))
        ));
        return;
    }

    let room = loaded.unwrap();
    assert_eq!(case.asks.len(), case.geometry.len());
    for (&at, geometry) in case.asks.iter().zip(&case.geometry) {
        assert_eq!(
            block_at(&super::geometry(&room), at),
            geometry.block(),
            "{at:?}"
        );
    }
    for probe in &case.probe {
        assert!(matches!(
            block_at(&super::geometry(&room), probe.at.unwrap()),
            Block::Slope(_)
        ));
        movement(probe, &super::geometry(&room));
    }

    let mut replay = TerrainReplay {
        room,
        checkpoint: None,
        live_cut: None,
    };
    for stage in &case.stage {
        let rule = TerrainRule {
            movement: stage.movement,
            meets: &stage.meets,
            frame: case.movement.as_ref(),
        };
        match &stage.action {
            StageAction::Replace { replace, save } => replay.replace(replace, *save, rule),
            StageAction::Restore(stage) => {
                replay.restore(load(case, &assets).unwrap(), stage, rule);
            }
        }
    }
}

struct TerrainReplay {
    room: passage::Room,
    checkpoint: Option<passage::RoomCheckpoint>,
    live_cut: Option<Samus>,
}

#[derive(Clone, Copy)]
struct TerrainRule<'a> {
    movement: MovementCheck,
    meets: &'a Geometry,
    frame: Option<&'a Movement>,
}

#[derive(Deserialize)]
struct RestoreStage {
    fresh: Fresh,
    restore: RestoreCheck,
    at: [u16; 2],
}

#[derive(Clone, Copy, Deserialize)]
#[serde(from = "bool")]
enum SaveCheck {
    Saved,
    Omitted,
}

impl From<bool> for SaveCheck {
    fn from(saved: bool) -> Self {
        if saved { Self::Saved } else { Self::Omitted }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(from = "bool")]
enum RestoreCheck {
    Requested,
    Omitted,
}

impl From<bool> for RestoreCheck {
    fn from(restore: bool) -> Self {
        if restore {
            Self::Requested
        } else {
            Self::Omitted
        }
    }
}

impl TerrainReplay {
    fn replace(&mut self, replacement: &Replacement, save: SaveCheck, rule: TerrainRule<'_>) {
        self.room.blocks.cells = replace_terrain(&super::geometry(&self.room), replacement)
            .cells()
            .clone();
        assert_eq!(
            block_at(&super::geometry(&self.room), replacement.at),
            rule.meets.block()
        );
        if matches!(rule.movement, MovementCheck::Compare) {
            self.live_cut = Some(movement(rule.frame.unwrap(), &super::geometry(&self.room)));
        }
        if matches!(save, SaveCheck::Saved) {
            self.checkpoint = Some(self.room.checkpoint().unwrap());
        }
    }

    fn restore(&self, mut target: passage::Room, stage: &RestoreStage, rule: TerrainRule<'_>) {
        assert_eq!(
            block_at(&super::geometry(&target), stage.at),
            stage.fresh.meets.block()
        );
        assert!(matches!(stage.restore, RestoreCheck::Requested));
        target.restore(self.checkpoint.as_ref().unwrap()).unwrap();
        assert_eq!(
            block_at(&super::geometry(&target), stage.at),
            rule.meets.block()
        );
        assert_eq!(target, self.room);
        if matches!(rule.movement, MovementCheck::Compare) {
            let restored = movement(rule.frame.unwrap(), &super::geometry(&target));
            assert_eq!(Some(restored), self.live_cut);
        }
    }
}
