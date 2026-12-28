use super::super::background::{BackgroundPixel, HEIGHT, TiledLayer, WIDTH};
use super::{ComparedField, Fields, Lane, Outcome, RoomVideo};
use crate::replay::played::cinematic::{art::AffineSample, lit};
use crate::replay::sprites::{SpriteInk, SpritePicture, SpriteTile, oam_bytes, read_tile};
use crate::replay::{compare::encode, data_failure, shaft_entry::small_tiled_room};
use data::assets::art::{BackgroundPriority, TILE_SIDE};
use game::state::video::{
    BgMode, CgramWord, Layer, Mode7Select, OAM_SPRITES, ObjectSelect, Registers, Video,
};
use oracle_record::FrameRecord;
use render::budget::SlotsUsed;
use std::collections::BTreeMap;

const SHAFT_HUD_LINES: usize = 31;
const AFFINE_SIDE: usize = 1024;
const ROOM_PLANE_MODE: usize = 0x07ec;
const OVERLAY_ART: core::ops::Range<usize> = 0x7000..0x7200;

#[derive(Clone, Copy)]
pub(super) enum ShaftSprite {
    Overlay,
    Effect,
}

pub(super) struct ShaftDraw {
    pub(super) field: &'static str,
    pub(super) lane: Lane,
    pub(super) kind: ShaftSprite,
    pub(super) slots: core::ops::Range<usize>,
}

#[derive(serde::Serialize)]
struct SpriteDrawing {
    placements: Vec<u8>,
    tiles: Vec<TilePicture>,
}

impl ShaftDraw {
    pub(super) fn compare(
        &self,
        room: &RoomVideo,
        frame: &super::super::Frame<'_>,
        fields: Fields<'_>,
    ) -> Result<(), Outcome> {
        let record = frame.current;
        let video = &room.video;
        let view = crate::ppu::registers(&record.ppu);
        let field = ComparedField {
            cut: frame.cut,
            field: self.field,
        };
        let produced_vram = video.memory.vram.as_slice();
        match self.lane {
            Lane::Published => {
                let native = Art {
                    vram: &record.vram,
                    cgram: record.cgram.as_ref(),
                };
                let colours = video.memory.cgram.map(|CgramWord(word)| word);
                let produced = Art {
                    vram: produced_vram,
                    cgram: &colours,
                };
                field.record_bytes(
                    self.drawing(SpritePicture::published(record.oam.as_ref(), &view), native)?,
                    self.drawing(
                        SpritePicture::published(&oam_bytes(&video.memory.oam), &view),
                        produced,
                    )?,
                    fields,
                )
            }
            Lane::Prepared => {
                let (palette, _) = crate::source::PALETTE_BUFFER
                    .read(&record.wram)
                    .map_err(|_| data_failure(Some(frame.cut), "shaft prepared colours"))?
                    .as_chunks::<2>();
                let native_shadow = palette
                    .iter()
                    .copied()
                    .map(u16::from_le_bytes)
                    .collect::<Vec<u16>>();
                let shadow = record
                    .wram
                    .get(crate::replay::ridley_warning_native::SHADOW_OAM)
                    .ok_or_else(|| data_failure(Some(frame.cut), "shaft prepared draw"))?;
                let SlotsUsed(produced_count) = video.batch.sprites;
                let native_count = prepared_sprite_count(record)?;
                let colours = video.batch.cgram.map(|CgramWord(word)| word);
                let native = Art {
                    vram: &record.vram,
                    cgram: native_shadow.as_slice(),
                };
                let produced = Art {
                    vram: produced_vram,
                    cgram: &colours,
                };
                field.record_bytes(
                    self.drawing(SpritePicture::prepared(shadow, native_count, &view), native)?,
                    self.drawing(
                        SpritePicture::prepared(
                            &oam_bytes(&video.batch.oam),
                            usize::from(produced_count),
                            &view,
                        ),
                        produced,
                    )?,
                    fields,
                )
            }
        }
    }

    fn drawing(
        &self,
        admission: Result<SpritePicture, Outcome>,
        art: Art<'_>,
    ) -> Result<Vec<u8>, Outcome> {
        let picture = admission?;
        let placements = picture.placements(self.slots.clone());
        let tiles = picture
            .tiles(self.slots.clone())
            .iter()
            .map(|tile| self.tile(tile, art))
            .collect::<Result<Vec<TilePicture>, Outcome>>()?;
        encode(self.field, &SpriteDrawing { placements, tiles })
    }

    fn tile(&self, tile: &SpriteTile, art: Art<'_>) -> Result<TilePicture, Outcome> {
        let address = tile.address;
        let palette = tile.palette_start();
        let content = if matches!(self.kind, ShaftSprite::Effect) || !OVERLAY_ART.contains(&address)
        {
            let [address_lo, address_hi, palette_lo, palette_hi] = tile.selection()?;
            TileContent::Borrowed {
                address: u16::from_le_bytes([address_lo, address_hi]),
                palette: u16::from_le_bytes([palette_lo, palette_hi]),
            }
        } else {
            let pattern = read_tile(art.vram, address)?;
            let pixels = tile
                .pixels(&pattern)
                .map(|index| ink(art.cgram, palette, index))
                .collect::<Result<Vec<Option<render::Colour>>, Outcome>>()?;
            TileContent::Painted(pixels)
        };
        Ok(TilePicture {
            coverage: tile.coverage(),
            content,
        })
    }
}

#[derive(serde::Serialize)]
struct TilePicture {
    coverage: [u8; 4],
    content: TileContent,
}

#[derive(serde::Serialize)]
enum TileContent {
    Borrowed { address: u16, palette: u16 },
    Painted(Vec<Option<render::Colour>>),
}

#[derive(Clone, Copy)]
struct Art<'a> {
    vram: &'a [u16],
    cgram: &'a [u16],
}

fn ink(palette: &[u16], row: usize, index: u8) -> Result<Option<render::Colour>, Outcome> {
    match index {
        0 => Ok(None),
        ink => palette_colour(palette, row.strict_add(usize::from(ink))).map(Some),
    }
}

fn palette_colour(palette: &[u16], slot: usize) -> Result<render::Colour, Outcome> {
    palette
        .get(slot)
        .and_then(|&rgb| render::Colour::new(rgb & 0x7fff))
        .ok_or_else(|| data_failure(None, "room art colour"))
}

fn prepared_sprite_count(record: &FrameRecord) -> Result<usize, Outcome> {
    let count = crate::source::WramWord {
        name: "prepared room draw cursor",
        offset: 0x0590,
    }
    .read(&record.wram)
    .map_err(|_| data_failure(Some(record.index), "prepared room draw cursor"))?;
    Ok(usize::from(count) / 4)
}

pub(super) fn compare_arrival_hud(
    video: &Video,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let view = crate::ppu::registers(&record.ppu);
    if lit(&view) && view.sub_screen.contains(Layer::Bg3) {
        compare_hud_glyphs(video, record, cut, &view)
    } else {
        Ok(())
    }
}

fn compare_hud_glyphs(
    video: &Video,
    record: &FrameRecord,
    cut: u64,
    view: &Registers,
) -> Result<(), Outcome> {
    let colours = video.memory.cgram.map(|CgramWord(word)| word);
    let native = Art {
        vram: &record.vram,
        cgram: &record.cgram,
    };
    let played = Art {
        vram: video.memory.vram.as_slice(),
        cgram: &colours,
    };
    let hud = TiledLayer::from_screen(view, 2)?;
    let actual = TiledLayer::at(&video.committed, 2, view.scroll[2])?;
    let shown = (1..=SHAFT_HUD_LINES).flat_map(|y| (0..WIDTH).map(move |x| [x, y]));
    for point in shown {
        let expected = hud
            .pixel(point, (native.vram, native.cgram))?
            .map(|pixel| pixel.colour);
        let displayed = actual
            .pixel(point, (played.vram, played.cgram))?
            .map(|pixel| pixel.colour);
        if expected != displayed {
            return Err(Outcome::Difference {
                cut,
                field: "room-video.arrival-hud-glyphs".into(),
            });
        }
    }
    Ok(())
}

pub(super) fn compare_shaft_backdrop(
    video: &Video,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let view = crate::ppu::registers(&record.ppu);
    let room_mode = record.wram.get(ROOM_PLANE_MODE).copied().map(BgMode);
    if matches!(room_mode, Some(mode) if mode.is_mode7()) && view.main_screen.contains(Layer::Bg1) {
        let origin =
            picture_origin(&view).ok_or_else(|| data_failure(Some(cut), "hall shaft view"))?;
        let colours = video.memory.cgram.map(|CgramWord(word)| word);
        let native = Art {
            vram: &record.vram,
            cgram: &record.cgram,
        };
        let played = Art {
            vram: video.memory.vram.as_slice(),
            cgram: &colours,
        };
        compare_affine_plane(native, played, origin, cut)
    } else {
        Ok(())
    }
}

fn picture_origin(view: &Registers) -> Option<[usize; 2]> {
    let [scroll, ..] = view.scroll;
    let Mode7Select(select) = view.mode7.select;
    if view.mode7.matrix != [256, 0, 0, 256] || select & 0x83 != 0 {
        None
    } else {
        Some([usize::from(scroll.x), usize::from(scroll.y)])
    }
}

fn compare_affine_plane(
    native: Art<'_>,
    produced: Art<'_>,
    [x0, y0]: [usize; 2],
    cut: u64,
) -> Result<(), Outcome> {
    let viewport = (SHAFT_HUD_LINES.saturating_add(1)..=HEIGHT).flat_map(|y| {
        (0..WIDTH).map(move |x| {
            [
                x0.strict_add(x) % AFFINE_SIDE,
                y0.strict_add(y) % AFFINE_SIDE,
            ]
        })
    });
    for point in viewport {
        if texel(native, point)? != texel(produced, point)? {
            return Err(Outcome::Difference {
                cut,
                field: "room-video.shaft-affine-art".into(),
            });
        }
    }
    Ok(())
}

fn texel(art: Art<'_>, [x, y]: [usize; 2]) -> Result<Option<render::Colour>, Outcome> {
    let bad = || data_failure(None, "shaft affine art");
    let sample = AffineSample::fetch(art.vram, AFFINE_SIDE / TILE_SIDE, [x, y]).ok_or_else(bad)?;
    ink(art.cgram, 0, sample.index)
}

#[cfg(test)]
fn texel_address(art: &[u16], [x, y]: [usize; 2]) -> Option<usize> {
    let width = AFFINE_SIDE / TILE_SIDE;
    let entry = (y / TILE_SIDE).strict_mul(width).strict_add(x / TILE_SIDE);
    let tile = usize::from(art.get(entry)?.to_le_bytes()[0]);
    let row = tile.strict_mul(TILE_SIDE).strict_add(y % TILE_SIDE);
    Some(row.strict_mul(TILE_SIDE).strict_add(x % TILE_SIDE))
}

#[derive(Clone, Copy)]
pub(super) enum BorrowedArt {
    Arrival(ObjectSelect),
    RidleyDoorway,
}

impl BorrowedArt {
    const fn carried_objects(self) -> Option<ObjectSelect> {
        match self {
            Self::Arrival(carried) => Some(carried),
            Self::RidleyDoorway => None,
        }
    }

    const fn field(&self, address: usize) -> Option<&str> {
        match self {
            Self::Arrival(_) => match address {
                0x6300..=0x637f => Some("room-video.arrival-beam-art"),
                0x6c00..=0x6fff | 0x7200..=0x7fff => Some("room-video.arrival-enemy-art"),
                0x7000..=0x71ff => Some("room-video.arrival-overlay-art"),
                _ => None,
            },
            Self::RidleyDoorway => match address {
                0x6d00..=0x7fff => Some("room-video.ridley-doorway-art"),
                _ => None,
            },
        }
    }
}

pub(super) fn compare_borrowed_draw_art(
    video: &Video,
    record: &FrameRecord,
    cut: u64,
    art: BorrowedArt,
) -> Result<(), Outcome> {
    let view = crate::ppu::registers(&record.ppu);
    if lit(&view) && view.main_screen.contains(Layer::Objects) {
        let draws = SpritePicture::published(&record.oam, &view)?;
        let banked = if small_tiled_room(view.mode) {
            art.carried_objects()
        } else {
            None
        };
        let native = NativeDraw {
            record,
            view: &view,
            draws: &draws,
        };
        match banked {
            Some(carried) => compare_banked_art(native, video, carried, cut),
            None => compare_borrowed_tiles(native, video, art, cut),
        }
    } else {
        Ok(())
    }
}

fn compare_borrowed_tiles(
    NativeDraw { record, draws, .. }: NativeDraw<'_>,
    video: &Video,
    art: BorrowedArt,
    cut: u64,
) -> Result<(), Outcome> {
    for tile in draws.tiles(0..OAM_SPRITES) {
        let Some(field) = art.field(tile.address) else {
            continue;
        };
        let native = read_tile(&record.vram, tile.address)?;
        let produced = read_tile(video.memory.vram.as_slice(), tile.address)?;
        if !tile.pixels(&native).eq(tile.pixels(&produced)) {
            return Err(Outcome::Difference {
                cut,
                field: field.into(),
            });
        }
    }
    Ok(())
}

#[derive(Default)]
struct ComparedInk {
    native: Option<SpriteInk>,
    played: Option<SpriteInk>,
}

struct NativeDraw<'a> {
    record: &'a FrameRecord,
    view: &'a Registers,
    draws: &'a SpritePicture,
}

fn compare_banked_art(
    NativeDraw {
        record,
        view,
        draws,
    }: NativeDraw<'_>,
    video: &Video,
    banks: ObjectSelect,
    cut: u64,
) -> Result<(), Outcome> {
    let art = BorrowedArt::Arrival(banks);
    let mut shown = BTreeMap::<_, ComparedInk>::new();
    for ink in draws.ink(&record.vram)? {
        shown.entry([ink.x, ink.y]).or_default().native = Some(ink);
    }
    let produced = draws.ink_from(banks, |native, actual| {
        if art.field(native).is_some() {
            read_tile(video.memory.vram.as_slice(), actual)
        } else {
            read_tile(&record.vram, native)
        }
    })?;
    for ink in produced {
        shown.entry([ink.x, ink.y]).or_default().played = Some(ink);
    }
    let plane = |index, layer| {
        if view.main_screen.contains(layer) {
            TiledLayer::from_screen(view, index).map(Some)
        } else {
            Ok(None)
        }
    };
    let front = plane(0, Layer::Bg1)?;
    let back = plane(1, Layer::Bg2)?;
    for ([x, y], ComparedInk { native, played }) in shown {
        let Some(field) = native
            .as_ref()
            .and_then(|ink| art.field(ink.address))
            .or_else(|| played.as_ref().and_then(|ink| art.field(ink.address)))
        else {
            continue;
        };
        let point = [usize::from(x), usize::from(y).strict_add(1)];
        let sample = |layer: Option<TiledLayer>| {
            layer
                .map(|tiled| tiled.pixel(point, (&record.vram, &record.cgram)))
                .transpose()
                .map(Option::flatten)
        };
        let background = BackgroundSamples {
            front: sample(front)?,
            back: sample(back)?,
        }
        .visible();
        let colour = |ink| tiled_object_colour(&record.cgram, background, ink);
        if colour(native)? != colour(played)? {
            return Err(Outcome::Difference {
                cut,
                field: field.into(),
            });
        }
    }
    Ok(())
}

struct BackgroundSamples {
    front: Option<BackgroundPixel>,
    back: Option<BackgroundPixel>,
}

impl BackgroundSamples {
    const fn visible(self) -> Option<BackgroundPixel> {
        match self {
            Self { front: None, back }
            | Self {
                front:
                    Some(BackgroundPixel {
                        priority: BackgroundPriority::Behind,
                        ..
                    }),
                back:
                    back @ Some(BackgroundPixel {
                        priority: BackgroundPriority::Front,
                        ..
                    }),
            } => back,
            Self { front, .. } => front,
        }
    }
}

#[derive(Clone, Copy)]
enum ObjectOrder {
    BehindBackgrounds,
    AheadOfLowTiles,
    AheadOfBackgrounds,
}

impl ObjectOrder {
    const fn from_ink(ink: SpriteInk) -> Self {
        match ink.priority {
            3 => Self::AheadOfBackgrounds,
            2 => Self::AheadOfLowTiles,
            _ => Self::BehindBackgrounds,
        }
    }
}

fn tiled_object_colour(
    palette: &[u16],
    background: Option<BackgroundPixel>,
    object: Option<SpriteInk>,
) -> Result<render::Colour, Outcome> {
    match (object, background) {
        (None, None) => palette_colour(palette, 0),
        (None, Some(tile)) => Ok(tile.colour),
        (Some(sprite), None) => palette_colour(palette, sprite.slot),
        (Some(sprite), Some(tile)) => match (ObjectOrder::from_ink(sprite), tile.priority) {
            (ObjectOrder::AheadOfBackgrounds, _)
            | (ObjectOrder::AheadOfLowTiles, BackgroundPriority::Behind) => {
                palette_colour(palette, sprite.slot)
            }
            (ObjectOrder::AheadOfLowTiles | ObjectOrder::BehindBackgrounds, _) => Ok(tile.colour),
        },
    }
}

#[cfg(test)]
mod controls;
