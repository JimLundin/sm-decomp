//! The station explosion the played run reads: record projections, the seed State and drawing.

mod drawing;
mod projections;
pub(super) mod scoped;

use super::data_failure;
use super::result::Outcome;
use game::production::played::explosion::{Cut, Destination, State};
use game::state::video::{Colour, Oam, OamEntry};
use oracle_record::{Cut as RecordCut, FrameRecord, NmiKind};

pub(super) use drawing::{actual, visible};
pub(super) use projections::Observed;

const STAGE: usize = 0x1f51;
const FINISHED: usize = 0x05b6;
const FLOW: usize = 0x0998;
const DESTINATION: usize = 0xd914;
const PENDING: u16 = 0xc11b;

/// Spec: `SceneStartsDark`. The finished frames of the dark wait, counted from the request.
const DARK_FRAMES: u16 = 9;
/// The palette effect object IDs, eight words; the first place's is the last word.
const EFFECT_IDS: usize = 0x1e7d;
const LIGHT_PLACE: usize = 0x1e8b;
const NAVIGATION_LIGHT: u16 = 0xe1b8;
/// The scene's request codes for a stop of every colour effect and a start of the light.
const STOP_CODE: u16 = 8;
const START_CODE: u16 = 9;

/// The dark wait left at `now`: no RAM word holds it, so it is the finished frames since
/// `requested`, the finished-frame count at the cut that set the stage.
pub(super) fn dark_left(now: &FrameRecord, requested: u16) -> Result<u16, Outcome> {
    Ok(DARK_FRAMES.saturating_sub(word(now, FINISHED)?.wrapping_sub(requested)))
}

/// The colour effect requests the record shows at the setup cut, `prior` to `now`.
///
/// Only the light's start is evidenced: the light's object appears in the first place. The
/// stop is inferred from no other place running after the setup, which every place being free
/// before it makes true with or without a stop (screens-explosion gaps G2). The adapter's
/// forwarding of both requests is the played run's, through its palette.
pub(super) fn colour_requests(prior: &FrameRecord, now: &FrameRecord) -> Result<Vec<u16>, Outcome> {
    let mut requests = Vec::new();
    let mut others = false;
    for slot in (0..16).step_by(2) {
        let at = EFFECT_IDS.saturating_add(slot);
        others |= at != LIGHT_PLACE && word(now, at)? != 0;
    }
    if !others {
        requests.push(STOP_CODE);
    }
    if word(prior, LIGHT_PLACE)? == 0 && word(now, LIGHT_PLACE)? == NAVIGATION_LIGHT {
        requests.push(START_CODE);
    }
    Ok(requests)
}

pub(super) fn byte(record: &FrameRecord, at: usize) -> Result<u8, Outcome> {
    record
        .wram
        .get(at)
        .copied()
        .ok_or_else(|| data_failure(Some(record.index), "station record byte"))
}
pub(super) fn word(record: &FrameRecord, at: usize) -> Result<u16, Outcome> {
    Ok(u16::from_le_bytes([
        byte(record, at)?,
        byte(record, at.saturating_add(1))?,
    ]))
}

pub(super) fn pending(seed: &FrameRecord) -> Result<bool, Outcome> {
    Ok(word(seed, FLOW)? == 0x22
        && word(seed, STAGE)? == PENDING
        && word(seed, DESTINATION)? == 0x22
        && byte(seed, 0x51)? & 0x80 != 0)
}

pub(super) fn enters_from(before: &FrameRecord) -> Result<bool, Outcome> {
    Ok(word(before, STAGE)? != PENDING)
}

pub(super) fn seed_state(
    seed: &FrameRecord,
    content: &data::assets::explosion::Station,
) -> Result<State, Outcome> {
    let cols: &[u16; 256] = seed
        .cgram
        .as_ref()
        .try_into()
        .map_err(|_| data_failure(Some(seed.index), "station seed palette"))?;
    let mut oam = Oam::default();
    let (low, high) = seed
        .oam
        .split_at_checked(512)
        .ok_or_else(|| data_failure(Some(seed.index), "station seed sprite entries"))?;
    oam.high = high
        .try_into()
        .map_err(|_| data_failure(Some(seed.index), "station high sprite entries"))?;
    for (entry, &[x, y, tile, attributes]) in oam.low.iter_mut().zip(low.as_chunks::<4>().0) {
        *entry = OamEntry {
            x,
            y,
            tile,
            attributes,
        };
    }
    Ok(State::start(
        word(seed, FINISHED)?,
        super::health_tail::decode(&seed.wram, Some(seed.index))?,
        word(seed, 0x09c4)?,
        match word(seed, DESTINATION)? {
            0x22 => Destination::LandingSite,
            0x1f => Destination::CeresStart,
            _ => return Err(data_failure(Some(seed.index), "station entry destination")),
        },
        word(seed, 0x09e2)? != 0,
        game::production::played::zebes::Colours {
            palette: cols.map(Colour),
            effects: super::colour_effects::station_places(&seed.wram, content.navigation_light)?,
        },
        oam,
    ))
}

pub(super) fn finished(record: &FrameRecord) -> bool {
    matches!(record.cut, RecordCut::NmiReturn(nmi) if nmi.kind == NmiKind::Requested)
}

/// The cut's completion, its post-service music reply and, for a finished cut, T1's count of
/// the frames it finished: the finished-frame counter's advance over the cut (#1049).
pub(super) fn timing(previous: &FrameRecord, record: &FrameRecord) -> Result<Cut, Outcome> {
    if !finished(record) {
        return Ok(Cut::Unfinished);
    }
    let mut busy = false;
    for timer in (0x0629..0x0639).step_by(2) {
        busy |= word(record, timer)? != 0;
    }
    let frames = u8::try_from(word(record, FINISHED)?.wrapping_sub(word(previous, FINISHED)?))
        .map_err(|_| data_failure(Some(record.index), "station finished frames"))?;
    Ok(Cut::Finished {
        music_busy: busy,
        frames,
    })
}
