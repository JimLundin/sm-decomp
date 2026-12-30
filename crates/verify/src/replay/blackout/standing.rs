use super::observe::{BODY_END, TIMER_END};
use super::{ExpectedCut, Outcome, data_failure, word};
use crate::replay::compare::Observation;
#[cfg(test)]
use crate::replay::compare::ObservationLanes;
use crate::replay::sprites::{
    SpritePicture, SpriteTile, TILE_WORDS, decode_tile, oam_bytes, read_tile,
};
use data::assets::art::{Tile, TileSheet};
use data::assets::samus::body::Standing;
use data::assets::samus::body::StandingStripId;
use data::assets::samus::map::key_of;
use data::dma::{GraphicsRef, RomWords};
use data::pose::PoseId;
use game::production::Production;
use game::production::blackout::{Output, StandingFrame};
use game::state::video::StandingStrips;
use import::rom::{Lorom, RomAddress};
use import::samus::clips::Clips;
use import::samus::rom_tables::records::animation::AnimationFrame;
use oracle_record::{Cut, FrameRecord, NmiKind};
use player::appearance::{ShaftView, Step};
use player::pose::Pose;
use std::collections::BTreeMap;
use types::Pair;

pub(crate) const RULE: &str = "samus-appearance/ElevatorStandingPicture";
const SEMANTIC_FIELDS: usize = 2;
const OUTPUT_FIELDS: usize = 6;

struct NativeStrips {
    upper: NativeHalf,
    lower: NativeHalf,
}

struct NativeHalf {
    first: Option<RomWords>,
    second: Option<RomWords>,
}

impl NativeStrips {
    const fn in_publication_order(&self) -> [Option<RomWords>; 4] {
        [
            self.upper.first,
            self.upper.second,
            self.lower.first,
            self.lower.second,
        ]
    }
}

const OTHER_SUITS: u16 = 0x21;
struct StripRegion {
    field: &'static str,
    base: usize,
}

enum StripSlot {
    UpperFirst,
    UpperSecond,
    LowerFirst,
    LowerSecond,
}

const STRIP_SLOTS: [StripSlot; 4] = [
    StripSlot::UpperFirst,
    StripSlot::UpperSecond,
    StripSlot::LowerFirst,
    StripSlot::LowerSecond,
];

impl StripSlot {
    const fn region(&self) -> StripRegion {
        match self {
            Self::UpperFirst => StripRegion {
                field: "upper-first",
                base: 0x6000,
            },
            Self::UpperSecond => StripRegion {
                field: "upper-second",
                base: 0x6100,
            },
            Self::LowerFirst => StripRegion {
                field: "lower-first",
                base: 0x6080,
            },
            Self::LowerSecond => StripRegion {
                field: "lower-second",
                base: 0x6180,
            },
        }
    }

    const fn recorded(&self, strips: &NativeStrips) -> Option<RomWords> {
        match self {
            Self::UpperFirst => strips.upper.first,
            Self::UpperSecond => strips.upper.second,
            Self::LowerFirst => strips.lower.first,
            Self::LowerSecond => strips.lower.second,
        }
    }

    const fn prepared(&self, strips: &StandingStrips) -> Option<StandingStripId> {
        match self {
            Self::UpperFirst => strips.upper_first,
            Self::UpperSecond => strips.upper_second,
            Self::LowerFirst => strips.lower_first,
            Self::LowerSecond => strips.lower_second,
        }
    }
}

#[cfg(test)]
const STRIPS: [StripRegion; 4] = [
    StripSlot::UpperFirst.region(),
    StripSlot::UpperSecond.region(),
    StripSlot::LowerFirst.region(),
    StripSlot::LowerSecond.region(),
];
const STRIP_WORDS: usize = 0x80;
const BODY_SLOTS: core::ops::Range<usize> = TIMER_END..BODY_END;
#[derive(Default)]
struct StripArt {
    upper_first: Option<Vec<Tile>>,
    upper_second: Option<Vec<Tile>>,
    lower_first: Option<Vec<Tile>>,
    lower_second: Option<Vec<Tile>>,
}

impl StripArt {
    fn read(&self, slot: &StripSlot) -> Option<&[Tile]> {
        match slot {
            StripSlot::UpperFirst => self.upper_first.as_deref(),
            StripSlot::UpperSecond => self.upper_second.as_deref(),
            StripSlot::LowerFirst => self.lower_first.as_deref(),
            StripSlot::LowerSecond => self.lower_second.as_deref(),
        }
    }
}

pub(crate) struct LockedLook {
    pose: Pose,
    step: Step,
    centre: Pair<i32>,
    pivot: Pair<i32>,
    camera_origin: Pair<i32>,
}

impl LockedLook {
    pub(crate) fn read(record: &FrameRecord, clips: &Clips) -> Result<Self, Outcome> {
        let r = &record.wram;
        let bad = || data_failure(Some(record.index), "shaft standing clip");
        let id = PoseId(word(r, 0xa1c)?);
        let pose = key_of(id).ok_or_else(bad)?;
        let frame = AnimationFrame(word(r, 0xa96)?);
        let step = clips
            .of(id)
            .and_then(|clip| clip.step_of(frame))
            .ok_or_else(bad)?;
        if word(r, 0x18a8)? != 0
            || word(r, 0x18aa)? != 0
            || word(r, 0x0a68)? != 0
            || word(r, 0x09a2)? & OTHER_SUITS != 0
        {
            Err(bad())
        } else {
            Ok(())
        }?;
        let point = |x, y| {
            Ok(Pair {
                x: i32::from(word(r, x)?),
                y: i32::from(word(r, y)?),
            })
        };
        Ok(Self {
            pose,
            step,
            centre: point(0xaf6, 0xafa)?,
            pivot: point(0x80, 0x82)?,
            camera_origin: point(0x911, 0x915)?,
        })
    }

    pub(crate) fn drawing(&self, early: &FrameRecord) -> Result<StandingFrame, Outcome> {
        let ram = &early.wram;
        Ok(StandingFrame {
            pose: self.pose,
            step: self.step,
            projection: player::appearance::ElevatorProjection {
                centre: self.centre,
                pivot: self.pivot,
                camera_origin: self.camera_origin,
                carried_view: ShaftView {
                    diagonal: word(ram, 0x78)?.cast_signed(),
                    cross: word(ram, 0x7a)?.cast_signed(),
                },
            },
        })
    }
}

pub(crate) fn prepare_suspended_art(
    record: &FrameRecord,
    video: &mut game::state::video::Video,
    rom: Lorom<'_>,
    sources: &BTreeMap<StandingStripId, RomWords>,
) -> Result<(), Outcome> {
    let pending = pending(record, rom)?;
    let id = |source| strip_id(sources, source, record.index);
    video.batch.queue_standing_strips(StandingStrips {
        upper_first: id(pending.upper.first)?,
        upper_second: id(pending.upper.second)?,
        lower_first: id(pending.lower.first)?,
        lower_second: id(pending.lower.second)?,
    });
    Ok(())
}

fn strip_id(
    sources: &BTreeMap<StandingStripId, RomWords>,
    source: Option<RomWords>,
    cut: u64,
) -> Result<Option<StandingStripId>, Outcome> {
    match source {
        Some(input) => sources
            .iter()
            .find(|&(_, &candidate)| candidate == input)
            .map(|(&id, _)| Some(id))
            .ok_or_else(|| data_failure(Some(cut), "carried standing body strip")),
        None => Ok(None),
    }
}

fn pending(record: &FrameRecord, rom: Lorom<'_>) -> Result<NativeStrips, Outcome> {
    Ok(NativeStrips {
        upper: pending_half(record, rom, 0x71d, 0x71f)?,
        lower: pending_half(record, rom, 0x71e, 0x721)?,
    })
}

fn pending_half(
    record: &FrameRecord,
    rom: Lorom<'_>,
    flag: usize,
    pointer: usize,
) -> Result<NativeHalf, Outcome> {
    if super::byte(&record.wram, flag)? == 0 {
        Ok(NativeHalf {
            first: None,
            second: None,
        })
    } else {
        described_half(record, rom, pointer)
    }
}

fn described_half(
    record: &FrameRecord,
    rom: Lorom<'_>,
    pointer: usize,
) -> Result<NativeHalf, Outcome> {
    let bad = || data_failure(Some(record.index), "standing body tile descriptor");
    let descriptor = RomAddress::new(0x92, word(&record.wram, pointer)?);
    let bytes = rom
        .read(descriptor, 7)
        .ok()
        .and_then(|read| read.first_chunk::<7>())
        .ok_or_else(bad)?;
    let &[
        low,
        high,
        bank,
        first_low,
        first_high,
        second_low,
        second_high,
    ] = bytes;
    let source = GraphicsRef {
        bank,
        offset: u16::from_le_bytes([low, high]),
    };
    Ok(strip_pair(
        source,
        u16::from_le_bytes([first_low, first_high]),
        u16::from_le_bytes([second_low, second_high]),
    ))
}

fn strip_pair(source: GraphicsRef, first: u16, second: u16) -> NativeHalf {
    let strip = |from: GraphicsRef, size| RomWords {
        from,
        words: size / 2,
    };
    NativeHalf {
        first: Some(strip(source, first)),
        second: if second == 0 {
            None
        } else {
            Some(strip(
                GraphicsRef {
                    offset: source.offset.wrapping_add(first),
                    ..source
                },
                second,
            ))
        },
    }
}

fn native_art(strips: &NativeStrips, rom: Lorom<'_>) -> Result<StripArt, Outcome> {
    Ok(StripArt {
        upper_first: native_strip(strips, rom, &StripSlot::UpperFirst)?,
        upper_second: native_strip(strips, rom, &StripSlot::UpperSecond)?,
        lower_first: native_strip(strips, rom, &StripSlot::LowerFirst)?,
        lower_second: native_strip(strips, rom, &StripSlot::LowerSecond)?,
    })
}

fn native_strip(
    strips: &NativeStrips,
    rom: Lorom<'_>,
    slot: &StripSlot,
) -> Result<Option<Vec<Tile>>, Outcome> {
    slot.recorded(strips)
        .map(|strip| native_tiles(strip, rom))
        .transpose()
}

fn missing_standing_art() -> Outcome {
    data_failure(None, "native standing body art")
}

fn native_tiles(strip: RomWords, rom: Lorom<'_>) -> Result<Vec<Tile>, Outcome> {
    let address = RomAddress::new(strip.from.bank, strip.from.offset);
    let bytes = rom
        .read(address, usize::from(strip.words) * 2)
        .map_err(|_| missing_standing_art())?;
    let (chunks, _) = bytes.as_chunks::<2>();
    let words: Vec<u16> = chunks.iter().copied().map(u16::from_le_bytes).collect();
    let (tiles, rest) = words.as_chunks::<TILE_WORDS>();
    if rest.is_empty() {
        Ok(())
    } else {
        Err(missing_standing_art())
    }?;
    tiles
        .iter()
        .map(|tile| decode_tile(tile).ok_or_else(missing_standing_art))
        .collect()
}

const fn strips(s: StandingStrips) -> [Option<StandingStripId>; 4] {
    [s.upper_first, s.upper_second, s.lower_first, s.lower_second]
}

fn prepared_art(batch: StandingStrips, art: &Standing) -> Result<StripArt, Outcome> {
    Ok(StripArt {
        upper_first: prepared_strip(&batch, art, &StripSlot::UpperFirst)?,
        upper_second: prepared_strip(&batch, art, &StripSlot::UpperSecond)?,
        lower_first: prepared_strip(&batch, art, &StripSlot::LowerFirst)?,
        lower_second: prepared_strip(&batch, art, &StripSlot::LowerSecond)?,
    })
}

fn prepared_strip(
    batch: &StandingStrips,
    art: &Standing,
    slot: &StripSlot,
) -> Result<Option<Vec<Tile>>, Outcome> {
    slot.prepared(batch)
        .map(|selected| prepared_tiles(art, selected))
        .transpose()
}

fn prepared_tiles(art: &Standing, selected: StandingStripId) -> Result<Vec<Tile>, Outcome> {
    art.uploads
        .get(&selected)
        .map(data::assets::samus::TileStrip::tiles)
        .map(|TileSheet(tiles)| tiles.clone())
        .ok_or_else(|| data_failure(None, "production standing body art"))
}

#[derive(PartialEq, Eq, serde::Serialize)]
enum StripUpdate {
    Retain,
    Replace(Vec<u8>),
}

#[derive(Clone, Copy, serde::Serialize)]
enum Publication {
    Held,
    Published,
}

const fn piece(tile: &SpriteTile, base: usize) -> usize {
    tile.address.wrapping_sub(base) / TILE_WORDS
}

fn strip_update(tile: &SpriteTile, shown: Option<&Tile>) -> StripUpdate {
    match shown {
        Some(piece_art) => StripUpdate::Replace(tile.pixels(piece_art)),
        None => StripUpdate::Retain,
    }
}

fn strip_pixels(tiles: &[SpriteTile], slot: &StripSlot, strips: &StripArt) -> Vec<StripUpdate> {
    let base = slot.region().base;
    let art = strips.read(slot).unwrap_or_default();
    let wanted = base..base.wrapping_add(STRIP_WORDS);
    tiles
        .iter()
        .filter(|tile| wanted.contains(&tile.address))
        .map(|tile| strip_update(tile, art.get(piece(tile, base))))
        .collect()
}

fn prepared_pixels(tiles: &[SpriteTile], art: &StripArt) -> Vec<StripUpdate> {
    STRIP_SLOTS
        .iter()
        .flat_map(|slot| strip_pixels(tiles, slot, art))
        .collect()
}

fn published_pixels(tiles: &[SpriteTile], base: usize, vram: &[u16]) -> Result<Vec<u8>, Outcome> {
    Ok(tiles
        .iter()
        .filter(|tile| (base..base.wrapping_add(STRIP_WORDS)).contains(&tile.address))
        .map(|tile| tile_pixels(tile, vram))
        .collect::<Result<Vec<Vec<u8>>, Outcome>>()?
        .concat())
}

fn tile_pixels(tile: &SpriteTile, vram: &[u16]) -> Result<Vec<u8>, Outcome> {
    Ok(tile.pixels(&read_tile(vram, tile.address)?))
}

fn standing_field(name: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: format!("standing-body.{name}"),
        bytes,
    }
}

fn published_strip(
    tiles: &[SpriteTile],
    slot: &StripSlot,
    vram: &[u16],
) -> Result<Observation, Outcome> {
    let StripRegion { field: name, base } = slot.region();
    Ok(standing_field(name, published_pixels(tiles, base, vram)?))
}

struct StandingPictures {
    pending: SpritePicture,
    published: SpritePicture,
}

fn observe(
    StandingPictures { pending, published }: StandingPictures,
    art: &StripArt,
    serviced: [Publication; 4],
    vram: &[u16],
) -> Result<Vec<Observation>, Outcome> {
    let prepared_tiles = pending.tiles(BODY_SLOTS);
    let published_tiles = published.tiles(BODY_SLOTS);
    let pictures = [
        standing_field("pending-oam", pending.placements(BODY_SLOTS)),
        Observation::encoded(
            "standing-body.pending-strips",
            &prepared_pixels(&prepared_tiles, art),
        )?,
        standing_field("published-oam", published.placements(BODY_SLOTS)),
        Observation::encoded("standing-body.publication", &serviced)?,
    ];
    let published_strips = STRIP_SLOTS
        .iter()
        .map(|slot| published_strip(&published_tiles, slot, vram))
        .collect::<Result<Vec<Observation>, Outcome>>()?;
    Ok(pictures.into_iter().chain(published_strips).collect())
}

pub(crate) fn actual(prod: &Production, out: &Output) -> Result<Vec<Observation>, Outcome> {
    let bad = || data_failure(None, "standing body continuation");
    let video = prod.video().ok_or_else(bad)?;
    let Some(game::production::SceneContent::Blackout(content)) = &prod.content().scene else {
        return Err(bad());
    };
    let art = content.standing.as_ref().ok_or_else(bad)?;
    observe(
        StandingPictures {
            pending: SpritePicture::read_selected(
                &oam_bytes(&video.batch.oam),
                video.batch.registers.objects,
            )?,
            published: SpritePicture::read_selected(
                &oam_bytes(&video.memory.oam),
                video.committed.objects,
            )?,
        },
        &prepared_art(video.batch.standing_strips, art)?,
        strips(out.standing_publication).map(|strip| match strip {
            Some(_) => Publication::Published,
            None => Publication::Held,
        }),
        video.memory.vram.as_slice(),
    )
}

pub(crate) fn expected(record: &FrameRecord, rom: Lorom<'_>) -> Result<ExpectedCut, Outcome> {
    let pending = pending(record, rom)?;
    let publication = match record.cut {
        Cut::NmiReturn(oracle_record::Nmi {
            kind: NmiKind::Requested,
            ..
        }) => Publication::Published,
        Cut::NmiReturn(_) | Cut::VblankWithoutNmi | Cut::NmiStillRunning { .. } => {
            Publication::Held
        }
    };
    let shadow = crate::source::OAM
        .read(&record.wram)
        .map_err(|_| data_failure(Some(record.index), "standing body OAM buffer"))?;
    let fields = observe(
        StandingPictures {
            pending: SpritePicture::read(shadow, record.ppu.obsel)?,
            published: SpritePicture::read(&record.oam, record.ppu.obsel)?,
        },
        &native_art(&pending, rom)?,
        pending.in_publication_order().map(|strip| match strip {
            Some(_) => publication,
            None => Publication::Held,
        }),
        &record.vram,
    )?;
    Ok(ExpectedCut {
        semantics: fields.iter().take(SEMANTIC_FIELDS).cloned().collect(),
        fields,
        semantic_count: SEMANTIC_FIELDS,
        output_count: OUTPUT_FIELDS,
        replies: 0,
    })
}

#[cfg(test)]
pub(crate) fn compare_live(
    video: &game::state::video::Video,
    record: &FrameRecord,
    content: &crate::replay::ordinary::Content,
    cut: u64,
) -> Result<(), Outcome> {
    let rom = content.rom.lorom();
    let art = &content.assets.standing_samus;
    let LivePictures {
        prepared,
        published,
    } = live_pictures(record, video, cut)?;
    let vram = ObservationLanes {
        expected: record.vram.as_ref(),
        actual: video.memory.vram.as_slice(),
    };
    compare_draws(&prepared, &vram, "pending", cut)?;
    compare_draws(&published, &vram, "published", cut)?;
    check_oam_cursor(record, video, cut)?;
    let native_tiles = prepared.expected.tiles(BODY_SLOTS);
    let pending_tiles = prepared.actual.tiles(BODY_SLOTS);
    if prepared_pixels(
        &native_tiles,
        &native_art(&self::pending(record, rom)?, rom)?,
    ) == prepared_pixels(
        &pending_tiles,
        &prepared_art(video.batch.standing_strips, art)?,
    ) {
        Ok(())
    } else {
        Err(difference(cut, "live-shaft.standing-strips"))
    }?;
    compare_published(&published, video, record, cut)
}

#[cfg(test)]
struct LivePictures {
    prepared: ObservationLanes<SpritePicture>,
    published: ObservationLanes<SpritePicture>,
}

#[cfg(test)]
fn live_pictures(
    record: &FrameRecord,
    video: &game::state::video::Video,
    cut: u64,
) -> Result<LivePictures, Outcome> {
    let shadow = crate::source::OAM
        .read(&record.wram)
        .map_err(|_| data_failure(Some(cut), "live locked OAM"))?;
    let native_pending = SpritePicture::read(shadow, record.ppu.obsel)?;
    let native_live = SpritePicture::read(&record.oam, record.ppu.obsel)?;
    let pending =
        SpritePicture::read_selected(&oam_bytes(&video.batch.oam), video.batch.registers.objects)?;
    let published =
        SpritePicture::read_selected(&oam_bytes(&video.memory.oam), video.committed.objects)?;
    Ok(LivePictures {
        prepared: ObservationLanes {
            expected: native_pending,
            actual: pending,
        },
        published: ObservationLanes {
            expected: native_live,
            actual: published,
        },
    })
}

#[cfg(test)]
fn difference(cut: u64, field: &str) -> Outcome {
    Outcome::Difference {
        cut,
        field: field.into(),
    }
}

#[cfg(test)]
fn check_oam_cursor(
    record: &FrameRecord,
    video: &game::state::video::Video,
    cut: u64,
) -> Result<(), Outcome> {
    if super::word(&record.wram, 0x0590)? == video.batch.sprites.count().saturating_mul(4) {
        Ok(())
    } else {
        Err(difference(cut, "live-shaft.oam-cursor"))
    }
}

#[cfg(test)]
fn compare_published(
    pictures: &ObservationLanes<SpritePicture>,
    video: &game::state::video::Video,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let native_body = pictures.expected.tiles(BODY_SLOTS);
    let live_tiles = pictures.actual.tiles(BODY_SLOTS);
    for StripRegion { field: name, base } in STRIPS {
        if published_pixels(&live_tiles, base, video.memory.vram.as_slice())?
            == published_pixels(&native_body, base, &record.vram)?
        {
            Ok(())
        } else {
            Err(difference(cut, &format!("live-shaft.standing-{name}")))
        }?;
    }
    let hud_rows = 0x5820..0x5880;
    if video.memory.vram.as_slice().get(hud_rows.clone()) == record.vram.get(hud_rows) {
        Ok(())
    } else {
        Err(difference(cut, "live-shaft.hud-tilemap"))
    }
}

#[cfg(test)]
fn compare_draws(
    pictures: &ObservationLanes<SpritePicture>,
    vram: &ObservationLanes<&[u16]>,
    stage: &str,
    cut: u64,
) -> Result<(), Outcome> {
    let different = |draw| Outcome::Difference {
        cut,
        field: format!("live-shaft.{draw}-{stage}-oam"),
    };
    if pictures.expected.drawing(0..TIMER_END, vram.expected)?
        == pictures.actual.drawing(0..TIMER_END, vram.actual)?
    {
        Ok(())
    } else {
        Err(different("timer"))
    }?;
    if pictures.expected.placements(BODY_SLOTS) == pictures.actual.placements(BODY_SLOTS) {
        Ok(())
    } else {
        Err(different("standing"))
    }?;
    Ok(())
}
