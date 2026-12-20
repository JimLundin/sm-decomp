use super::{compare::Observation, data_failure, result::Outcome};
use crate::source::{self, WramWord};
use core::num::Wrapping;
use data::assets::samus::map;

use data::pose::PoseId;
use game::production::world::MovementWorld;
use game::production::{MovementContent, PoseContent};
use import::rom::Rom;
use import::samus::rom_tables::records::Shot;
use import::samus::rom_tables::records::animation::AnimationFrame;
use player::movement::{
    Bounces, Carry, Choices, Dashing, FrameBefore, JumpHeld, Knockback, Phase, Push, PushFrames,
    Run, Samus, Seat, Vertical,
};
use player::pose::{Action, Pose, Turn};
use types::{Buttons, Fixed, Item, Parity, Position, Radius, Set, Side, ZERO};

fn word(wram: &[u8], source: WramWord) -> Result<u16, Outcome> {
    source
        .read(wram)
        .map_err(|_| data_failure(None, source.name))
}
pub(super) fn fixed(wram: &[u8], pixel: WramWord, sub: WramWord) -> Result<Fixed, Outcome> {
    Ok(types::fixed(Wrapping(word(wram, pixel)?), word(wram, sub)?))
}
fn unsupported(dependency: &str) -> Outcome {
    Outcome::Unsupported {
        cut: None,
        dependency: dependency.to_owned(),
    }
}

pub struct Content {
    pub movement: MovementContent,
    pub clips: import::samus::clips::Clips,
    appearance: game::production::AppearanceContent,
    pub(crate) samus_sources: std::sync::Arc<[data::dma::GraphicsRef]>,
    pub(crate) standing_sources: import::samus::StandingStripSources,
    pub(crate) assets: data::assets::Content,
    pub(crate) rom: Rom,
}

impl Content {
    pub fn load(path: &std::path::Path) -> Result<Self, Outcome> {
        let rom = super::cartridge::open(path)?;
        let (assets, places) = super::cartridge::with_places(&rom)?;
        let poses = &places.samus_poses;
        let clips = places.samus_clips;
        let entries = map::MAP
            .iter()
            .map(|entry| {
                let definition = poses
                    .get(entry.id)
                    .ok_or_else(|| data_failure(None, "selectable pose content"))?;
                Ok(PoseContent {
                    pose: entry.key,
                    radius: Radius {
                        x: Wrapping(5),
                        y: Wrapping(u16::from(definition.y_radius)),
                    },
                    cannon_heading: match definition.shot {
                        Shot::Fires(direction) => Some(direction),
                        Shot::Withheld(_) => None,
                    },
                })
            })
            .collect::<Result<Vec<_>, Outcome>>()?;
        let movement = MovementContent::new(entries)
            .map_err(|_| data_failure(None, "movement content relation"))?;
        let appearance = game::production::AppearanceContent::from_cartridge(&assets);
        Ok(Self {
            movement,
            clips,
            appearance,
            samus_sources: places.samus_sources,
            standing_sources: places.samus_standing_sources,
            assets,
            rom,
        })
    }
}

pub fn seed(wram: &[u8]) -> Result<Samus, Outcome> {
    if getaway(wram)? != player::movement::Getaway::Idle {
        return Err(unsupported("movement seed inside a getaway shove"));
    }
    observed_state(wram)
}

pub(crate) fn observed_state(wram: &[u8]) -> Result<Samus, Outcome> {
    let pose = map::key_of(PoseId(word(wram, source::SAMUS_POSE)?))
        .ok_or_else(|| unsupported("movement seed pose"))?;
    let (carry, way) = match word(wram, source::SAMUS_X_ACCEL_MODE)? {
        0 => (Carry::FollowsPad, Side::of(pose.facing)),
        1 => (Carry::CarriesOn, Side::of(pose.facing.back())),
        2 => (Carry::CarriesOn, Side::of(pose.facing)),
        _ => return Err(data_failure(None, "movement speed mode")),
    };
    let magnitude = fixed(wram, source::SAMUS_Y_SPEED, source::SAMUS_Y_SUBSPEED)?;
    let airborne = matches!(
        pose.action,
        Action::Jumping
            | Action::Spinning
            | Action::Falling
            | Action::WallJumping
            | Action::Leaping
    );
    let turning = matches!(pose.action, Action::Turning(Turn::Jump | Turn::Fall));
    let (phase, speed) = match word(wram, source::SAMUS_Y_DIR)? {
        0 if airborne || (turning && magnitude != ZERO) => (Phase::Moonfall, -magnitude),
        0 => (Phase::Ground, -magnitude),
        1 => (Phase::Rising, -magnitude),
        2 if airborne || turning => (Phase::Falling, magnitude),
        2 if magnitude == ZERO => (Phase::GroundFalling, ZERO),
        2 => (Phase::Ground, magnitude),
        _ => return Err(data_failure(None, "movement vertical phase")),
    };
    let [bounce, _] = word(wram, source::SAMUS_BOUNCE_STATE)?.to_le_bytes();
    let bounces = match bounce {
        0 => Bounces::None,
        1 => Bounces::Once,
        2 => Bounces::Twice,
        _ => return Err(data_failure(None, "movement bounce count")),
    };
    let pose_at = |field| -> Result<Option<Pose>, Outcome> {
        let id = word(wram, field)?;
        if id == u16::MAX {
            return Ok(None);
        }
        map::key_of(PoseId(id))
            .map(Some)
            .ok_or_else(|| unsupported("movement seed remembered pose"))
    };
    let choices = Choices {
        latest: pose_at(source::SAMUS_PREV_POSE)?.unwrap_or(pose),
        before: pose_at(source::SAMUS_LAST_DIFFERENT_POSE)?,
    };
    let knockback = knockback(wram)?;
    Ok(Samus {
        position: Position {
            x: fixed(wram, source::SAMUS_X_POS, source::SAMUS_X_SUBPOS)?,
            y: fixed(wram, source::SAMUS_Y_POS, source::SAMUS_Y_SUBPOS)?,
        },
        run: Run {
            speed: fixed(
                wram,
                source::SAMUS_X_BASE_SPEED,
                source::SAMUS_X_BASE_SUBSPEED,
            )?,
            way,
            carry,
            dash: fixed(
                wram,
                source::SAMUS_X_EXTRA_RUN_SPEED,
                source::SAMUS_X_EXTRA_RUN_SUBSPEED,
            )?,
            dashing: if word(wram, source::SAMUS_HAS_MOMENTUM_FLAG)? == 0 {
                Dashing::Off
            } else {
                Dashing::On
            },
        },
        vertical: Vertical {
            speed,
            phase,
            bounces,
        },
        pose,
        choices,
        seat: match word(wram, source::SAMUS_SLOPE_ADJUSTED)? {
            0 => Seat::Unseated,
            1 => Seat::Seated,
            _ => return Err(data_failure(None, "movement slope seat")),
        },
        jump_held: jump_held(wram)?,
        knockback,
        getaway: getaway(wram)?,
        getaway_release_speed: None,
        pending_proposal: None,
    })
}

pub(crate) fn getaway(wram: &[u8]) -> Result<player::movement::Getaway, Outcome> {
    use player::movement::Getaway;
    let field = |name, offset| word(wram, WramWord { name, offset });
    let handler = field("Samus movement handler", 0x0a58)?;
    let pose_turn = field("Samus pose turn handler", 0x0a5a)?;
    match (handler, pose_turn) {
        (0xe90e, 0xe12e) => Ok(Getaway::Pending),
        (0xe90e, 0xe1c8) => match field("Samus shove side", 0x0a62)? {
            1 => Ok(Getaway::Travelling(Side::Left)),
            2 => Ok(Getaway::Travelling(Side::Right)),
            _ => Err(data_failure(None, "recorded shove side")),
        },
        _ => Ok(Getaway::Idle),
    }
}

pub(crate) fn jump_held(wram: &[u8]) -> Result<JumpHeld, Outcome> {
    Ok(JumpHeld {
        frames: Wrapping(word(wram, source::SAMUS_JUMP_HELD_FRAMES)?),
        before: if word(wram, source::SAMUS_POSE_INPUT_HANDLER)? == 0xE926 {
            FrameBefore::LandedOrEnded
        } else {
            FrameBefore::Other
        },
    })
}

fn knockback(wram: &[u8]) -> Result<Knockback, Outcome> {
    let time_left = u8::try_from(word(wram, source::SAMUS_KNOCKBACK_TIMER)?)
        .ok()
        .and_then(PushFrames::new)
        .ok_or_else(|| data_failure(None, "movement push time"))?;
    let side = match word(wram, source::SAMUS_KNOCKBACK_X_DIRECTION)? {
        0 => Side::Left,
        1 => Side::Right,
        _ => return Err(data_failure(None, "movement push side")),
    };
    let push = match word(wram, source::SAMUS_KNOCKBACK_DIRECTION)? {
        0 => None,
        1..=3 => Some(Push::Up),
        4 | 5 => Some(Push::Down),
        _ => return Err(data_failure(None, "movement push under way")),
    };
    Ok(Knockback {
        time_left,
        side,
        push,
    })
}

pub(crate) use player::movement::{ElevatorMotion as Elevator, MovementCinematic as Cinematic};

pub struct Input {
    pub sprite: player::pose::Sprite,
    pub(crate) cinematic: Cinematic,
    pub pad: Buttons,
    pub pressed: Buttons,
    pub items: Set<Item>,
    pub ahead: player::appearance::Ahead,
    elevator: Elevator,
    pub parity: Parity,
    pub world: MovementWorld,
}

impl Input {
    pub(crate) const fn stimuli(&self) -> game::production::MovementInputs {
        game::production::MovementInputs {
            sprite_before_movement: self.sprite,
            cinematic: self.cinematic,
            pad: self.pad,
            pressed: self.pressed,
            items: self.items,
            spin_turn: self.ahead.spin_turn,
            elevator: self.elevator,
            parity: self.parity,
            animation_ends: self.ahead.end,
        }
    }
}

pub(crate) fn advance_failure(
    cut: u64,
    initial_pose: Pose,
    missing_seed: &str,
    fault: game::production::ProductionFault,
) -> Outcome {
    use game::production::{ProductionFault, Unsupported};
    if fault == ProductionFault::Unsupported(Unsupported::PoseContent(initial_pose)) {
        return data_failure(Some(cut), missing_seed);
    }
    super::production_failure(cut, fault)
}

pub(crate) fn pad(value: u16) -> Buttons {
    use types::button as B;
    [
        (0x8000, B::RUN),
        (0x0080, B::JUMP),
        (0x0040, B::SHOOT),
        (0x0200, B::LEFT),
        (0x0100, B::RIGHT),
        (0x0800, B::UP),
        (0x0400, B::DOWN),
        (0x0010, B::AIM_UP),
        (0x0020, B::AIM_DOWN),
    ]
    .into_iter()
    .filter(|(bit, _)| value & bit != 0)
    .fold(Buttons::default(), |out, (_, button)| {
        Buttons(out.0 | button.0)
    })
}

pub(crate) fn items(value: u16) -> Set<Item> {
    let mut items = Set::default();
    for (bit, item) in [
        (0x0001, Item::VariaSuit),
        (0x0002, Item::SpringBall),
        (0x0004, Item::MorphBall),
        (0x0008, Item::ScrewAttack),
        (0x0020, Item::GravitySuit),
        (0x0100, Item::HiJumpBoots),
        (0x0200, Item::SpaceJump),
        (0x2000, Item::SpeedBooster),
    ] {
        items[item] = value & bit != 0;
    }
    items
}

pub(crate) struct Borrowed {
    pub held: Buttons,
    pub pressed: Buttons,
    pub items: Set<Item>,
    cinematic: Cinematic,
    elevator: Elevator,
    pub parity: Parity,
    pub world: MovementWorld,
}

impl Borrowed {
    pub(crate) const fn in_cinematic(&self) -> bool {
        matches!(self.cinematic, Cinematic::Active)
    }

    pub(crate) const fn riding_elevator(&self) -> bool {
        matches!(self.elevator, Elevator::Moving)
    }
}

pub(crate) fn borrowed(
    current: &[u8],
    geometry: &[u8],
    content: &Content,
) -> Result<Borrowed, Outcome> {
    Ok(Borrowed {
        held: pad(word(current, source::JOYPAD1_LASTKEYS)?),
        pressed: pad(word(current, source::JOYPAD1_NEWKEYS)?),
        items: items(word(current, source::EQUIPPED_ITEMS)?),
        cinematic: Cinematic::from(word(current, source::CINEMATIC_ACTIVE)? != 0),
        elevator: Elevator::from(word(current, source::ELEVATOR_STATUS)? != 0),
        parity: if word(current, source::NMI_FRAME_COUNTER_WORD)? & 1 == 0 {
            Parity::Even
        } else {
            Parity::Odd
        },
        world: world(geometry, content)?,
    })
}

pub fn input(wram: &[u8], actual_pose: Pose, content: &Content) -> Result<Input, Outcome> {
    input_at(wram, wram, actual_pose, content)
}

pub(crate) fn input_at(
    wram: &[u8],
    world_wram: &[u8],
    actual_pose: Pose,
    content: &Content,
) -> Result<Input, Outcome> {
    let raw_pose = PoseId(word(wram, source::SAMUS_POSE)?);
    let observed_figure = content
        .clips
        .of(raw_pose)
        .ok_or_else(|| unsupported("appearance figure observation"))?;
    let imported = content
        .clips
        .poses()
        .iter()
        .find(|imported| {
            imported.figure.pose == actual_pose
                && imported.figure.sprite == observed_figure.figure.sprite
        })
        .ok_or_else(|| unsupported("actual movement pose animation content"))?;
    let step = imported
        .step_of(AnimationFrame(word(wram, source::SAMUS_ANIM_FRAME)?))
        .ok_or_else(|| data_failure(None, "appearance observed playhead"))?;
    let timer = u8::try_from(word(wram, source::SAMUS_ANIM_FRAME_TIMER)?)
        .map_err(|_| data_failure(None, "appearance observed frame count"))?;
    let [laps, stage] = word(wram, source::SPEED_BOOSTER_LEVEL)?.to_le_bytes();
    let stage = player::appearance::BoostStage::ALL
        .get(usize::from(stage))
        .copied()
        .ok_or_else(|| data_failure(None, "appearance observed boost stage"))?;
    let appearance = player::appearance::Appearance {
        animation: player::appearance::Animation {
            progress: player::appearance::ClipProgress::new(
                step,
                player::appearance::Frames(timer),
            ),
            stage,
            laps_left: observed_laps(laps),
        },
        ..player::appearance::Appearance::initialized(super::appearance::energy(wram)?)
    };
    let ahead = player::appearance::Ahead::of(&appearance, imported.figure, &content.appearance)
        .map_err(|_| unsupported("actual movement pose animation content"))?;
    Ok(Input {
        sprite: observed_figure.figure.sprite,
        cinematic: Cinematic::from(word(wram, source::CINEMATIC_ACTIVE)? != 0),
        pad: pad(word(wram, source::JOYPAD1_LASTKEYS)?),
        pressed: pad(word(wram, source::JOYPAD1_NEWKEYS)?),
        items: items(word(wram, source::EQUIPPED_ITEMS)?),
        ahead,
        elevator: Elevator::from(word(wram, source::ELEVATOR_STATUS)? != 0),
        parity: if word(wram, source::NMI_FRAME_COUNTER_WORD)? & 1 == 0 {
            Parity::Even
        } else {
            Parity::Odd
        },
        world: world(world_wram, content)?,
    })
}

const fn observed_laps(laps: u8) -> player::appearance::LapsLeft {
    let Some(laps) = player::appearance::Laps::new(laps) else {
        return player::appearance::LapsLeft::WithoutBooster;
    };
    player::appearance::LapsLeft::WithBooster(laps)
}

fn world(wram: &[u8], content: &Content) -> Result<MovementWorld, Outcome> {
    level_world(wram, content, enemy_roster(wram)?)
}

pub(crate) fn roster_slots(wram: &[u8]) -> Result<Vec<u16>, Outcome> {
    let mut slots = Vec::new();
    for occurrence in 0..=32 {
        let index = source::INTERACTIVE_ENEMY_INDICES
            .word(occurrence)
            .and_then(|field| field.read(wram))
            .map_err(|_| data_failure(None, "prior-cut interactive roster observation"))?;
        if index == u16::MAX {
            return Ok(slots);
        }
        if occurrence == 32 || !index.is_multiple_of(64) || index >= 2048 {
            return Err(data_failure(
                None,
                "prior-cut interactive roster slot or termination",
            ));
        }
        slots.push(index / 64);
    }
    Err(data_failure(
        None,
        "prior-cut interactive roster termination",
    ))
}

pub(crate) fn enemy_roster(wram: &[u8]) -> Result<Vec<types::Hitbox>, Outcome> {
    let mut boxes = Vec::new();
    for slot in roster_slots(wram)? {
        let read = |field| {
            source::ENEMY_DATA
                .word(field, slot)
                .and_then(|source| source.read(wram))
                .map_err(|_| data_failure(None, "enemy geometry observation"))
        };
        if read(source::ENEMY_SPECIES)? == 0 {
            return Err(data_failure(
                None,
                "prior-cut interactive roster occupied slot",
            ));
        }
        let observed_solid = (read(source::ENEMY_PROPERTIES)? & 0x8000) != 0;
        let observed_frozen = read(source::ENEMY_FROZEN_TIMER)? != 0;
        if observed_solid || observed_frozen {
            boxes.push(types::Hitbox {
                centre: types::Pair {
                    x: Wrapping(read(source::ENEMY_X_POS)?),
                    y: Wrapping(read(source::ENEMY_Y_POS)?),
                },
                radius: Radius {
                    x: Wrapping(read(source::ENEMY_X_RADIUS)?),
                    y: Wrapping(read(source::ENEMY_Y_RADIUS)?),
                },
            });
        }
    }
    Ok(boxes)
}

pub(crate) fn refused(refused: &player::movement::Refused<tilemap::MotionRefusal>) -> String {
    use player::movement::Question;
    use tilemap::MotionRefusal;
    let cell = match refused.question {
        Question::Span { cell, .. } => types::Cell::from(cell),
        Question::Touch(touch) => touch.cell,
    };
    let place = match refused.reason {
        MotionRefusal::MissingTouchAnswer(_) => "Touch",
        MotionRefusal::Outside => "Outside",
    };
    format!("blocks: {place}({}, {})", cell.x, cell.y)
}

pub(crate) fn level_world(
    wram: &[u8],
    content: &Content,
    enemies: Vec<types::Hitbox>,
) -> Result<MovementWorld, Outcome> {
    let (cells, room) = level_cells(wram, content)?;
    MovementWorld::new(cells, room, enemies)
        .map_err(|_| data_failure(None, "admitted movement world relation"))
}

fn level_cells(
    wram: &[u8],
    content: &Content,
) -> Result<(tilemap::RoomCells, tilemap::RoomContent), Outcome> {
    let width = word(wram, source::ROOM_WIDTH_IN_BLOCKS)?;
    let height = word(wram, source::ROOM_HEIGHT_IN_BLOCKS)?;
    if width > 255 {
        return Err(unsupported("movement wrapped level addressing"));
    }
    let count = usize::from(width)
        .checked_mul(usize::from(height))
        .ok_or_else(|| data_failure(None, "level observation size"))?;
    let byte_count = count
        .checked_mul(2)
        .ok_or_else(|| data_failure(None, "level observation bytes"))?;
    let words = source::LEVEL_DATA
        .read(wram)
        .ok()
        .and_then(|bytes| bytes.get(..byte_count))
        .ok_or_else(|| data_failure(None, "level observation"))?;
    let bts = source::BTS
        .read(wram)
        .ok()
        .and_then(|bytes| bytes.get(..count))
        .ok_or_else(|| data_failure(None, "level BTS observation"))?;
    let room = import::room::decode(
        content.rom.lorom(),
        data::room::RoomKey::from_room_pointer(word(wram, source::ROOM_PTR)?),
    )
    .map_err(|_| data_failure(None, "room door content"))?;
    let level: Vec<data::level::Block> = words
        .as_chunks::<2>()
        .0
        .iter()
        .zip(bts)
        .map(|(bytes, bts)| data::level::Block::new(u16::from_le_bytes(*bytes), *bts))
        .collect();
    let shapes = game::content::loader::slope_shapes(&content.assets.rooms.slopes)
        .map_err(|_| data_failure(None, "slope shapes"))?;
    let cells = game::content::loader::cells(
        &level,
        width,
        room.area,
        (&content.assets.rooms.reactions, &shapes),
    )
    .map_err(|_| data_failure(None, "level cells"))?;
    let doors = room
        .doors
        .doors
        .iter()
        .zip(0_u16..=u16::MAX)
        .map(|(door, place)| tilemap::DoorExit {
            key: types::room_cell::DoorPlace(place),
            exit: match door {
                import::room::Door::ToRoom(_) => {
                    tilemap::DoorLeads::ToAnotherRoom(types::DoorwayId(place))
                }
                import::room::Door::Nowhere | import::room::Door::HeaderInRam(_) => {
                    tilemap::DoorLeads::Nowhere
                }
            },
        });
    let room = game::content::loader::exits(doors);
    Ok((cells, room))
}

pub(crate) struct Expected {
    pub cache: crate::cache::Cache,
    pub selection: super::index::Expectations,
    pub witness: Option<super::recorded::Witness>,
}

impl Expected {
    pub fn read(&mut self, cut: u64) -> Result<super::readers::ExpectedCut, Outcome> {
        let record = super::readers::record(&mut self.cache, cut)?;
        let wram = &record.wram;
        let outputs_selected = !matches!(self.selection.output_cut, Some(at) if at != cut);
        let semantics = expected(wram, &self.selection.fields)?;
        let mut fields = semantics.clone();
        if outputs_selected {
            self.append_outputs(&mut fields, wram)?;
        }
        Ok(super::readers::ExpectedCut {
            fields,
            semantic_count: semantics.len(),
            semantics,
            output_count: if outputs_selected {
                self.selection.outputs.len()
            } else {
                0
            },
            replies: 0,
        })
    }

    fn append_outputs(&self, fields: &mut Vec<Observation>, wram: &[u8]) -> Result<(), Outcome> {
        let Some(super::recorded::Witness::WallCells { wall, reached, .. }) = &self.witness else {
            fields.extend(expected(wram, &self.selection.outputs)?);
            return Ok(());
        };
        for output in &self.selection.outputs {
            match output.as_str() {
                WALL_TEST => fields.push(self::wall(*wall)),
                REACHED => fields.push(self::reached(reached)),
                _ => fields.extend(expected(wram, std::slice::from_ref(output))?),
            }
        }
        Ok(())
    }
}

pub fn expected(wram: &[u8], selected: &[impl AsRef<str>]) -> Result<Vec<Observation>, Outcome> {
    let travels = crate::decode::directional_travel(wram)
        .map_err(|_| data_failure(None, "directional travel observation"))?;
    selected
        .iter()
        .map(|field| expected_field(wram, field.as_ref(), &travels))
        .collect()
}

pub(crate) const POSITION: [&str; 2] = ["movement.position.x", "movement.position.y"];
pub(crate) const TRAVELS: [&str; 4] = [
    travel_field(player::movement::Direction::Left),
    travel_field(player::movement::Direction::Right),
    travel_field(player::movement::Direction::Up),
    travel_field(player::movement::Direction::Down),
];

pub(crate) const fn travel_field(direction: player::movement::Direction) -> &'static str {
    use player::movement::Direction;
    match direction {
        Direction::Left => "movement.travel.Left",
        Direction::Right => "movement.travel.Right",
        Direction::Up => "movement.travel.Up",
        Direction::Down => "movement.travel.Down",
    }
}
pub(crate) const LANDING_FLOOR: &str = "movement.landing.floor";
const WALL_TEST: &str = "movement.wall_test";
const REACHED: &str = "movement.reached";
pub(crate) const NAMES: [&str; 14] = [
    "movement.position.x",
    "movement.position.y",
    "movement.vertical_speed",
    "movement.base-speed",
    "movement.travel.Left",
    "movement.travel.Right",
    "movement.travel.Up",
    "movement.travel.Down",
    "movement.landing.pose",
    "movement.pose",
    "movement.drawn-jump-held",
    LANDING_FLOOR,
    WALL_TEST,
    REACHED,
];

fn expected_field(
    wram: &[u8],
    field: &str,
    travels: &player::movement::DirectionalTravels,
) -> Result<Observation, Outcome> {
    use player::movement::Direction;

    let quantity = |value: i64| Ok(Observation::quantity(field, value));
    let fixed_at = |whole, fraction| quantity(i64::from(fixed(wram, whole, fraction)?.0));
    let travel = |direction: Direction| quantity(i64::from(travels[direction].0.0));
    match field {
        "movement.position.x" => fixed_at(source::SAMUS_X_POS, source::SAMUS_X_SUBPOS),
        "movement.position.y" => fixed_at(source::SAMUS_Y_POS, source::SAMUS_Y_SUBPOS),
        "movement.vertical_speed" => fixed_at(source::SAMUS_Y_SPEED, source::SAMUS_Y_SUBSPEED),
        "movement.base-speed" => {
            fixed_at(source::SAMUS_X_BASE_SPEED, source::SAMUS_X_BASE_SUBSPEED)
        }
        "movement.travel.Left" => travel(Direction::Left),
        "movement.travel.Right" => travel(Direction::Right),
        "movement.travel.Up" => travel(Direction::Up),
        "movement.travel.Down" => travel(Direction::Down),
        "movement.landing.pose" | "movement.pose" => {
            let raw = PoseId(word(wram, source::SAMUS_POSE)?);
            let pose = map::key_of(raw).ok_or_else(|| unsupported("movement pose observation"))?;
            pose_observation(field, pose)
        }
        "movement.drawn-jump-held" => Ok(jump_part(jump_held(wram)?)),
        LANDING_FLOOR => {
            let response = crate::source::WramWord {
                name: "landing floor result",
                offset: 0x0a2e,
            };
            quantity(i64::from(word(wram, response)? == 5))
        }
        _ => Err(data_failure(None, "movement observation scope")),
    }
}

pub(crate) fn landing_pose(pose: Pose) -> Result<Observation, Outcome> {
    pose_observation("movement.landing.pose", pose)
}

pub(crate) fn jump_part(held: JumpHeld) -> Observation {
    let mut bytes = held.frames.0.to_le_bytes().to_vec();
    bytes.push(u8::from(held.before == FrameBefore::LandedOrEnded));
    Observation {
        field: "movement.drawn-jump-held".to_owned(),
        bytes,
    }
}

pub(crate) fn movement_pose(pose: Pose) -> Result<Observation, Outcome> {
    pose_observation("movement.pose", pose)
}

pub(crate) fn pose_observation(field: &str, pose: Pose) -> Result<Observation, Outcome> {
    Observation::encoded(field, &pose)
}

pub(crate) fn wall(result: player::movement::WallTest) -> Observation {
    let number = match result {
        player::movement::WallTest::Neither => 0,
        player::movement::WallTest::Readied => 1,
        player::movement::WallTest::Kicked => 2,
    };
    Observation::quantity("movement.wall_test", number)
}

pub(crate) fn reached(cells: &[types::Touch]) -> Observation {
    let mut bytes = Vec::new();
    for touch in cells {
        let way = match touch.way {
            types::Way::Look => 0,
            types::Way::Move(types::Heading::Left) => 1,
            types::Way::Move(types::Heading::Right) => 2,
            types::Way::Move(types::Heading::Up) => 3,
            types::Way::Move(types::Heading::Down) => 4,
        };
        bytes.extend(touch.cell.x.wrapping_mul(16).to_le_bytes());
        bytes.extend(touch.cell.y.wrapping_mul(16).to_le_bytes());
        bytes.push(way);
    }
    Observation {
        field: "movement.reached".to_owned(),
        bytes,
    }
}

#[cfg(test)]
mod tests;
