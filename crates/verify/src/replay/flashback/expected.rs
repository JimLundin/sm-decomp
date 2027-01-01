use super::{colours::Reached, data_failure, word};
use crate::replay::{compare::Observation, readers::ExpectedCut, result::Outcome};
use actors::clock::Participation;
use core::num::Wrapping;
use game::production::sprite_budget::Refusal;
use game::{
    exact::sprites::HIDDEN_Y,
    production::played::flashback::{Effects, FightCue, RingKnockback, ShotId},
    state::video::NmiBatch,
};
use import::rom::{Lorom, RomAddress};
use oracle_record::FrameRecord;

use scenes::flashback::{
    Brain, BrainPhase, BurstPlace, DrawRank, EncounterState, FlashBeats, FlashContents,
    FlashbackBurst, PairSchedule, PendingStart, PriorHits, Ring, RingPair, RingPath,
    RoomBackgroundY, ShakeBeats,
};
use scenes::intro::{FightReply, state::FightHide};
use std::collections::BTreeSet;
use types::program::{At, Cursor, Frames, StepIndex};
use types::{Pair, Px, Side, fixed};

const BACKGROUND_Y: usize = 0x1997;
const BOSS_FLASH: usize = 0x1add;
const SCRIPT: usize = 0x1b1d;
const HOLD: usize = 0x1b5d;
const PICTURE: usize = 0x1a5d;
const STAGE: usize = 0x1f51;
const DRAW_SAMUS: usize = 0x1a57;
const PAGE_TWO_PENDING: u16 = 0xb35f;
const OAM_LOW_BYTES: usize = 512;

const RING_PATHS: [RingPath; 4] = [
    RingPath::FirstToward,
    RingPath::FirstAcross,
    RingPath::SecondToward,
    RingPath::SecondAcross,
];
const BURST_PLACES: [BurstPlace; 8] = [
    BurstPlace::Near,
    BurstPlace::Low,
    BurstPlace::High,
    BurstPlace::Centre,
    BurstPlace::UpperRight,
    BurstPlace::LowerLeft,
    BurstPlace::UpperLeft,
    BurstPlace::LowerRight,
];

struct PictureGroup<const N: usize> {
    images: [u16; N],
    palette: u16,
}

const BRAIN_PICTURES: PictureGroup<4> = PictureGroup {
    images: [0x8c00, 0x8c2f, 0x8c5e, 0x8c2f],
    palette: 7,
};
const RING_PICTURES: PictureGroup<7> = PictureGroup {
    images: [0x8c8d, 0x8ca3, 0x8cb9, 0x8ca3, 0x8c8d, 0x8ca3, 0x8cb9],
    palette: 7,
};
const SMALL_PICTURES: PictureGroup<8> = PictureGroup {
    images: [0, 0x97f7, 0x97fe, 0x9805, 0x981b, 0x9831, 0x9847, 0],
    palette: 5,
};
const LARGE_PICTURES: PictureGroup<8> = PictureGroup {
    images: [0, 0x985d, 0x9864, 0x987a, 0x9890, 0x98a6, 0x98bc, 0],
    palette: 5,
};

pub(super) struct CutReading {
    pub observations: ExpectedCut,
    pub reached: Option<Reached>,
}

struct PublishedPicture {
    drawing: Vec<u8>,
    background_y: i16,
}

#[derive(Clone)]
pub(crate) struct Expectations {
    encounter_tiles: BTreeSet<u16>,
}

impl Expectations {
    pub(crate) fn new(rom: Lorom<'_>) -> Result<Self, Outcome> {
        let encounter_tiles = BRAIN_PICTURES
            .tiles(rom)?
            .into_iter()
            .chain(RING_PICTURES.tiles(rom)?)
            .chain(SMALL_PICTURES.tiles(rom)?)
            .chain(LARGE_PICTURES.tiles(rom)?)
            .collect();
        Ok(Self { encounter_tiles })
    }

    pub(super) fn read_record(
        &self,
        previous: &FrameRecord,
        current: &FrameRecord,
        cut: u64,
    ) -> Result<CutReading, Outcome> {
        let bad = || data_failure(Some(cut), "flashback encounter record");
        let start = pending_start(current);
        let observed = decode(current, start).ok_or_else(bad)?;
        let semantics = state(&observed)?;
        let events = if has_acted(previous, current, start) {
            Some(observed_effects(previous, current).ok_or_else(bad)?)
        } else {
            None
        };
        let effects = effect_fields(events)?;
        let reached = flash_reach(events, previous, current)?;
        let colours = reached
            .map(|colour| colour.recorded(current, super::colours::FIELD))
            .transpose()?;
        let picture = self.published(previous, current, cut)?;
        let drawing = oam(picture.as_ref().map(|image| image.drawing.as_slice()))?;
        let background_y = background(picture.as_ref().map(|image| image.background_y))?;
        let fields = semantics
            .iter()
            .cloned()
            .chain(effects)
            .chain(colours)
            .chain([drawing, background_y])
            .collect();
        Ok(CutReading {
            observations: recorded_cut(semantics, fields),
            reached,
        })
    }

    fn published(
        &self,
        previous: &FrameRecord,
        current: &FrameRecord,
        cut: u64,
    ) -> Result<Option<PublishedPicture>, Outcome> {
        Ok(if word(current, 0x05b6) == word(previous, 0x05b6) {
            None
        } else {
            Some(PublishedPicture {
                drawing: self
                    .oam(&current.oam)
                    .ok_or_else(|| data_failure(Some(cut), "flashback encounter record"))?,
                background_y: word(current, 0x00b3).cast_signed(),
            })
        })
    }

    pub(crate) fn oam(&self, oam: &[u8]) -> Option<Vec<u8>> {
        let (low, high) = oam.split_at_checked(OAM_LOW_BYTES)?;
        let (pieces, _) = low.as_chunks::<4>();
        let bytes = oam_pieces(pieces, high, |attrs| self.encounter_tiles.contains(&attrs));
        Some(bytes)
    }
}

impl<const N: usize> PictureGroup<N> {
    fn tiles(&self, rom: Lorom<'_>) -> Result<Vec<u16>, Outcome> {
        let palette_bits = self.palette << 9;
        let pictures = self
            .images
            .iter()
            .copied()
            .filter(|&picture| picture != 0)
            .map(|picture| picture_tiles(rom, picture, palette_bits))
            .collect::<Result<Vec<Vec<u16>>, Outcome>>()?;
        Ok(pictures.into_iter().flatten().collect())
    }
}

fn picture_tiles(rom: Lorom<'_>, picture: u16, palette_bits: u16) -> Result<Vec<u16>, Outcome> {
    let at = RomAddress::new(0x8c, picture);
    let [lo, hi]: [u8; 2] = rom
        .read(at, 2)
        .map_err(|_| missing_mask_source())?
        .try_into()
        .map_err(|_| missing_mask_source())?;
    let size = usize::from(u16::from_le_bytes([lo, hi])).saturating_mul(5);
    let entries = rom
        .read(at.advance(2).ok_or_else(missing_mask_source)?, size)
        .map_err(|_| missing_mask_source())?;
    let (pieces, _) = entries.as_chunks::<5>();
    Ok(pieces
        .iter()
        .map(|&[_, _, _, low, high]| u16::from_le_bytes([low, high]) | palette_bits)
        .collect())
}

fn has_acted(previous: &FrameRecord, current: &FrameRecord, start: PendingStart) -> bool {
    start == PendingStart::Clear
        && ((is_scripted(previous, current)
            && [SCRIPT, PICTURE, HOLD, 0x1b7d]
                .into_iter()
                .any(|addr| word(previous, addr) != word(current, addr)))
            || (!is_scripted(previous, current) && word(current, 0x05b6) != word(previous, 0x05b6)))
}

fn is_scripted(previous: &FrameRecord, current: &FrameRecord) -> bool {
    word(previous, SCRIPT) != 0 || word(current, SCRIPT) != 0
}

fn flash_reach(
    events: Option<EffectFields>,
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<Option<Reached>, Outcome> {
    Ok(
        if matches!(events, Some(effects) if effects.flash != Flash::None)
            && word(current, 0x05b6) != word(previous, 0x05b6)
            && has_objects_enabled(current)
        {
            Some(Reached::read(current)?)
        } else {
            None
        },
    )
}

const fn recorded_cut(semantics: Vec<Observation>, fields: Vec<Observation>) -> ExpectedCut {
    ExpectedCut {
        semantic_count: semantics.len(),
        output_count: fields.len().saturating_sub(semantics.len()),
        fields,
        semantics,
        replies: 0,
    }
}

fn missing_mask_source() -> Outcome {
    data_failure(None, "flashback observed OAM mask source")
}

const fn has_objects_enabled(current: &FrameRecord) -> bool {
    const OBJECTS: u8 = 1 << 4;
    const BLEND_SUBSCREEN: u8 = 1 << 1;
    let [main, sub, ..] = current.ppu.screens;
    let subscreen = if current.ppu.cgwsel & BLEND_SUBSCREEN != 0 {
        sub
    } else {
        0
    };
    current.ppu.inidisp & 0x80 == 0
        && current.ppu.inidisp & 0x0f != 0
        && (main | subscreen) & OBJECTS != 0
}

pub(crate) fn pending_start(record: &FrameRecord) -> PendingStart {
    if word(record, SCRIPT) == 0xcb05 && word(record, PICTURE) == 0 {
        PendingStart::Pending
    } else {
        PendingStart::Clear
    }
}

fn has_pending_start(record: &FrameRecord) -> bool {
    const PAIR_SLOT: usize = 28;
    word(record, SCRIPT) == 0xcb05
        && word(record, HOLD) == 1
        && word(record, SCRIPT + PAIR_SLOT) == 0xce0d
        && word(record, HOLD + PAIR_SLOT) == 1
        && word(record, PICTURE) == 0
        && word(record, PICTURE + PAIR_SLOT) == 0
}

pub(crate) fn decode(record: &FrameRecord, start: PendingStart) -> Option<EncounterState> {
    let w = |address| word(record, address);
    let state = EncounterState {
        start,
        background_y: RoomBackgroundY(w(BACKGROUND_Y).cast_signed()),
        brain: None,
        next_pair: None,
        rings: enum_map::EnumMap::default(),
        bursts: enum_map::EnumMap::default(),
    };
    match start {
        PendingStart::Pending => {
            if has_pending_start(record) {
                Some(state)
            } else {
                None
            }
        }
        PendingStart::Clear => decode_slots(&state, record),
    }
}

fn decode_slots(state: &EncounterState, record: &FrameRecord) -> Option<EncounterState> {
    let decoded: Option<Vec<SlotEntry>> =
        (0..15_u8).map(|slot| decode_slot(record, slot)).collect();
    let entries = decoded?;
    Some(EncounterState {
        start: state.start,
        background_y: state.background_y,
        brain: entries.iter().copied().rev().find_map(SlotEntry::brain),
        next_pair: entries.iter().copied().rev().find_map(SlotEntry::pair),
        rings: entries
            .iter()
            .copied()
            .filter_map(SlotEntry::ring)
            .map(|placed| (placed.path, Some(placed.ring)))
            .collect(),
        bursts: entries
            .iter()
            .copied()
            .filter_map(SlotEntry::burst)
            .map(|placed| (placed.place, Some(placed.burst)))
            .collect(),
    })
}

#[derive(Clone, Copy)]
enum SlotEntry {
    Empty,
    Brain(Brain),
    Pair(PairSchedule),
    Ring(PlacedRing),
    Burst(PlacedBurst),
}

#[derive(Clone, Copy)]
struct PlacedRing {
    path: RingPath,
    ring: Ring,
}

#[derive(Clone, Copy)]
struct PlacedBurst {
    place: BurstPlace,
    burst: FlashbackBurst,
}

impl SlotEntry {
    const fn brain(self) -> Option<Brain> {
        match self {
            Self::Brain(brain) => Some(brain),
            Self::Empty | Self::Pair(_) | Self::Ring(_) | Self::Burst(_) => None,
        }
    }

    const fn pair(self) -> Option<PairSchedule> {
        match self {
            Self::Pair(pair) => Some(pair),
            Self::Empty | Self::Brain(_) | Self::Ring(_) | Self::Burst(_) => None,
        }
    }

    const fn ring(self) -> Option<PlacedRing> {
        match self {
            Self::Ring(placed) => Some(placed),
            Self::Empty | Self::Brain(_) | Self::Pair(_) | Self::Burst(_) => None,
        }
    }

    const fn burst(self) -> Option<PlacedBurst> {
        match self {
            Self::Burst(placed) => Some(placed),
            Self::Empty | Self::Brain(_) | Self::Pair(_) | Self::Ring(_) => None,
        }
    }
}

struct SlotReading {
    pointer: u16,
    hold: Frames,
    progress: u16,
    rank: DrawRank,
    routine: u16,
    art: u16,
    point: Pair<Px>,
    palette: u16,
    fraction: Pair<u16>,
}

fn slot_word(record: &FrameRecord, slot: u8, base: usize) -> u16 {
    word(
        record,
        base.saturating_add(usize::from(slot).saturating_mul(2)),
    )
}

fn decode_slot(record: &FrameRecord, slot: u8) -> Option<SlotEntry> {
    match slot_word(record, slot, SCRIPT) {
        0 => Some(SlotEntry::Empty),
        pointer => occupied_slot(record, slot, pointer),
    }
}

fn occupied_slot(record: &FrameRecord, slot: u8, pointer: u16) -> Option<SlotEntry> {
    let at = |base: usize| slot_word(record, slot, base);
    let hold = Frames::new(at(HOLD))?;
    let reading = SlotReading {
        pointer,
        hold,
        progress: at(0x1b7d),
        rank: DrawRank(14_u8.saturating_sub(slot)),
        routine: at(0x1b3d),
        art: at(PICTURE),
        point: Pair {
            x: Wrapping(at(0x1a7d)),
            y: Wrapping(at(0x1a9d)),
        },
        palette: at(0x1abd),
        fraction: Pair {
            x: at(0x1add),
            y: at(0x1afd),
        },
    };
    match (slot, pointer, reading.rank, reading.routine) {
        (0, ..) => brain(&reading).map(SlotEntry::Brain),
        (_, 0xce11 | 0xce17, DrawRank::FOREMOST, _) => Some(SlotEntry::Pair(PairSchedule {
            pair: if pointer == 0xce11 {
                RingPair::First
            } else {
                RingPair::Second
            },
            hold,
        })),
        (_, 0xcdef..=0xce09, ..) => ring_slot(&reading),
        (.., 0xba0f) => burst_slot(&reading),
        _ => None,
    }
}

fn ring_slot(reading: &SlotReading) -> Option<SlotEntry> {
    let pointer = reading.pointer;
    let path = RING_PATHS.get(usize::from(reading.progress)).copied()?;
    let moving_offset = if pointer >= 0xcdfd { 2 } else { 0 };
    let index = pointer.checked_sub(0xcdef_u16.saturating_add(moving_offset))? / 4;
    let position = usize::from(index);
    if RING_PICTURES.images.get(position) == Some(&reading.art) && reading.palette == 0xe00 {
        Some(SlotEntry::Ring(PlacedRing {
            path,
            ring: Ring {
                position: Pair {
                    x: fixed(reading.point.x, reading.fraction.x),
                    y: fixed(reading.point.y, reading.fraction.y),
                },
                clip: shown(position, reading.hold),
                rank: reading.rank,
            },
        }))
    } else {
        None
    }
}

struct BurstSlots {
    start: u16,
    places: usize,
    pictures: PictureGroup<8>,
}

impl BurstSlots {
    const SMALL: Self = Self {
        start: 0xcdcb,
        places: 0,
        pictures: SMALL_PICTURES,
    };
    const LARGE: Self = Self {
        start: 0xcdab,
        places: 3,
        pictures: LARGE_PICTURES,
    };
}

fn burst_slot(reading: &SlotReading) -> Option<SlotEntry> {
    let pointer = reading.pointer;
    let slots = if pointer >= 0xcdcb {
        BurstSlots::SMALL
    } else {
        BurstSlots::LARGE
    };
    let index = usize::from(pointer.checked_sub(slots.start)? / 4);
    let place = BURST_PLACES
        .get(usize::from(reading.progress).saturating_add(slots.places))
        .copied()?;
    if slots.pictures.images.get(index) == Some(&reading.art) && reading.palette == 0xa00 {
        Some(SlotEntry::Burst(PlacedBurst {
            place,
            burst: FlashbackBurst {
                at: reading.point,
                clip: match index {
                    0 => Cursor {
                        hold: reading.hold,
                        ..types::program::clip::START
                    },
                    _ => shown(index.checked_sub(1)?, reading.hold),
                },
                rank: reading.rank,
            },
        }))
    } else {
        None
    }
}

fn brain(reading: &SlotReading) -> Option<Brain> {
    if reading.point
        == (Pair {
            x: Wrapping(56),
            y: Wrapping(111),
        })
        && reading.palette == 0xe00
    {
        placed_brain(reading, brain_phase(reading.routine, reading.progress)?)
    } else {
        None
    }
}

fn brain_phase(routine: u16, progress: u16) -> Option<BrainPhase> {
    match routine {
        0xb786 => Some(BrainPhase::Endures {
            hits: PriorHits(u8::try_from(progress).ok()?),
        }),
        0xb80f => Some(BrainPhase::Shaking {
            elapsed: ShakeBeats(progress),
        }),
        0xb82e => Some(BrainPhase::Returning),
        _ => None,
    }
}

fn placed_brain(reading: &SlotReading, phase: BrainPhase) -> Option<Brain> {
    let base = if phase == BrainPhase::Returning {
        0xcb23
    } else {
        0xcb09
    };
    let index = usize::from(reading.pointer.checked_sub(base)? / 4);
    if BRAIN_PICTURES.images.get(index) == Some(&reading.art) {
        Some(Brain {
            phase,
            flash: FlashBeats::new(u8::try_from(reading.fraction.x).ok()?)?,
            breath: shown(index, reading.hold),
        })
    } else {
        None
    }
}

const fn shown(step: usize, hold: Frames) -> Cursor {
    Cursor {
        at: At::On(StepIndex(step)),
        hold,
        counter: None,
    }
}

#[derive(Clone, Copy)]
struct EffectFields {
    missile_impact: Option<ShotId>,
    ring_knockback: Option<RingKnockback>,
    flash: Flash,
    intro: Option<FightCue>,
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize)]
enum Flash {
    None,
    White,
    Normal,
}

fn observed_effects(previous: &FrameRecord, current: &FrameRecord) -> Option<EffectFields> {
    Some(EffectFields {
        missile_impact: missile_impact(previous, current).ok()?,
        ring_knockback: ring_knockback(previous, current).ok()?,
        flash: flash(previous, current),
        intro: fight_cue(previous, current).ok()?,
    })
}

enum Mismatch {
    Unmatched,
}

const fn is_impact(kind: u16) -> bool {
    kind & 0x0fff == 0x0800
}

fn is_new_impact(previous: &FrameRecord, current: &FrameRecord, slot: u8) -> bool {
    let address = 0x0c18_usize.saturating_add(usize::from(slot).saturating_mul(2));
    !is_impact(word(previous, address)) && is_impact(word(current, address))
}

fn missile_impact(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<Option<ShotId>, Mismatch> {
    let mut hits = (0..5_u8).filter(|&slot| is_new_impact(previous, current, slot));
    let first = hits.next().map(ShotId);
    match hits.next() {
        None => Ok(first),
        Some(_) => Err(Mismatch::Unmatched),
    }
}

fn ring_knockback(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<Option<RingKnockback>, Mismatch> {
    let p = |address| word(previous, address);
    let c = |address| word(current, address);
    match c(0x18aa) {
        11 => {
            if c(0x18a8) == 11 && c(0x0a54) == 1 && p(0x09c2) == c(0x09c2) && p(0x09c6) == c(0x09c6)
            {
                Ok(Some(RingKnockback {
                    direction: Side::Right,
                    invincible_beats: 11,
                    knockback_beats: 11,
                }))
            } else {
                Err(Mismatch::Unmatched)
            }
        }
        _ => Ok(None),
    }
}

fn flash(previous: &FrameRecord, current: &FrameRecord) -> Flash {
    let remaining = word(current, BOSS_FLASH);
    if word(current, SCRIPT) == 0 {
        Flash::None
    } else {
        running_flash(remaining, previous)
    }
}

fn running_flash(remaining: u16, previous: &FrameRecord) -> Flash {
    if (1..8).contains(&remaining) {
        counting_flash(remaining)
    } else {
        closing_flash(previous)
    }
}

const fn counting_flash(remaining: u16) -> Flash {
    if remaining & 1 == 1 {
        Flash::White
    } else {
        Flash::Normal
    }
}

fn closing_flash(previous: &FrameRecord) -> Flash {
    if word(previous, SCRIPT) != 0 && word(previous, BOSS_FLASH) == 1 {
        Flash::Normal
    } else {
        Flash::None
    }
}

fn fight_cue(previous: &FrameRecord, current: &FrameRecord) -> Result<Option<FightCue>, Mismatch> {
    let p = |address| word(previous, address);
    let c = |address| word(current, address);
    let stage_cue = if c(STAGE) == PAGE_TWO_PENDING && p(STAGE) != PAGE_TWO_PENDING {
        Some(FightCue::CuePageTwo)
    } else {
        None
    };
    let visibility_cue = if p(SCRIPT) != 0 && p(DRAW_SAMUS) != 0 && c(DRAW_SAMUS) == 0 {
        Some(FightCue::HideSamus)
    } else {
        None
    };
    match (stage_cue, visibility_cue) {
        (cue, None) | (None, cue) => Ok(cue),
        (Some(_), Some(_)) => Err(Mismatch::Unmatched),
    }
}

#[derive(serde::Serialize)]
struct BrainReading {
    phase: BrainPhase,
    flash: FlashBeats,
    at: At,
    hold: Frames,
}

impl BrainReading {
    const fn of(brain: Brain) -> Self {
        Self {
            phase: brain.phase,
            flash: brain.flash,
            at: brain.breath.at,
            hold: brain.breath.hold,
        }
    }
}

#[derive(serde::Serialize)]
struct RingReading {
    position: Pair<types::Fixed>,
    at: At,
    hold: Frames,
    rank: DrawRank,
}

impl RingReading {
    const fn of(ring: Ring) -> Self {
        Self {
            position: ring.position,
            at: ring.clip.at,
            hold: ring.clip.hold,
            rank: ring.rank,
        }
    }
}

#[derive(serde::Serialize)]
struct BurstReading {
    place: Pair<Px>,
    at: At,
    hold: Frames,
    rank: DrawRank,
}

impl BurstReading {
    const fn of(burst: FlashbackBurst) -> Self {
        Self {
            place: burst.at,
            at: burst.clip.at,
            hold: burst.clip.hold,
            rank: burst.rank,
        }
    }
}

pub(crate) fn state(state: &EncounterState) -> Result<Vec<Observation>, Outcome> {
    let brain = state.brain.map(BrainReading::of);
    let rings = state
        .rings
        .values()
        .map(|ring| ring.map(RingReading::of))
        .collect::<Vec<Option<RingReading>>>();
    let bursts = state
        .bursts
        .values()
        .map(|burst| burst.map(BurstReading::of))
        .collect::<Vec<Option<BurstReading>>>();
    let RoomBackgroundY(background_y) = state.background_y;
    Ok(Vec::from([
        Observation::encoded("flashback.pending-start", &state.start)?,
        Observation::quantity("flashback.background-y", i64::from(background_y)),
        Observation::encoded("flashback.brain", &brain)?,
        Observation::encoded("flashback.pair-schedule", &state.next_pair)?,
        Observation::encoded("flashback.rings", &rings)?,
        Observation::encoded("flashback.bursts", &bursts)?,
    ]))
}

pub(crate) fn effects(events: Option<Effects>) -> Result<Vec<Observation>, Outcome> {
    effect_fields(events.map(|event| EffectFields {
        missile_impact: event.missile_impact,
        ring_knockback: event.ring_knockback,
        flash: match event.palette.map(|palette| palette.colours) {
            None => Flash::None,
            Some(FlashContents::Fill(_)) => Flash::White,
            Some(FlashContents::Normal(_)) => Flash::Normal,
        },
        intro: event.intro,
    }))
}

struct EffectReading {
    shot: Option<u8>,
    push: Option<KnockbackReading>,
    flash: Flash,
    participation: Participation,
    intro: Option<FightCue>,
}

#[derive(serde::Serialize)]
struct KnockbackReading {
    direction: Side,
    invincible_beats: u8,
    knockback_beats: u8,
}

impl KnockbackReading {
    const fn of(push: RingKnockback) -> Self {
        Self {
            direction: push.direction,
            invincible_beats: push.invincible_beats,
            knockback_beats: push.knockback_beats,
        }
    }
}

fn effect_reading(events: Option<EffectFields>) -> EffectReading {
    match events {
        Some(EffectFields {
            missile_impact,
            ring_knockback,
            flash,
            intro,
        }) => EffectReading {
            shot: missile_impact.map(|ShotId(id)| id),
            push: ring_knockback.map(KnockbackReading::of),
            flash,
            participation: Participation::Ran,
            intro,
        },
        None => EffectReading {
            shot: None,
            push: None,
            flash: Flash::None,
            participation: Participation::Skipped,
            intro: None,
        },
    }
}

fn effect_fields(events: Option<EffectFields>) -> Result<Vec<Observation>, Outcome> {
    let EffectReading {
        shot,
        push,
        flash,
        participation,
        intro,
    } = effect_reading(events);
    let reply = match intro {
        Some(FightCue::CuePageTwo) => FightReply::ReadyToReturn,
        Some(FightCue::HideSamus) | None => FightReply::Fighting,
    };
    let hide = match intro {
        Some(FightCue::HideSamus) => FightHide::Asked,
        Some(FightCue::CuePageTwo) | None => FightHide::NotAsked,
    };
    Ok(Vec::from([
        Observation::encoded("flashback.turn", &participation)?,
        Observation::encoded("flashback.missile-impact", &shot)?,
        Observation::encoded("flashback.ring-knockback", &push)?,
        Observation::encoded("flashback.flash", &flash)?,
        Observation::encoded("flashback.page-two", &reply)?,
        Observation::encoded("flashback.hide", &hide)?,
    ]))
}

pub(crate) fn oam(drawn: Option<&[u8]>) -> Result<Observation, Outcome> {
    Observation::encoded("flashback.oam", &drawn)
}

pub(crate) fn background(y: Option<i16>) -> Result<Observation, Outcome> {
    Observation::encoded("flashback.bg1-y", &y)
}

pub(crate) fn draw(draw: &[render::sprite::SpriteDrawRequest]) -> Result<Vec<u8>, Refusal> {
    let mut batch = NmiBatch::default();
    let order = render::sprite::SpriteFrameOrder::only(render::sprite::SpriteLayer::SceneObjects);
    let _ = batch.compose_frame(&data::assets::actors::BASE_COLOURS, &order, draw)?;
    let entries = batch
        .oam
        .low
        .map(|entry| [entry.x, entry.y, entry.tile, entry.attributes]);
    Ok(oam_pieces(&entries, &batch.oam.high, |_| true))
}

fn oam_piece(index: usize, [x, y, tile, attrs]: [u8; 4], high: &[u8]) -> Option<[u8; 5]> {
    let bits = high.get(index / 4)? >> ((index % 4).saturating_mul(2));
    Some([x, y, tile, attrs, bits & 3])
}

fn oam_pieces(entries: &[[u8; 4]], high: &[u8], included: impl Fn(u16) -> bool) -> Vec<u8> {
    entries
        .iter()
        .copied()
        .enumerate()
        .filter(|&(_, [_, y, _, _])| y != HIDDEN_Y)
        .filter(|&(_, [_, _, tile, attrs])| included(u16::from_le_bytes([tile, attrs])))
        .filter_map(|(index, entry)| oam_piece(index, entry, high))
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests;
