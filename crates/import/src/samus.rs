mod body;
pub mod clips;
pub mod dust;
mod elevator;
pub mod rom_tables;

use core::num::Wrapping;
use std::collections::HashMap;

use self::rom_tables::POSE_COUNT;
use crate::art::{Depth, sheet};
use crate::reader::{Refused, Why};
use crate::rom::Lorom;
use crate::samus::rom_tables::records::animation::{AnimationDelays, AnimationFrame};
use crate::samus::rom_tables::records::spritemap::{Half, PositionOffsets, SamusSpritemaps};
use crate::samus::rom_tables::records::tiles::{SamusTiles, TileDefinition};
use crate::samus::rom_tables::records::{MovementType, PoseDefinition, Poses, Shot};
use data::assets::samus::body::{Body, Standing};
use data::assets::samus::map;
use data::assets::samus::{
    Chest, ChestLayer, Frame, FrameTiles, PoseArt, PoseContent, SamusAssets, SpriteId, SpriteSheet,
    TileStrip, TileUpload, TilesId, Unkeyed,
};
use data::dma::{Graphics, StandingStripSources};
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

const FACING_SCREEN: [u16; 2] = [0x00, 0x9B];
const FIRST_LANDING: u16 = 0xA4;
const FIRST_TRANSITION: u16 = 0x35;

pub fn import(rom: Lorom<'_>) -> Result<SamusAssets, Refused> {
    from_tables(&read_tables(rom)?)
}

pub(crate) struct ImportedArt {
    pub body: Body,
    pub standing: Standing,
    pub clips: clips::Clips,
    pub standing_sources: StandingStripSources,
}

pub(crate) fn pose_content(poses: &Poses) -> Result<Vec<PoseContent>, Refused> {
    map::MAP
        .iter()
        .map(|entry| {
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
        })
        .collect()
}

pub(crate) fn art_from_tables(
    tables: &Tables,
    paces: &rom_tables::records::animation::RunPaces,
) -> Result<ImportedArt, Refused> {
    let raw = from_tables(tables)?;
    let (standing, standing_sources) = elevator::from_tables(tables, &raw)?;
    let (clips, positions) = clips::project(tables, paces, &raw)?;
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
    let (tiles, graphics) = tile_uploads_from_tables(rom, &poses, &delays)?;
    Ok(Tables {
        poses,
        delays,
        spritemaps,
        tiles,
        graphics,
    })
}

fn tile_uploads_from_tables(
    rom: Lorom<'_>,
    poses: &Poses,
    delays: &AnimationDelays,
) -> Result<(SamusTiles, Graphics), Refused> {
    let tiles = rom_tables::tiles::load(rom, delays, poses)?;
    let graphics = rom_tables::tiles::graphics(rom, rom_tables::tiles::GRAPHICS_BANKS)?;
    Ok((tiles, graphics))
}

pub fn from_tables(tables: &Tables) -> Result<SamusAssets, Refused> {
    let mut pools = Pools::default();
    let uploads = tables
        .tiles
        .definitions()
        .iter()
        .enumerate()
        .map(|(index, definition)| {
            upload(&tables.graphics, *definition)
                .map_err(|why| Refused::new(&format!("Samus tile upload {index}"), why))
        })
        .collect::<Result<_, _>>()?;
    let clips = map::MAP
        .iter()
        .map(|entry| {
            let frames = frames(tables, entry.id, &mut pools)?;
            Ok(PoseArt {
                figure: entry.figure(),
                frames,
            })
        })
        .collect::<Result<Vec<PoseArt>, Refused>>()?;
    let unkeyed = (0..POSE_COUNT)
        .map(PoseId)
        .filter(|&id| {
            map::key_of(id).is_none()
                && tables.poses.get(id).is_some()
                && tables.delays.of(id).is_some()
        })
        .map(|id| {
            Ok(Unkeyed {
                id,
                frames: frames(tables, id, &mut pools)?,
            })
        })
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
    .map_err(|fault| Refused::new(fault, Why::Layout))
}

#[derive(Default)]
struct Pools {
    sprites: Vec<Spritemap>,
    sprite_ids: HashMap<Spritemap, SpriteId>,
}

impl Pools {
    fn sprite(&mut self, map: &Spritemap) -> Result<SpriteId, Why> {
        if let Some(&id) = self.sprite_ids.get(map) {
            return Ok(id);
        }
        let id = SpriteId(u16::try_from(self.sprites.len()).map_err(|_| Why::Range)?);
        self.sprites.push(map.clone());
        let _ = self.sprite_ids.insert(map.clone(), id);
        Ok(id)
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
        .map(|at| {
            let frame = AnimationFrame(
                u16::try_from(at).map_err(|_| pose_fault(id, "animation frame", Why::Range))?,
            );
            let mut sprite = |half| {
                tables
                    .spritemaps
                    .index(half, id, frame)
                    .and_then(|index| tables.spritemaps.spritemap(index))
                    .map(|map| pools.sprite(map))
                    .transpose()
                    .map_err(|why| pose_fault(id, "spritemap", why))
            };
            let top = sprite(Half::Top)?;
            let lower = bottom_half(definition.movement, id, frame);
            let bottom = match lower {
                BottomHalf::Drawn | BottomHalf::WithChest => sprite(Half::Bottom)?,
                BottomHalf::Hidden => None,
            };
            let tiles = tables.tiles.frame(id, frame).map(|uploads| FrameTiles {
                top: TilesId(uploads.top.0),
                bottom: uploads.bottom.map(|bottom_id| TilesId(bottom_id.0)),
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
        })
        .collect()
}

const fn signed(frame: AnimationFrame) -> i16 {
    i16::from_le_bytes(frame.0.to_le_bytes())
}

fn origin_y(
    definition: &PoseDefinition,
    pose: PoseId,
    frame: AnimationFrame,
    offsets: &PositionOffsets,
) -> i16 {
    let usual = i16::from(definition.y_offset).wrapping_neg();
    source_y(definition.movement, pose, frame, offsets).unwrap_or(usual)
}

fn source_y(
    movement: MovementType,
    pose: PoseId,
    frame: AnimationFrame,
    offsets: &PositionOffsets,
) -> Option<i16> {
    let at = usize::from(frame.0);
    match movement {
        MovementType::Standing if FACING_SCREEN.contains(&pose.0) && signed(frame) >= 2 => Some(-1),
        MovementType::Standing if (FIRST_LANDING..FIRST_LANDING + 4).contains(&pose.0) => {
            let row = usize::from(pose.0.wrapping_sub(FIRST_LANDING)) * 4;
            offsets
                .landing
                .get(row.wrapping_add(at))
                .map(|&up| i16::from(up).wrapping_neg())
        }
        MovementType::CrouchingTransition
            if (FIRST_TRANSITION..=FIRST_TRANSITION + 0xB).contains(&pose.0) =>
        {
            let row = usize::from(pose.0.wrapping_sub(FIRST_TRANSITION)) * 2;
            offsets
                .transition
                .get(row.wrapping_add(at))
                .copied()
                .map(i16::from)
        }
        MovementType::Shinespark if matches!(pose.0, 0xE8 | 0xE9) => {
            offsets.drained.get(at).copied().map(i16::from)
        }
        MovementType::Shinespark if matches!(pose.0, 0xEA | 0xEB) && signed(frame) >= 5 => Some(-3),
        MovementType::Standing
        | MovementType::Running
        | MovementType::NormalJumping
        | MovementType::SpinJumping
        | MovementType::MorphBallOnGround
        | MovementType::Crouching
        | MovementType::Falling
        | MovementType::Unused07
        | MovementType::MorphBallFalling
        | MovementType::Unused09
        | MovementType::KnockbackOrCrystalFlashEnding
        | MovementType::Unused0B
        | MovementType::Unused0C
        | MovementType::Unused0D
        | MovementType::TurningAroundOnGround
        | MovementType::CrouchingTransition
        | MovementType::Moonwalking
        | MovementType::SpringBallOnGround
        | MovementType::SpringBallInAir
        | MovementType::SpringBallFalling
        | MovementType::WallJumping
        | MovementType::RanIntoWall
        | MovementType::Grappling
        | MovementType::TurningAroundJumping
        | MovementType::TurningAroundFalling
        | MovementType::DamageBoost
        | MovementType::GrabbedByDraygon
        | MovementType::Shinespark => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BottomHalf {
    Drawn,
    WithChest,
    Hidden,
}

fn bottom_half(movement: MovementType, pose: PoseId, frame: AnimationFrame) -> BottomHalf {
    let frame_number = signed(frame);
    match movement {
        MovementType::Standing if pose.0 == FACING_SCREEN[0] => BottomHalf::WithChest,
        MovementType::Standing
        | MovementType::Running
        | MovementType::NormalJumping
        | MovementType::Crouching
        | MovementType::Falling
        | MovementType::Unused0B
        | MovementType::Unused0C
        | MovementType::TurningAroundOnGround
        | MovementType::Moonwalking
        | MovementType::RanIntoWall
        | MovementType::Grappling
        | MovementType::TurningAroundJumping
        | MovementType::TurningAroundFalling
        | MovementType::GrabbedByDraygon => BottomHalf::Drawn,
        MovementType::SpinJumping
            if matches!(pose.0, 0x81 | 0x82 | 0x1B | 0x1C)
                || frame_number == 0
                || frame_number >= 11 =>
        {
            BottomHalf::Drawn
        }
        MovementType::KnockbackOrCrystalFlashEnding
            if !matches!(pose.0, 0xD7 | 0xD8) || frame_number >= 3 =>
        {
            BottomHalf::Drawn
        }
        MovementType::Unused0D if !matches!(pose.0, 0x65 | 0x66) || frame_number < 1 => {
            BottomHalf::Drawn
        }
        MovementType::CrouchingTransition if pose.0 >= 0xF1 => BottomHalf::Drawn,
        MovementType::CrouchingTransition if pose.0 >= 0xDB => {
            if frame_number == if pose.0 < 0xDD { 0 } else { 2 } {
                BottomHalf::Drawn
            } else {
                BottomHalf::Hidden
            }
        }
        MovementType::CrouchingTransition if matches!(pose.0, 0x35 | 0x36 | 0x3B | 0x3C) => {
            BottomHalf::Drawn
        }
        MovementType::WallJumping if !(3..13).contains(&frame_number) => BottomHalf::Drawn,
        MovementType::DamageBoost if !(2..9).contains(&frame_number) => BottomHalf::Drawn,
        MovementType::Shinespark if pose.0 < 0xCF => {
            if matches!(pose.0, 0xCB | 0xCC) {
                BottomHalf::Hidden
            } else {
                BottomHalf::Drawn
            }
        }
        MovementType::Shinespark if !matches!(pose.0, 0xE8 | 0xE9) || frame_number >= 2 => {
            BottomHalf::Drawn
        }
        MovementType::MorphBallOnGround
        | MovementType::Unused07
        | MovementType::MorphBallFalling
        | MovementType::Unused09
        | MovementType::SpringBallOnGround
        | MovementType::SpringBallInAir
        | MovementType::SpringBallFalling
        | MovementType::SpinJumping
        | MovementType::KnockbackOrCrystalFlashEnding
        | MovementType::Unused0D
        | MovementType::CrouchingTransition
        | MovementType::WallJumping
        | MovementType::DamageBoost
        | MovementType::Shinespark => BottomHalf::Hidden,
    }
}

pub mod palettes;

#[cfg(test)]
mod tests;

fn pose_fault(id: PoseId, record: &str, why: Why) -> Refused {
    Refused::new(&format!("Samus pose {} {record}", id.0), why)
}
