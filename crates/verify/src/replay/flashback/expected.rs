use super::{colours::Reached, data_failure, word};
use crate::replay::{compare::Observation, readers::ExpectedCut, result::Outcome};
use actors::clock::Participation;
use core::num::Wrapping;
use game::production::sprite_budget::Refusal;
use game::{
    exact::oam::HIDDEN_Y,
    intent::SpriteDraw,
    production::played::flashback::{Effects, FightCue, RingKnockback, ShotId},
    state::video::NmiBatch,
};
use import::rom::{Lorom, RomAddress};
use oracle_record::FrameRecord;
use render::budget::Placing;
use scenes::flashback::{
    Brain, BrainPhase, BurstPlace, DrawRank, EncounterState, FlashBeats, FlashContents,
    FlashbackBurst, PairSchedule, PendingStart, PriorHits, Ring, RingPair, RingPath,
    RoomBackgroundY, ShakeBeats,
};
use scenes::intro::{FightReply, state::FightHide};
use std::collections::BTreeSet;
use types::program::{At, Cursor, Frames, StepIndex};
use types::{Pair, Side, fixed};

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

const BRAIN_IMAGES: [u16; 4] = [0x8c00, 0x8c2f, 0x8c5e, 0x8c2f];
const RING_IMAGES: [u16; 7] = [0x8c8d, 0x8ca3, 0x8cb9, 0x8ca3, 0x8c8d, 0x8ca3, 0x8cb9];
const SMALL_IMAGES: [u16; 8] = [0, 0x97f7, 0x97fe, 0x9805, 0x981b, 0x9831, 0x9847, 0];
const LARGE_IMAGES: [u16; 8] = [0, 0x985d, 0x9864, 0x987a, 0x9890, 0x98a6, 0x98bc, 0];

#[derive(Clone)]
pub(crate) struct Expectations {
    encounter_tiles: BTreeSet<u16>,
}

impl Expectations {
    pub(crate) fn new(rom: Lorom<'_>) -> Result<Self, Outcome> {
        let mut encounter_tiles = BTreeSet::new();
        let pictures = [
            (BRAIN_IMAGES.as_slice(), 7),
            (RING_IMAGES.as_slice(), 7),
            (SMALL_IMAGES.as_slice(), 5),
            (LARGE_IMAGES.as_slice(), 5),
        ]
        .into_iter()
        .flat_map(|(pictures, palette)| {
            pictures
                .iter()
                .copied()
                .filter(|picture| *picture != 0)
                .map(move |picture| (picture, palette))
        });
        for (picture, palette) in pictures {
            extend_picture(&mut encounter_tiles, rom, picture, palette)?;
        }
        Ok(Self { encounter_tiles })
    }

    pub(super) fn read_record(
        &self,
        previous: &FrameRecord,
        current: &FrameRecord,
        cut: u64,
    ) -> Result<(ExpectedCut, Option<Reached>), Outcome> {
        let bad = || data_failure(Some(cut), "flashback encounter record");
        let start = pending_start(current);
        let observed = decode(current, start).ok_or_else(bad)?;
        let finished = word(current, 0x05b6) != word(previous, 0x05b6);
        let acted = start == PendingStart::Clear
            && if word(previous, SCRIPT) != 0 || word(current, SCRIPT) != 0 {
                [SCRIPT, PICTURE, HOLD, 0x1b7d]
                    .into_iter()
                    .any(|addr| word(previous, addr) != word(current, addr))
            } else {
                finished
            };
        let semantics = state(&observed)?;
        let mut fields = semantics.clone();
        let events = if acted {
            Some(observed_effects(previous, current).ok_or_else(bad)?)
        } else {
            None
        };
        fields.extend(effect_fields(events)?);

        let reached = if matches!(events, Some(effects) if effects.flash != Flash::None)
            && finished
            && objects_exposed(current)
        {
            let reached = Reached::read(current)?;
            fields.push(reached.recorded(current, super::colours::FIELD)?);
            Some(reached)
        } else {
            None
        };
        let (drawing, y) = if finished {
            (
                Some(self.oam(&current.oam).ok_or_else(bad)?),
                Some(word(current, 0x00b3).cast_signed()),
            )
        } else {
            (None, None)
        };
        fields.push(oam(drawing.as_deref())?);
        fields.push(background(y)?);
        Ok((
            ExpectedCut {
                semantic_count: semantics.len(),
                output_count: fields.len().saturating_sub(semantics.len()),
                fields,
                semantics,
                replies: 0,
            },
            reached,
        ))
    }

    pub(crate) fn oam(&self, oam: &[u8]) -> Option<Vec<u8>> {
        let (low, high) = oam.split_at_checked(OAM_LOW_BYTES)?;
        let bytes = oam_pieces(low.as_chunks::<4>().0.iter().copied(), high, |attrs| {
            self.encounter_tiles.contains(&attrs)
        });
        Some(bytes)
    }
}

fn extend_picture(
    encounter_tiles: &mut BTreeSet<u16>,
    rom: Lorom<'_>,
    picture: u16,
    palette: u16,
) -> Result<(), Outcome> {
    let bad = || data_failure(None, "flashback observed OAM mask source");
    let at = RomAddress::new(0x8c, picture);
    let [lo, hi] = <[u8; 2]>::try_from(rom.read(at, 2).map_err(|_| bad())?).map_err(|_| bad())?;
    let size = usize::from(u16::from_le_bytes([lo, hi])).saturating_mul(5);
    let entries = rom
        .read(at.advance(2).ok_or_else(bad)?, size)
        .map_err(|_| bad())?;
    encounter_tiles.extend(
        entries
            .as_chunks::<5>()
            .0
            .iter()
            .map(|&[_, _, _, lo, hi]| u16::from_le_bytes([lo, hi]) | (palette << 9)),
    );
    Ok(())
}

const fn objects_exposed(current: &FrameRecord) -> bool {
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

fn pending(mut state: EncounterState, word: impl Fn(usize) -> u16) -> Option<EncounterState> {
    const PAIR_SLOT: usize = 28;
    if word(SCRIPT) != 0xcb05
        || word(HOLD) != 1
        || word(SCRIPT + PAIR_SLOT) != 0xce0d
        || word(HOLD + PAIR_SLOT) != 1
        || word(PICTURE) != 0
        || word(PICTURE + PAIR_SLOT) != 0
    {
        return None;
    }
    state.start = PendingStart::Pending;
    Some(state)
}

pub(crate) fn decode(record: &FrameRecord, start: PendingStart) -> Option<EncounterState> {
    let w = |address| word(record, address);
    let mut state = EncounterState {
        start: PendingStart::Clear,
        background_y: RoomBackgroundY(w(BACKGROUND_Y).cast_signed()),
        brain: None,
        next_pair: None,
        rings: enum_map::EnumMap::default(),
        bursts: enum_map::EnumMap::default(),
    };
    if start == PendingStart::Pending {
        return pending(state, w);
    }

    for slot in 0..15_u8 {
        decode_slot(&mut state, record, slot)?;
    }
    Some(state)
}

fn decode_slot(state: &mut EncounterState, record: &FrameRecord, slot: u8) -> Option<()> {
    let at = |base: usize| {
        word(
            record,
            base.saturating_add(usize::from(slot).saturating_mul(2)),
        )
    };
    let pointer = at(SCRIPT);
    if pointer == 0 {
        return Some(());
    }
    let hold = Frames::new(at(HOLD))?;
    let progress = at(0x1b7d);
    let routine = at(0x1b3d);
    let rank = DrawRank(14_u8.saturating_sub(slot));
    let art = at(PICTURE);
    let point = Pair {
        x: Wrapping(at(0x1a7d)),
        y: Wrapping(at(0x1a9d)),
    };
    match (slot, pointer) {
        (0, _) => state.brain = Some(brain(at, hold)?),
        (_, 0xce11 | 0xce17) if rank == DrawRank::FOREMOST => {
            state.next_pair = Some(PairSchedule {
                pair: if pointer == 0xce11 {
                    RingPair::First
                } else {
                    RingPair::Second
                },
                hold,
            });
        }
        (_, 0xcdef..=0xce09) => {
            let path = *RING_PATHS.get(usize::from(progress))?;
            let moving_offset = if pointer >= 0xcdfd { 2 } else { 0 };
            let index = pointer.checked_sub(0xcdef_u16.saturating_add(moving_offset))? / 4;
            let index = usize::from(index);
            if RING_IMAGES.get(index) != Some(&art) || at(0x1abd) != 0xe00 {
                return None;
            }
            state.rings[path] = Some(Ring {
                position: Pair {
                    x: fixed(point.x, at(0x1add)),
                    y: fixed(point.y, at(0x1afd)),
                },
                clip: shown(index, hold),
                rank,
            });
        }
        _ if routine == 0xba0f => {
            let (start, places, images) = if pointer >= 0xcdcb {
                (0xcdcb, 0, SMALL_IMAGES)
            } else {
                (0xcdab, 3, LARGE_IMAGES)
            };
            let index = usize::from(pointer.checked_sub(start)? / 4);
            let place = *BURST_PLACES.get(usize::from(progress).saturating_add(places))?;
            if images.get(index) != Some(&art) || at(0x1abd) != 0xa00 {
                return None;
            }
            state.bursts[place] = Some(FlashbackBurst {
                at: point,
                clip: match index {
                    0 => Cursor {
                        hold,
                        ..types::program::clip::START
                    },
                    _ => shown(index.checked_sub(1)?, hold),
                },
                rank,
            });
        }
        _ => return None,
    }
    Some(())
}

fn brain(at: impl Fn(usize) -> u16, hold: Frames) -> Option<Brain> {
    let progress = at(0x1b7d);
    if (at(0x1a7d), at(0x1a9d), at(0x1abd)) != (56, 111, 0xe00) {
        return None;
    }
    let phase = match at(0x1b3d) {
        0xb786 => BrainPhase::Endures {
            hits: PriorHits(u8::try_from(progress).ok()?),
        },
        0xb80f => BrainPhase::Shaking {
            elapsed: ShakeBeats(progress),
        },
        0xb82e => BrainPhase::Returning,
        _ => return None,
    };
    let base = if phase == BrainPhase::Returning {
        0xcb23
    } else {
        0xcb09
    };
    let index = usize::from(at(SCRIPT).checked_sub(base)? / 4);
    if BRAIN_IMAGES.get(index) != Some(&at(PICTURE)) {
        return None;
    }
    Some(Brain {
        phase,
        flash: FlashBeats::new(u8::try_from(at(BOSS_FLASH)).ok()?)?,
        breath: shown(index, hold),
    })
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
    let p = |address| word(previous, address);
    let c = |address| word(current, address);
    let impact = |kind: u16| kind & 0x0fff == 0x0800;
    let mut hits = (0..5_u8).filter(|&slot| {
        let address = 0x0c18_usize.saturating_add(usize::from(slot).saturating_mul(2));
        !impact(p(address)) && impact(c(address))
    });
    let missile_impact = hits.next().map(ShotId);
    if hits.next().is_some() {
        return None;
    }

    let ring_knockback = if c(0x18aa) == 11 {
        if c(0x18a8) != 11 || c(0x0a54) != 1 || p(0x09c2) != c(0x09c2) || p(0x09c6) != c(0x09c6) {
            return None;
        }
        Some(game::production::played::flashback::RingKnockback {
            direction: Side::Right,
            invincible_beats: 11,
            knockback_beats: 11,
        })
    } else {
        None
    };
    let remaining = c(BOSS_FLASH);
    let flash = if c(SCRIPT) == 0 {
        Flash::None
    } else if (1..8).contains(&remaining) && remaining & 1 == 1 {
        Flash::White
    } else if (1..8).contains(&remaining) || (p(SCRIPT) != 0 && p(BOSS_FLASH) == 1) {
        Flash::Normal
    } else {
        Flash::None
    };

    let intro = match (
        c(STAGE) == PAGE_TWO_PENDING && p(STAGE) != PAGE_TWO_PENDING,
        p(SCRIPT) != 0 && p(DRAW_SAMUS) != 0 && c(DRAW_SAMUS) == 0,
    ) {
        (true, false) => Some(FightCue::CuePageTwo),
        (false, true) => Some(FightCue::HideSamus),
        (false, false) => None,
        (true, true) => return None,
    };
    Some(EffectFields {
        missile_impact,
        ring_knockback,
        flash,
        intro,
    })
}

pub(crate) fn state(state: &EncounterState) -> Result<Vec<Observation>, Outcome> {
    let brain = state
        .brain
        .map(|brain| (brain.phase, brain.flash, brain.breath.at, brain.breath.hold));
    let rings: Vec<_> = state
        .rings
        .values()
        .map(|ring| ring.map(|ring| (ring.position, ring.clip.at, ring.clip.hold, ring.rank)))
        .collect();
    let bursts: Vec<_> = state
        .bursts
        .values()
        .map(|burst| burst.map(|burst| (burst.at, burst.clip.at, burst.clip.hold, burst.rank)))
        .collect();
    Ok(Vec::from([
        Observation::encoded("flashback.pending-start", &state.start)?,
        Observation::quantity("flashback.background-y", i64::from(state.background_y.0)),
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

fn effect_fields(events: Option<EffectFields>) -> Result<Vec<Observation>, Outcome> {
    let (shot, push, flash, participation, intro) = match events {
        Some(EffectFields {
            missile_impact,
            ring_knockback,
            flash,
            intro,
        }) => (
            missile_impact.map(|id| id.0),
            ring_knockback
                .map(|push| (push.direction, push.invincible_beats, push.knockback_beats)),
            flash,
            Participation::Ran,
            intro,
        ),
        None => (None, None, Flash::None, Participation::Skipped, None),
    };
    let (reply, hide) = match intro {
        Some(FightCue::CuePageTwo) => (FightReply::ReadyToReturn, FightHide::NotAsked),
        Some(FightCue::HideSamus) => (FightReply::Fighting, FightHide::Asked),
        None => (FightReply::Fighting, FightHide::NotAsked),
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

pub(crate) fn draw(draw: &SpriteDraw) -> Result<Vec<u8>, Refusal> {
    let mut batch = NmiBatch::default();
    batch.draw_sprites(Placing::Wrapping, draw)?;
    batch.finalise_oam()?;
    let entries = batch
        .oam
        .low
        .into_iter()
        .map(|entry| [entry.x, entry.y, entry.tile, entry.attributes]);
    Ok(oam_pieces(entries, &batch.oam.high, |_| true))
}

fn oam_pieces(
    entries: impl Iterator<Item = [u8; 4]>,
    high: &[u8],
    included: impl Fn(u16) -> bool,
) -> Vec<u8> {
    entries
        .enumerate()
        .filter_map(|(index, [x, y, tile, attrs])| {
            if y == HIDDEN_Y || !included(u16::from_le_bytes([tile, attrs])) {
                return None;
            }
            let bits = high.get(index / 4)? >> ((index % 4).saturating_mul(2));
            Some([x, y, tile, attrs, bits & 3])
        })
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::replay::{Sources, compare::Observation, index::Index, readers::Projection};

    #[test]
    #[ignore = "pinned record cache and player ROM"]
    fn first_flash_compares_exposed_obj_rgb() {
        const FIRST_FLASH: u64 = 111;
        const FIRST_USED: usize = 1;
        const UNFETCHED: usize = 14;
        let sources = crate::replay::played::tests::sources();
        let lock = crate::replay::read_lock(&sources).unwrap();
        let mut rows = crate::replay::played::open_rows(&sources, &lock, "any-intro-2219").unwrap();
        let previous = rows.record(FIRST_FLASH - 1).unwrap();
        let mut current = rows.record(FIRST_FLASH).unwrap();
        let rom = crate::replay::cartridge::open(&sources.rom).unwrap();
        let reader = super::Expectations::new(rom.lorom()).unwrap();
        let actual = played_through(&sources, FIRST_FLASH);
        let row = super::super::colours::FLASH_CGRAM;
        current.cgram[row] ^= 1;
        current.cgram[row + UNFETCHED] ^= 1;
        let (benign, _) = reader
            .read_record(&previous, &current, FIRST_FLASH)
            .unwrap();
        crate::replay::compared(FIRST_FLASH, &benign.fields, &actual).unwrap();

        current.cgram[row + FIRST_USED] ^= 1;
        let (visible, _) = reader
            .read_record(&previous, &current, FIRST_FLASH)
            .unwrap();
        assert_eq!(
            crate::replay::compared(FIRST_FLASH, &visible.fields, &actual),
            Err(crate::replay::Outcome::Difference {
                cut: FIRST_FLASH,
                field: "flashback.cgram".into(),
            })
        );
    }

    fn played_through(sources: &Sources, stop: u64) -> Vec<Observation> {
        let index =
            Index::parse(include_str!("../../../../../scenarios/replay/index.toml")).unwrap();
        let case = index
            .cases
            .iter()
            .find(|case| case.id.0 == "flashback/zebes-encounter")
            .unwrap();
        let mut scope = super::super::admit(case, sources).unwrap();
        let outputs = scope
            .schedule
            .into_iter()
            .take_while(|&cut| cut <= stop)
            .map(|cut| scope.inputs.advance(&mut scope.production, cut).unwrap())
            .last()
            .unwrap();
        scope
            .actual
            .accept(
                &scope.inputs,
                Projection {
                    production: &scope.production,
                    outputs,
                    cut: stop,
                },
            )
            .unwrap()
    }
}
