mod body;
pub mod clips;
pub mod dust;
mod elevator;
pub mod rom_tables;

use core::num::Wrapping;
use data::assets::samus::body::StandingStripId;
use data::dma::RomWords;
use std::collections::BTreeMap;
use std::collections::HashMap;

use self::rom_tables::POSE_COUNT;
use crate::art::{Depth, sheet};
use crate::reader::{Refused, Why};
use crate::rom::Lorom;
use crate::samus::rom_tables::records::animation::{AnimationDelays, AnimationFrame};
use crate::samus::rom_tables::records::spritemap::{Half, PositionOffsets, SamusSpritemaps};
use crate::samus::rom_tables::records::tiles::{SamusTiles, TileDefinition, TileDefinitionId};
use crate::samus::rom_tables::records::{MovementType, PoseDefinition, Poses, Shot};
use data::assets::samus::body::{Body, Standing};
use data::assets::samus::map;
use data::assets::samus::{
    Chest, ChestLayer, Frame, FrameTiles, PoseArt, PoseContent, SamusAssets, SpriteId, SpriteSheet,
    TileStrip, TileUpload, Unkeyed,
};
use data::dma::Graphics;
use data::pose::PoseId;
use data::spritemap::{SpriteAttributes, Spritemap};

#[derive(Debug)]
pub struct Tables {
    pub poses: Poses,
    pub delays: AnimationDelays,
    pub spritemaps: SamusSpritemaps,
    pub tiles: SamusTiles,
    pub graphics: Graphics,
}

const CHEST: Chest = Chest {
    left: 7,
    up: 17,
    attributes: SpriteAttributes::from_word(0x3821),
};

const FACING_SCREEN_PRIMARY: u16 = 0x00;
const FACING_SCREEN_SECONDARY: u16 = 0x9B;
const FIRST_LANDING: u16 = 0xA4;
const FIRST_TRANSITION: u16 = 0x35;

pub fn import(rom: Lorom<'_>) -> Result<SamusAssets, Refused> {
    from_tables(&read_tables(rom)?)
}

pub(crate) struct ImportedArt {
    pub body: Body,
    pub standing: Standing,
    pub clips: clips::Clips,
    pub standing_sources: BTreeMap<StandingStripId, RomWords>,
}

pub(crate) fn pose_content(poses: &Poses) -> Result<Vec<PoseContent>, Refused> {
    map::MAP
        .iter()
        .map(|entry| entry_content(poses, entry))
        .collect()
}

fn entry_content(poses: &Poses, entry: &map::Entry) -> Result<PoseContent, Refused> {
    let definition = poses
        .get(entry.id)
        .ok_or_else(|| Refused::new("selectable pose content", Why::Unknown))?;
    Ok(PoseContent {
        pose: entry.key,
        radius: types::Radius {
            x: Wrapping(5),
            y: Wrapping(u16::from(definition.y_radius)),
        },
        cannon_heading: match definition.shot {
            Shot::Fires(direction) => Some(direction),
            Shot::Withheld(_) => None,
        },
    })
}

struct StandingArt {
    standing: Standing,
    sources: BTreeMap<StandingStripId, RomWords>,
}

struct ProjectedClips {
    clips: data::assets::samus::body::Clips,
    positions: clips::Clips,
}

pub(crate) fn art_from_tables(
    tables: &Tables,
    paces: &rom_tables::records::animation::RunPaces,
) -> Result<ImportedArt, Refused> {
    let raw = from_tables(tables)?;
    let StandingArt {
        standing,
        sources: standing_sources,
    } = elevator::from_tables(tables, &raw)?;
    let ProjectedClips { clips, positions } = clips::project(tables, paces, &raw)?;
    Ok(ImportedArt {
        body: Body {
            clips: clips.into(),
            uploads: raw.sheet.uploads.into(),
        },
        standing,
        clips: positions,
        standing_sources,
    })
}

pub fn read_tables(rom: Lorom<'_>) -> Result<Tables, Refused> {
    let poses = rom_tables::poses(rom)?;
    let delays = rom_tables::animation::delays(rom, &poses)?;
    let spritemaps = rom_tables::spritemaps::load(rom)?;
    let tiles = rom_tables::tiles::load(rom, &delays, &poses)?;
    let graphics = rom_tables::tiles::graphics(rom, rom_tables::tiles::GRAPHICS_BANKS)?;
    Ok(Tables {
        poses,
        delays,
        spritemaps,
        tiles,
        graphics,
    })
}

pub fn from_tables(tables: &Tables) -> Result<SamusAssets, Refused> {
    let mut pools = Pools::default();
    let uploads = checked_uploads(tables)?;
    let clips = map::MAP
        .iter()
        .map(|entry| pose_art(tables, entry, &mut pools))
        .collect::<Result<Vec<PoseArt>, Refused>>()?;
    let unkeyed = (0..POSE_COUNT)
        .map(PoseId)
        .filter(|&id| is_unkeyed(tables, id))
        .map(|id| frames(tables, id, &mut pools).map(|frames| Unkeyed { id, frames }))
        .collect::<Result<Vec<Unkeyed>, Refused>>()?;
    SamusAssets::new(
        SpriteSheet {
            sprites: pools.sprites,
            uploads,
        },
        clips,
        unkeyed,
        CHEST,
    )
    .map_err(|fault| Refused::new(&fault.to_string(), Why::Layout))
}

fn pose_art(tables: &Tables, entry: &map::Entry, pools: &mut Pools) -> Result<PoseArt, Refused> {
    frames(tables, entry.id, pools).map(|frames| PoseArt {
        figure: entry.figure(),
        frames,
    })
}

fn is_unkeyed(tables: &Tables, id: PoseId) -> bool {
    map::key_of(id).is_none() && tables.poses.get(id).is_some() && tables.delays.of(id).is_some()
}

fn checked_uploads(tables: &Tables) -> Result<Vec<TileUpload>, Refused> {
    tables
        .tiles
        .definitions()
        .iter()
        .enumerate()
        .map(|(index, &definition)| checked_upload(tables, index, definition))
        .collect()
}

fn checked_upload(
    tables: &Tables,
    index: usize,
    definition: TileDefinition,
) -> Result<TileUpload, Refused> {
    upload(&tables.graphics, definition)
        .map_err(|why| Refused::new(&format!("Samus tile upload {index}"), why))
}

#[derive(Default)]
struct Pools {
    sprites: Vec<Spritemap>,
    sprite_ids: HashMap<Spritemap, SpriteId>,
}

impl Pools {
    fn sprite(&mut self, map: &Spritemap) -> Result<SpriteId, Why> {
        match self.sprite_ids.get(map) {
            Some(&id) => Ok(id),
            None => {
                let id = SpriteId(u16::try_from(self.sprites.len()).map_err(|_| Why::Range)?);
                self.sprites.push(map.clone());
                let _ = self.sprite_ids.insert(map.clone(), id);
                Ok(id)
            }
        }
    }
}

fn upload(graphics: &Graphics, definition: TileDefinition) -> Result<TileUpload, Why> {
    let strip = |source, count| {
        let bytes = graphics.bytes(source, count).ok_or(Why::Outside)?;
        sheet(bytes, Depth::Four)
            .and_then(TileStrip::new)
            .ok_or(Why::Layout)
    };
    let first = match definition.first {
        0 => 0x1_0000,
        size => usize::from(size),
    };
    let first_strip = strip(definition.source, first)?;
    let second = match definition.second {
        0 => None,
        count => Some(strip(definition.second_source(), usize::from(count))?),
    };
    Ok(TileUpload {
        first: first_strip,
        second,
    })
}

fn frames(tables: &Tables, id: PoseId, pools: &mut Pools) -> Result<Vec<Frame>, Refused> {
    let definition = tables
        .poses
        .get(id)
        .ok_or_else(|| pose_fault(id, "definition or delays", Why::Unknown))?;
    let list = tables
        .delays
        .of(id)
        .ok_or_else(|| pose_fault(id, "definition or delays", Why::Unknown))?;
    (0..list.len())
        .map(|index| pose_frame(tables, definition, PoseFrame::new(id, index)?, pools))
        .collect()
}

#[derive(Clone, Copy)]
struct PoseFrame {
    id: PoseId,
    frame: AnimationFrame,
}

impl PoseFrame {
    fn new(id: PoseId, index: usize) -> Result<Self, Refused> {
        let frame = u16::try_from(index)
            .map(AnimationFrame)
            .map_err(|_| pose_fault(id, "animation frame", Why::Range))?;
        Ok(Self { id, frame })
    }
}

fn pose_frame(
    tables: &Tables,
    definition: &PoseDefinition,
    at: PoseFrame,
    pools: &mut Pools,
) -> Result<Frame, Refused> {
    let PoseFrame { id, frame } = at;
    let top = frame_sprite(tables, pools, at, Half::Top)?;
    let lower = bottom_half(definition.movement, id, frame);
    let bottom = match lower {
        BottomHalf::Drawn | BottomHalf::WithChest => frame_sprite(tables, pools, at, Half::Bottom)?,
        BottomHalf::Hidden => None,
    };
    let tiles = tables.tiles.frame(id, frame).map(|uploads| FrameTiles {
        top: uploads.top.tiles(),
        bottom: uploads.bottom.map(TileDefinitionId::tiles),
    });
    Ok(Frame {
        top,
        bottom,
        chest: match lower {
            BottomHalf::WithChest => ChestLayer::Shown,
            BottomHalf::Drawn | BottomHalf::Hidden => ChestLayer::Hidden,
        },
        origin_y: origin_y(definition, id, frame, &tables.spritemaps.offsets),
        tiles,
    })
}

fn frame_sprite(
    tables: &Tables,
    pools: &mut Pools,
    at: PoseFrame,
    half: Half,
) -> Result<Option<SpriteId>, Refused> {
    let PoseFrame { id, frame } = at;
    tables
        .spritemaps
        .index(half, id, frame)
        .and_then(|index| tables.spritemaps.spritemap(index))
        .map(|map| pools.sprite(map))
        .transpose()
        .map_err(|why| pose_fault(id, "spritemap", why))
}

fn origin_y(
    definition: &PoseDefinition,
    pose: PoseId,
    frame: AnimationFrame,
    offsets: &PositionOffsets,
) -> i16 {
    let usual = i16::from(definition.y_offset).saturating_neg();
    source_y(definition.movement, pose, frame, offsets).unwrap_or(usual)
}

struct PoseFrameLayout {
    first_pose: PoseId,
    frames_per_pose: usize,
}

impl PoseFrameLayout {
    fn index(&self, PoseId(pose): PoseId, frame: AnimationFrame) -> Option<usize> {
        let PoseId(first) = self.first_pose;
        let relative_pose = usize::from(pose.checked_sub(first)?);
        relative_pose
            .checked_mul(self.frames_per_pose)?
            .checked_add(frame.index())
    }
}

const LANDING_LAYOUT: PoseFrameLayout = PoseFrameLayout {
    first_pose: PoseId(FIRST_LANDING),
    frames_per_pose: 4,
};

const TRANSITION_LAYOUT: PoseFrameLayout = PoseFrameLayout {
    first_pose: PoseId(FIRST_TRANSITION),
    frames_per_pose: 2,
};

const LAST_LANDING: u16 = FIRST_LANDING + 3;
const LAST_TRANSITION: u16 = FIRST_TRANSITION + 0xB;

fn source_y(
    movement: MovementType,
    pose: PoseId,
    source_frame: AnimationFrame,
    offsets: &PositionOffsets,
) -> Option<i16> {
    match (movement, pose.0, source_frame.signed()) {
        (MovementType::Standing, FACING_SCREEN_PRIMARY | FACING_SCREEN_SECONDARY, 2..) => Some(-1),
        (MovementType::Standing, FIRST_LANDING..=LAST_LANDING, _) => offsets
            .landing
            .get(LANDING_LAYOUT.index(pose, source_frame)?)
            .map(|&up| i16::from(up).saturating_neg()),
        (MovementType::CrouchingTransition, FIRST_TRANSITION..=LAST_TRANSITION, _) => offsets
            .transition
            .get(TRANSITION_LAYOUT.index(pose, source_frame)?)
            .copied()
            .map(i16::from),
        (MovementType::Shinespark, 0xE8 | 0xE9, _) => offsets
            .drained
            .get(source_frame.index())
            .copied()
            .map(i16::from),
        (MovementType::Shinespark, 0xEA | 0xEB, 5..) => Some(-3),
        (
            MovementType::Standing
            | MovementType::Running
            | MovementType::NormalJumping
            | MovementType::SpinJumping
            | MovementType::MorphBallRolling
            | MovementType::Crouching
            | MovementType::Falling
            | MovementType::Unused07
            | MovementType::MorphBallFalling
            | MovementType::Unused09
            | MovementType::Recoiling
            | MovementType::Unused0B
            | MovementType::Unused0C
            | MovementType::Unused0D
            | MovementType::GroundTurning
            | MovementType::CrouchingTransition
            | MovementType::Moonwalking
            | MovementType::SpringBallRolling
            | MovementType::SpringBallAirborne
            | MovementType::SpringBallFalling
            | MovementType::WallJumping
            | MovementType::RanIntoWall
            | MovementType::Grappling
            | MovementType::TurningAroundJumping
            | MovementType::TurningAroundFalling
            | MovementType::DamageBoost
            | MovementType::GrabbedByDraygon
            | MovementType::Shinespark,
            _,
            _,
        ) => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BottomHalf {
    Drawn,
    WithChest,
    Hidden,
}

const fn bottom_half(
    movement: MovementType,
    PoseId(pose): PoseId,
    frame: AnimationFrame,
) -> BottomHalf {
    match (movement, pose, frame.signed()) {
        (MovementType::Standing, FACING_SCREEN_PRIMARY, _) => BottomHalf::WithChest,
        (
            MovementType::Standing
            | MovementType::Running
            | MovementType::NormalJumping
            | MovementType::Crouching
            | MovementType::Falling
            | MovementType::Unused0B
            | MovementType::Unused0C
            | MovementType::GroundTurning
            | MovementType::Moonwalking
            | MovementType::RanIntoWall
            | MovementType::Grappling
            | MovementType::TurningAroundJumping
            | MovementType::TurningAroundFalling
            | MovementType::GrabbedByDraygon,
            _,
            _,
        )
        | (MovementType::SpinJumping, 0x81 | 0x82 | 0x1B | 0x1C, _)
        | (MovementType::SpinJumping, _, 0 | 11..)
        | (MovementType::Recoiling, ..0xD7 | 0xD9.., _)
        | (MovementType::Recoiling, _, 3..)
        | (MovementType::Unused0D, ..0x65 | 0x67.., _)
        | (MovementType::Unused0D, _, ..1)
        | (MovementType::CrouchingTransition, 0x35 | 0x36 | 0x3B | 0x3C | 0xF1.., _)
        | (MovementType::CrouchingTransition, 0xDB..=0xDC, 0)
        | (MovementType::CrouchingTransition, 0xDD..=0xF0, 2)
        | (MovementType::WallJumping, _, ..3 | 13..)
        | (MovementType::DamageBoost, _, ..2 | 9..)
        | (MovementType::Shinespark, ..0xCB | 0xCD..0xE8 | 0xEA.., _)
        | (MovementType::Shinespark, 0xE8 | 0xE9, 2..) => BottomHalf::Drawn,
        (
            MovementType::MorphBallRolling
            | MovementType::Unused07
            | MovementType::MorphBallFalling
            | MovementType::Unused09
            | MovementType::SpringBallRolling
            | MovementType::SpringBallAirborne
            | MovementType::SpringBallFalling
            | MovementType::SpinJumping
            | MovementType::Recoiling
            | MovementType::Unused0D
            | MovementType::CrouchingTransition
            | MovementType::WallJumping
            | MovementType::DamageBoost
            | MovementType::Shinespark,
            _,
            _,
        ) => BottomHalf::Hidden,
    }
}

pub mod palettes;

#[cfg(test)]
mod tests;

fn pose_fault(id: PoseId, record: &str, why: Why) -> Refused {
    Refused::new(&format!("Samus pose {} {record}", id.0), why)
}
