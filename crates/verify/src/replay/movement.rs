use super::{compare::Observation, data_failure, result::Outcome};
use crate::source::{self, WramWord};
use core::num::Wrapping;
use data::assets::samus::map;

use super::ordinary::Content;
use data::pose::PoseId;
use game::production::world::MovementWorld;
use import::samus::rom_tables::records::animation::AnimationFrame;
use player::movement::{
    Bounces, Carry, Choices, Dashing, FloorResponseKind, FrameBefore, JumpHeld, Knockback, Phase,
    Push, PushFrames, Run, Samus, Seat, Vertical,
};
use player::pose::{Action, Pose, Turn};
use types::{Buttons, Facing, Fixed, Item, Parity, Position, Radius, Set, Side, ZERO};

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

pub(crate) fn seed(wram: &[u8]) -> Result<Samus, Outcome> {
    if getaway(wram)? == player::movement::Getaway::Idle {
        observed_state(wram)
    } else {
        Err(unsupported("movement seed inside a getaway shove"))
    }
}

struct HorizontalMotion {
    carry: Carry,
    way: Side,
}

impl HorizontalMotion {
    fn read(wram: &[u8], facing: Facing) -> Result<Self, Outcome> {
        match word(wram, source::SAMUS_X_ACCEL_MODE)? {
            0 => Ok(Self::new(Carry::FollowsPad, Side::of(facing))),
            1 => Ok(Self::new(Carry::CarriesOn, Side::of(facing.back()))),
            2 => Ok(Self::new(Carry::CarriesOn, Side::of(facing))),
            _ => Err(data_failure(None, "movement speed mode")),
        }
    }

    const fn new(carry: Carry, way: Side) -> Self {
        Self { carry, way }
    }
}

struct VerticalMotion {
    phase: Phase,
    speed: Fixed,
}

const fn is_airborne(action: Action) -> bool {
    matches!(
        action,
        Action::Jumping
            | Action::Spinning
            | Action::Falling
            | Action::WallJumping
            | Action::Leaping
    )
}

const fn is_turning(action: Action) -> bool {
    matches!(action, Action::Turning(Turn::Jump | Turn::Fall))
}

impl VerticalMotion {
    fn read(wram: &[u8], action: Action) -> Result<Self, Outcome> {
        let magnitude = fixed(wram, source::SAMUS_Y_SPEED, source::SAMUS_Y_SUBSPEED)?;
        match word(wram, source::SAMUS_Y_DIR)? {
            0 => Ok(
                if is_airborne(action) || (is_turning(action) && magnitude != ZERO) {
                    Self::new(Phase::Moonfall, -magnitude)
                } else {
                    Self::new(Phase::Ground, -magnitude)
                },
            ),
            1 => Ok(Self::new(Phase::Rising, -magnitude)),
            2 => Ok(if is_airborne(action) || is_turning(action) {
                Self::new(Phase::Falling, magnitude)
            } else {
                Self::settling(magnitude)
            }),
            _ => Err(data_failure(None, "movement vertical phase")),
        }
    }

    fn settling(magnitude: Fixed) -> Self {
        if magnitude == ZERO {
            Self::new(Phase::GroundFalling, ZERO)
        } else {
            Self::new(Phase::Ground, magnitude)
        }
    }

    const fn new(phase: Phase, speed: Fixed) -> Self {
        Self { phase, speed }
    }
}

fn observed_bounces(wram: &[u8]) -> Result<Bounces, Outcome> {
    let [bounce, _] = word(wram, source::SAMUS_BOUNCE_STATE)?.to_le_bytes();
    match bounce {
        0 => Ok(Bounces::None),
        1 => Ok(Bounces::Once),
        2 => Ok(Bounces::Twice),
        _ => Err(data_failure(None, "movement bounce count")),
    }
}

pub(crate) fn observed_state(wram: &[u8]) -> Result<Samus, Outcome> {
    let pose = map::key_of(PoseId(word(wram, source::SAMUS_POSE)?))
        .ok_or_else(|| unsupported("movement seed pose"))?;
    let horizontal = HorizontalMotion::read(wram, pose.facing)?;
    let VerticalMotion { phase, speed } = VerticalMotion::read(wram, pose.action)?;
    let bounces = observed_bounces(wram)?;
    let choices = Choices {
        latest: remembered_pose(wram, source::SAMUS_PREV_POSE)?.unwrap_or(pose),
        before: remembered_pose(wram, source::SAMUS_LAST_DIFFERENT_POSE)?,
    };
    let knockback = knockback(wram)?;
    Ok(Samus {
        position: Position {
            x: fixed(wram, source::SAMUS_X_POS, source::SAMUS_X_SUBPOS)?,
            y: fixed(wram, source::SAMUS_Y_POS, source::SAMUS_Y_SUBPOS)?,
        },
        run: observed_run(wram, horizontal)?,
        vertical: Vertical {
            speed,
            phase,
            bounces,
        },
        pose,
        choices,
        seat: seat(word(wram, source::SAMUS_SLOPE_ADJUSTED)?)?,
        jump_held: jump_held(wram)?,
        knockback,
        getaway: getaway(wram)?,
        getaway_release_speed: None,
        pending_proposal: None,
    })
}

fn remembered_pose(wram: &[u8], field: WramWord) -> Result<Option<Pose>, Outcome> {
    let id = word(wram, field)?;
    if id == u16::MAX {
        Ok(None)
    } else {
        map::key_of(PoseId(id))
            .map(Some)
            .ok_or_else(|| unsupported("movement seed remembered pose"))
    }
}

fn observed_run(
    wram: &[u8],
    HorizontalMotion { carry, way }: HorizontalMotion,
) -> Result<Run, Outcome> {
    Ok(Run {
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
        0 => Ok(Side::Left),
        1 => Ok(Side::Right),
        _ => Err(data_failure(None, "movement push side")),
    }?;
    let push = match word(wram, source::SAMUS_KNOCKBACK_DIRECTION)? {
        0 => Ok(None),
        1..=3 => Ok(Some(Push::Up)),
        4 | 5 => Ok(Some(Push::Down)),
        _ => Err(data_failure(None, "movement push under way")),
    }?;
    Ok(Knockback {
        time_left,
        side,
        push,
    })
}

pub(crate) use player::movement::{ElevatorMotion, MovementCinematic};

pub(crate) struct Input {
    pub sprite: player::pose::Sprite,
    pub(crate) cinematic: MovementCinematic,
    pub pad: Buttons,
    pub pressed: Buttons,
    pub items: Set<Item>,
    pub ahead: player::appearance::Ahead,
    elevator: ElevatorMotion,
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
        data_failure(Some(cut), missing_seed)
    } else {
        super::production_failure(cut, fault)
    }
}

struct PadMask {
    bit: u16,
    button: Buttons,
}

impl PadMask {
    const fn new(bit: u16, button: Buttons) -> Self {
        Self { bit, button }
    }
}

pub(crate) fn pad(value: u16) -> Buttons {
    use types::button;
    [
        PadMask::new(0x8000, button::RUN),
        PadMask::new(0x0080, button::JUMP),
        PadMask::new(0x0040, button::SHOOT),
        PadMask::new(0x0200, button::LEFT),
        PadMask::new(0x0100, button::RIGHT),
        PadMask::new(0x0800, button::UP),
        PadMask::new(0x0400, button::DOWN),
        PadMask::new(0x0010, button::AIM_UP),
        PadMask::new(0x0020, button::AIM_DOWN),
    ]
    .into_iter()
    .filter(|mask| value & mask.bit != 0)
    .fold(Buttons::default(), |out, mask| out.union(mask.button))
}

struct ItemMask {
    bit: u16,
    item: Item,
}

const ITEM_MASKS: [ItemMask; 8] = [
    ItemMask {
        bit: 0x0001,
        item: Item::VariaSuit,
    },
    ItemMask {
        bit: 0x0002,
        item: Item::SpringBall,
    },
    ItemMask {
        bit: 0x0004,
        item: Item::MorphBall,
    },
    ItemMask {
        bit: 0x0008,
        item: Item::ScrewAttack,
    },
    ItemMask {
        bit: 0x0020,
        item: Item::GravitySuit,
    },
    ItemMask {
        bit: 0x0100,
        item: Item::HiJumpBoots,
    },
    ItemMask {
        bit: 0x0200,
        item: Item::SpaceJump,
    },
    ItemMask {
        bit: 0x2000,
        item: Item::SpeedBooster,
    },
];

pub(crate) fn items(value: u16) -> Set<Item> {
    let mut items = Set::default();
    for ItemMask { bit, item } in ITEM_MASKS {
        if value & bit != 0 {
            items.insert(item);
        } else {
            items.remove(item);
        }
    }
    items
}

pub(crate) struct Borrowed {
    pub held: Buttons,
    pub pressed: Buttons,
    pub items: Set<Item>,
    cinematic: MovementCinematic,
    elevator: ElevatorMotion,
    pub parity: Parity,
    pub world: MovementWorld,
}

impl Borrowed {
    pub(crate) const fn is_in_cinematic(&self) -> bool {
        matches!(self.cinematic, MovementCinematic::Active)
    }

    pub(crate) const fn is_riding_elevator(&self) -> bool {
        matches!(self.elevator, ElevatorMotion::Moving)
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
        cinematic: if word(current, source::CINEMATIC_ACTIVE)? != 0 {
            MovementCinematic::Active
        } else {
            MovementCinematic::Inactive
        },
        elevator: if word(current, source::ELEVATOR_STATUS)? != 0 {
            ElevatorMotion::Moving
        } else {
            ElevatorMotion::Held
        },
        parity: if word(current, source::NMI_FRAME_COUNTER_WORD)? & 1 == 0 {
            Parity::Even
        } else {
            Parity::Odd
        },
        world: world(geometry, content)?,
    })
}

pub(crate) fn input(wram: &[u8], actual_pose: Pose, content: &Content) -> Result<Input, Outcome> {
    input_at(wram, wram, actual_pose, content)
}

fn imported_pose(
    clips: &import::samus::clips::Clips,
    actual_pose: Pose,
    observed: player::appearance::Figure,
) -> Result<&import::samus::clips::Imported, Outcome> {
    clips
        .poses()
        .iter()
        .find(|imported| is_figure_of(imported, actual_pose, observed))
        .ok_or_else(|| unsupported("actual movement pose animation content"))
}

fn is_figure_of(
    imported: &import::samus::clips::Imported,
    pose: Pose,
    observed: player::appearance::Figure,
) -> bool {
    imported.figure.pose == pose && imported.figure.sprite == observed.sprite
}

fn observed_appearance(
    wram: &[u8],
    imported: &import::samus::clips::Imported,
) -> Result<player::appearance::Appearance, Outcome> {
    let step = imported
        .step_of(AnimationFrame(word(wram, source::SAMUS_ANIM_FRAME)?))
        .ok_or_else(|| data_failure(None, "appearance observed playhead"))?;
    let timer = u8::try_from(word(wram, source::SAMUS_ANIM_FRAME_TIMER)?)
        .map_err(|_| data_failure(None, "appearance observed frame count"))?;
    let [laps, stage] = word(wram, source::SPEED_BOOSTER_LEVEL)?.to_le_bytes();
    let boost_stage = player::appearance::BoostStage::ALL
        .get(usize::from(stage))
        .copied()
        .ok_or_else(|| data_failure(None, "appearance observed boost stage"))?;
    Ok(player::appearance::Appearance {
        animation: player::appearance::Animation {
            progress: player::appearance::ClipProgress::new(
                step,
                player::appearance::Frames(timer),
            ),
            stage: boost_stage,
            laps_left: observed_laps(laps),
        },
        ..player::appearance::Appearance::initialized(super::appearance::energy(wram)?)
    })
}

fn cinematic(wram: &[u8]) -> Result<MovementCinematic, Outcome> {
    Ok(if word(wram, source::CINEMATIC_ACTIVE)? != 0 {
        MovementCinematic::Active
    } else {
        MovementCinematic::Inactive
    })
}

fn elevator(wram: &[u8]) -> Result<ElevatorMotion, Outcome> {
    Ok(if word(wram, source::ELEVATOR_STATUS)? != 0 {
        ElevatorMotion::Moving
    } else {
        ElevatorMotion::Held
    })
}

pub(crate) fn input_at(
    wram: &[u8],
    world_wram: &[u8],
    actual_pose: Pose,
    content: &Content,
) -> Result<Input, Outcome> {
    let raw_pose = PoseId(word(wram, source::SAMUS_POSE)?);
    let observed_figure = content
        .appearance
        .clips
        .of(raw_pose)
        .ok_or_else(|| unsupported("appearance figure observation"))?;
    let imported = imported_pose(
        &content.appearance.clips,
        actual_pose,
        observed_figure.figure,
    )?;
    let appearance = observed_appearance(wram, imported)?;
    let ahead =
        player::appearance::Ahead::of(&appearance, imported.figure, &content.appearance.model)
            .map_err(|_| unsupported("actual movement pose animation content"))?;
    Ok(Input {
        sprite: observed_figure.figure.sprite,
        cinematic: cinematic(wram)?,
        pad: pad(word(wram, source::JOYPAD1_LASTKEYS)?),
        pressed: pad(word(wram, source::JOYPAD1_NEWKEYS)?),
        items: items(word(wram, source::EQUIPPED_ITEMS)?),
        ahead,
        elevator: elevator(wram)?,
        parity: if word(wram, source::NMI_FRAME_COUNTER_WORD)? & 1 == 0 {
            Parity::Even
        } else {
            Parity::Odd
        },
        world: world(world_wram, content)?,
    })
}

fn seat(adjusted: u16) -> Result<Seat, Outcome> {
    match adjusted {
        0 => Ok(Seat::Unseated),
        1 => Ok(Seat::Seated),
        _ => Err(data_failure(None, "movement slope seat")),
    }
}

const fn observed_laps(laps: u8) -> player::appearance::LapsLeft {
    match player::appearance::Laps::new(laps) {
        Some(count) => player::appearance::LapsLeft::WithBooster(count),
        None => player::appearance::LapsLeft::WithoutBooster,
    }
}

fn world(wram: &[u8], content: &Content) -> Result<MovementWorld, Outcome> {
    level_world(wram, content, enemy_roster(wram)?)
}

pub(crate) fn roster_slots(wram: &[u8]) -> Result<Vec<u16>, Outcome> {
    (0..=32)
        .map(|occurrence| roster_slot(wram, occurrence))
        .map_while(Result::transpose)
        .collect()
}

fn roster_slot(wram: &[u8], occurrence: u16) -> Result<Option<u16>, Outcome> {
    let index = source::INTERACTIVE_ENEMY_INDICES
        .word(occurrence)
        .and_then(|field| field.read(wram))
        .map_err(|_| data_failure(None, "prior-cut interactive roster observation"))?;
    if index == u16::MAX {
        Ok(None)
    } else {
        occupied_slot(index, occurrence).map(Some)
    }
}

fn occupied_slot(index: u16, occurrence: u16) -> Result<u16, Outcome> {
    if occurrence == 32 || !index.is_multiple_of(64) || index >= 2048 {
        Err(data_failure(
            None,
            "prior-cut interactive roster slot or termination",
        ))
    } else {
        Ok(index / 64)
    }
}

pub(crate) fn enemy_roster(wram: &[u8]) -> Result<Vec<types::Hitbox>, Outcome> {
    roster_slots(wram)?
        .into_iter()
        .map(|slot| enemy_hitbox(wram, slot))
        .filter_map(Result::transpose)
        .collect()
}

fn enemy_hitbox(wram: &[u8], slot: u16) -> Result<Option<types::Hitbox>, Outcome> {
    let read = |field| {
        source::ENEMY_DATA
            .word(field, slot)
            .and_then(|source| source.read(wram))
            .map_err(|_| data_failure(None, "enemy geometry observation"))
    };
    if read(source::ENEMY_SPECIES)? == 0 {
        Err(data_failure(
            None,
            "prior-cut interactive roster occupied slot",
        ))
    } else {
        let properties = read(source::ENEMY_PROPERTIES)?;
        let frozen_timer = read(source::ENEMY_FROZEN_TIMER)?;
        Ok(if (properties & 0x8000) != 0 || frozen_timer != 0 {
            Some(types::Hitbox {
                centre: types::Pair {
                    x: Wrapping(read(source::ENEMY_X_POS)?),
                    y: Wrapping(read(source::ENEMY_Y_POS)?),
                },
                radius: Radius {
                    x: Wrapping(read(source::ENEMY_X_RADIUS)?),
                    y: Wrapping(read(source::ENEMY_Y_RADIUS)?),
                },
            })
        } else {
            None
        })
    }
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
        MotionRefusal::OutsideInsidePoint(_) => "Inside",
    };
    format!("blocks: {place}({}, {})", cell.x, cell.y)
}

pub(crate) fn level_world(
    wram: &[u8],
    content: &Content,
    enemies: Vec<types::Hitbox>,
) -> Result<MovementWorld, Outcome> {
    let MovementEntry { cells, room } = level_cells(wram, content)?;
    MovementWorld::new(cells, room, enemies)
        .map_err(|_| data_failure(None, "admitted movement world relation"))
}

struct MovementEntry {
    cells: tilemap::RoomCells,
    room: tilemap::RoomContent,
}

fn level_cells(wram: &[u8], content: &Content) -> Result<MovementEntry, Outcome> {
    let width = word(wram, source::ROOM_WIDTH_IN_BLOCKS)?;
    let height = word(wram, source::ROOM_HEIGHT_IN_BLOCKS)?;
    if width > 255 {
        Err(unsupported("movement wrapped level addressing"))
    } else {
        sized_level_cells(wram, content, width, height)
    }
}

fn sized_level_cells(
    wram: &[u8],
    content: &Content,
    width: u16,
    height: u16,
) -> Result<MovementEntry, Outcome> {
    let level = level_blocks(wram, width, height)?;
    let room = import::room::decode(
        content.rom.lorom(),
        data::room::RoomKey::from_room_pointer(word(wram, source::ROOM_PTR)?),
    )
    .map_err(|_| data_failure(None, "room door content"))?;
    let shapes = game::content::loader::slope_shapes(&content.assets.rooms.slopes)
        .map_err(|_| data_failure(None, "slope shapes"))?;
    let cells = game::content::loader::cells(
        &level,
        width,
        room.area,
        game::content::loader::CellRules {
            reactions: &content.assets.rooms.reactions,
            shapes: &shapes,
        },
    )
    .map_err(|_| data_failure(None, "level cells"))?;
    Ok(MovementEntry {
        cells,
        room: door_exits(&room)?,
    })
}

fn level_blocks(wram: &[u8], width: u16, height: u16) -> Result<Vec<data::level::Block>, Outcome> {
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
    let (chunks, _) = words.as_chunks::<2>();
    Ok(chunks
        .iter()
        .zip(bts)
        .map(|(&bytes, &attribute)| data::level::Block::new(u16::from_le_bytes(bytes), attribute))
        .collect())
}

fn door_exits(room: &import::room::Room) -> Result<tilemap::RoomContent, Outcome> {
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
        })
        .collect();
    game::content::loader::exits(doors).map_err(|_| data_failure(None, "room door content"))
}

pub(crate) struct Expected {
    pub cache: crate::cache::Cache,
    pub selection: super::index::Expectations,
    pub witness: Option<super::recorded::Witness>,
}

impl Expected {
    const fn is_output_cut(&self, cut: u64) -> bool {
        !matches!(self.selection.output_cut, Some(at) if at != cut)
    }

    pub(crate) fn read(&mut self, cut: u64) -> Result<super::readers::ExpectedCut, Outcome> {
        let record = super::readers::record(&mut self.cache, cut)?;
        let wram = &record.wram;
        let semantics = expected(wram, &self.selection.fields)?;
        let mut fields = semantics.clone();
        if self.is_output_cut(cut) {
            fields.extend(self.outputs(wram)?);
        }
        Ok(super::readers::ExpectedCut {
            fields,
            semantic_count: semantics.len(),
            semantics,
            output_count: if self.is_output_cut(cut) {
                self.selection.outputs.len()
            } else {
                0
            },
            replies: 0,
        })
    }

    fn outputs(&self, wram: &[u8]) -> Result<Vec<Observation>, Outcome> {
        match &self.witness {
            Some(super::recorded::Witness::WallCells { wall, reached, .. }) => self
                .selection
                .outputs
                .iter()
                .map(|output| wall_output(wram, output, *wall, reached))
                .collect::<Result<Vec<Vec<Observation>>, Outcome>>()
                .map(|parts| parts.concat()),
            _ => expected(wram, &self.selection.outputs),
        }
    }
}

fn wall_output(
    wram: &[u8],
    output: &str,
    wall: player::movement::WallTest,
    reached: &[types::Touch],
) -> Result<Vec<Observation>, Outcome> {
    match output {
        WALL_TEST => Ok(Vec::from([self::wall(wall)?])),
        REACHED => Ok(Vec::from([self::reached(reached)?])),
        _ => expected(wram, std::slice::from_ref(&output)),
    }
}

pub(crate) fn expected(
    wram: &[u8],
    selected: &[impl AsRef<str>],
) -> Result<Vec<Observation>, Outcome> {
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

    let fixed_at = |whole, fraction| Ok(fixed_observation(field, fixed(wram, whole, fraction)?));
    let travel = |direction: Direction| {
        Ok(fixed_observation(
            field,
            travel_distance(travels[direction]),
        ))
    };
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
        "movement.landing.pose" | "movement.pose" => pose_field(wram, field),
        "movement.drawn-jump-held" => jump_part(jump_held(wram)?),
        LANDING_FLOOR => landing_floor(recorded_floor(wram)?),
        _ => Err(data_failure(None, "movement observation scope")),
    }
}

fn fixed_observation(field: &str, Wrapping(raw): Fixed) -> Observation {
    Observation::quantity(field, i64::from(raw))
}

const fn travel_distance(
    player::movement::TravelDistance(distance): player::movement::TravelDistance,
) -> Fixed {
    distance
}

fn pose_field(wram: &[u8], field: &str) -> Result<Observation, Outcome> {
    let raw = PoseId(word(wram, source::SAMUS_POSE)?);
    let pose = map::key_of(raw).ok_or_else(|| unsupported("movement pose observation"))?;
    pose_observation(field, pose)
}

fn recorded_floor(wram: &[u8]) -> Result<Option<FloorResponseKind>, Outcome> {
    let response = crate::source::WramWord {
        name: "landing floor result",
        offset: 0x0a2e,
    };
    Ok(match word(wram, response)? {
        5 => Some(FloorResponseKind::UprightTouchdown),
        _ => None,
    })
}

pub(crate) fn landing_pose(pose: Pose) -> Result<Observation, Outcome> {
    pose_observation("movement.landing.pose", pose)
}

pub(crate) fn landing_floor(response: Option<FloorResponseKind>) -> Result<Observation, Outcome> {
    let touchdown = response.filter(|&kind| kind == FloorResponseKind::UprightTouchdown);
    Observation::encoded(LANDING_FLOOR, &touchdown)
}

pub(crate) fn jump_part(held: JumpHeld) -> Result<Observation, Outcome> {
    Observation::encoded("movement.drawn-jump-held", &held)
}

pub(crate) fn movement_pose(pose: Pose) -> Result<Observation, Outcome> {
    pose_observation("movement.pose", pose)
}

pub(crate) fn pose_observation(field: &str, pose: Pose) -> Result<Observation, Outcome> {
    Observation::encoded(field, &pose)
}

pub(crate) fn wall(result: player::movement::WallTest) -> Result<Observation, Outcome> {
    Observation::encoded(WALL_TEST, &result)
}

pub(crate) fn reached(cells: &[types::Touch]) -> Result<Observation, Outcome> {
    Observation::encoded(REACHED, cells)
}

#[cfg(test)]
mod tests;
