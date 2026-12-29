use core::ops::Range;
use data::spritemap::SpriteAttributes;
use game::state::video::{OAM_HIGH_BYTES, OAM_SPRITES};
use oracle_record::FrameRecord;
use player::appearance::DustLook;

use super::{PictureScope, Run};
use crate::replay::{
    compare::{Observation, ObservationLanes},
    data_failure,
    result::Outcome,
    sprites::oam_bytes,
};

use super::shaft_native::word;

const STATE: &str = "shaft-dust.state";
const PREPARED: &str = "shaft-dust.prepared";
const PUBLISHED: &str = "shaft-dust.published";
const FOLLOWING_VENT: &str = "shaft-dust.following-vent";

const SLOT_3_HEADER: usize = 0x0af2;
const SLOT_3_X: usize = 0x0ae2;
const SLOT_3_Y: usize = 0x0aea;
const SLOT_3_CLOCK: usize = 0x0ada;
const WALL_JUMP_DUST: u8 = 6;
const HIDDEN_Y: u8 = 240;
const LOW_BYTES: usize = OAM_SPRITES * 4;
const PREPARED_OAM: Range<usize> = 0x0370..0x0590;

#[derive(serde::Serialize)]
struct DustObservation {
    x: u16,
    y: u16,
    look: DustLook,
    visits_left: u16,
}

fn expected(
    record: &FrameRecord,
    looks: &[SpriteAttributes; 4],
) -> Result<[Observation; 3], Outcome> {
    let state = match word(record, SLOT_3_HEADER)?.to_le_bytes() {
        [0, 0] => Ok(None),
        [look, WALL_JUMP_DUST] => Ok({
            let selected = match look {
                0 => Ok(DustLook::First),
                1 => Ok(DustLook::Second),
                2 => Ok(DustLook::Third),
                3 => Ok(DustLook::Fourth),
                _ => Err(data_failure(
                    Some(record.index),
                    "native wall-jump dust look",
                )),
            }?;
            Some(DustObservation {
                x: word(record, SLOT_3_X)?,
                y: word(record, SLOT_3_Y)?,
                look: selected,
                visits_left: word(record, SLOT_3_CLOCK)?,
            })
        }),
        _ => Err(data_failure(
            Some(record.index),
            "native wall-jump dust kind",
        )),
    }?;
    let prepared = record
        .wram
        .get(PREPARED_OAM)
        .and_then(|bytes| picture(PREPARED, bytes, looks))
        .ok_or_else(|| data_failure(Some(record.index), "native prepared dust OAM"))?;
    let published = picture(PUBLISHED, &record.oam, looks)
        .ok_or_else(|| data_failure(Some(record.index), "native published dust OAM"))?;
    Ok([Observation::encoded(STATE, &state)?, prepared, published])
}

fn actual(run: &Run<'_>, looks: &[SpriteAttributes; 4]) -> Result<[Observation; 3], Outcome> {
    let state = run
        .view()?
        .state
        .samus
        .appearance
        .dust
        .map(dust_observation);
    let video = &run.view()?.video.video;
    let prepared = picture(PREPARED, &oam_bytes(&video.batch.oam), looks)
        .ok_or_else(|| data_failure(None, "produced prepared dust OAM"))?;
    let published = picture(PUBLISHED, &oam_bytes(&video.memory.oam), looks)
        .ok_or_else(|| data_failure(None, "produced published dust OAM"))?;
    Ok([Observation::encoded(STATE, &state)?, prepared, published])
}

const fn dust_observation(dust: player::appearance::Dust) -> DustObservation {
    let types::Pair {
        x: core::num::Wrapping(x),
        y: core::num::Wrapping(y),
    } = dust.centre;
    DustObservation {
        x,
        y,
        look: dust.look,
        visits_left: dust.visits_left.get(),
    }
}

fn picture(field: &str, bytes: &[u8], looks: &[SpriteAttributes; 4]) -> Option<Observation> {
    let (low, rest) = bytes.split_at_checked(LOW_BYTES)?;
    let high: &[u8; OAM_HIGH_BYTES] = rest.try_into().ok()?;
    let words = looks.map(SpriteAttributes::word);
    let (chunks, _) = low.as_chunks::<4>();
    let pieces = chunks
        .iter()
        .enumerate()
        .filter(|&(_, &entry)| is_shown(entry, words))
        .map(|(slot, &entry)| piece(slot, entry, high))
        .collect::<Option<Vec<[u8; 6]>>>()?;
    Some(Observation {
        field: field.into(),
        bytes: pieces.concat(),
    })
}

fn is_shown([_, y, tile, attributes]: [u8; 4], words: [u16; 4]) -> bool {
    y != HIDDEN_Y && words.contains(&u16::from_le_bytes([tile, attributes]))
}

fn piece(slot: usize, [x, y, tile, attributes]: [u8; 4], high: &[u8]) -> Option<[u8; 6]> {
    Some([
        u8::try_from(slot).ok()?,
        x,
        y,
        tile,
        attributes,
        (high.get(slot / 4).copied()? >> (slot % 4).wrapping_mul(2)) & 3,
    ])
}

pub(crate) fn observations(
    run: &Run<'_>,
    frame: &super::Frame<'_>,
    ObservationLanes {
        expected: native,
        actual: written,
    }: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), Outcome> {
    let trace = frame.witnesses.shaft()?;
    if trace.elevator.contains(frame.place) {
        let looks = run
            .played
            .content()
            .wall_jump_dust_art
            .as_ref()
            .map(|art| &art.looks)
            .ok_or_else(|| data_failure(None, "wall-jump dust art"))?;
        native.extend(expected(frame.current, looks)?);
        written.extend(actual(run, looks)?);
        if let Some(slot) = trace
            .following_vent(frame.place)
            .filter(|_| run.picture_scope != PictureScope::ShaftActors)
        {
            let video = &run.view()?.video.video;
            let prepared = match frame.current.wram.get(PREPARED_OAM) {
                Some(bytes) => bytes,
                None => &[],
            };
            native.push(following_vent(slot, prepared, &frame.current.oam)?);
            written.push(following_vent(
                slot,
                &oam_bytes(&video.batch.oam),
                &oam_bytes(&video.memory.oam),
            )?);
        }
    }
    Ok(())
}

fn following_vent(slot: usize, prepared: &[u8], published: &[u8]) -> Result<Observation, Outcome> {
    Ok(Observation {
        field: FOLLOWING_VENT.into(),
        bytes: [vent_entry(prepared, slot)?, vent_entry(published, slot)?].concat(),
    })
}

fn vent_entry(picture: &[u8], slot: usize) -> Result<[u8; 5], Outcome> {
    let offset = slot.saturating_mul(4);
    let &[x, y, tile, attributes] = picture
        .get(offset..offset.saturating_add(4))
        .and_then(|entry| entry.as_array())
        .ok_or_else(|| data_failure(None, "shaft dust following vent OAM entry"))?;
    let high = picture
        .get(LOW_BYTES.saturating_add(slot / 4))
        .ok_or_else(|| data_failure(None, "shaft dust following vent OAM high bit"))?;
    Ok([
        x,
        y,
        tile,
        attributes,
        (high >> ((slot % 4).wrapping_mul(2))) & 3,
    ])
}
