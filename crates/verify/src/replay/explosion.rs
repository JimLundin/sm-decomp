mod drawing;
mod projections;
pub(crate) mod scoped;

use super::data_failure;
use super::result::Outcome;
use game::production::played::explosion::{Cut, State};
use game::state::video::{Oam, OamEntry};
use oracle_record::{Cut as RecordCut, FrameRecord, NmiKind};

pub(crate) use drawing::{HeldPlane, actual, visible};
pub(crate) use projections::Observed;

const STAGE: usize = 0x1f51;
const FINISHED: usize = 0x05b6;
const FLOW: usize = 0x0998;
const DESTINATION: usize = 0xd914;
const PENDING: u16 = 0xc11b;

const DARK_FRAMES: u16 = 9;
const EFFECT_IDS: usize = 0x1e7d;
const LIGHT_PLACE: usize = 0x1e8b;
const NAVIGATION_LIGHT: u16 = 0xe1b8;
const STOP_CODE: u16 = 8;
const START_CODE: u16 = 9;

fn dark_left(now: &FrameRecord, requested: u16) -> Result<u16, Outcome> {
    Ok(DARK_FRAMES.saturating_sub(word(now, FINISHED)?.wrapping_sub(requested)))
}

fn colour_requests(prior: &FrameRecord, now: &FrameRecord) -> Result<Vec<u16>, Outcome> {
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

pub(crate) fn byte(record: &FrameRecord, at: usize) -> Result<u8, Outcome> {
    record
        .wram
        .get(at)
        .copied()
        .ok_or_else(|| data_failure(Some(record.index), "station record byte"))
}
pub(crate) fn word(record: &FrameRecord, at: usize) -> Result<u16, Outcome> {
    Ok(u16::from_le_bytes([
        byte(record, at)?,
        byte(record, at.saturating_add(1))?,
    ]))
}

pub(crate) fn pending(seed: &FrameRecord) -> Result<bool, Outcome> {
    Ok(word(seed, FLOW)? == 0x22
        && word(seed, STAGE)? == PENDING
        && word(seed, DESTINATION)? == 0x22
        && byte(seed, 0x51)? & 0x80 != 0)
}

pub(crate) fn enters_from(before: &FrameRecord) -> Result<bool, Outcome> {
    Ok(word(before, STAGE)? != PENDING)
}

pub(crate) fn seed_state(
    seed: &FrameRecord,
    content: &data::assets::explosion::Station,
) -> Result<State, Outcome> {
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
    let finished = word(seed, FINISHED)?;
    let health = super::health_tail::decode(&seed.wram, Some(seed.index))?;
    let destination = super::zebes::destination(word(seed, DESTINATION)?)
        .ok_or_else(|| data_failure(Some(seed.index), "station entry destination"))?;
    Ok(State {
        model: scenes::explosion::StationState {
            scene: scenes::explosion::state::ExplosionState::begun(),
            carried: scenes::explosion::HandOn {
                finished: scenes::blackout::FinishedPasses(finished),
                health,
                subtitles: if word(seed, 0x09e2)? != 0 {
                    scenes::zebes::content::SubtitleChoice::WithJapanese
                } else {
                    scenes::zebes::content::SubtitleChoice::EnglishOnly
                },
                palette: Box::new(super::colour_effects::seed_palette(
                    seed,
                    "station seed palette",
                )?),
                sprites: oam,
                destination,
            },
            places: super::colour_effects::station_places(
                &seed.wram,
                content.scene.navigation_light,
            )?,
        },
    })
}

pub(crate) fn finished(record: &FrameRecord) -> bool {
    matches!(record.cut, RecordCut::NmiReturn(nmi) if nmi.kind == NmiKind::Requested)
}

pub(crate) fn timing(previous: &FrameRecord, record: &FrameRecord) -> Result<Cut, Outcome> {
    let mut busy = false;
    for timer in (0x0629..0x0639).step_by(2) {
        busy |= word(record, timer)? != 0;
    }
    let music = sound::MusicReply {
        waiting: sound::MusicWaiting::from(busy),
        ..super::music_request::reply(&record.wram)?
    };
    if !finished(record) {
        return Ok(Cut::Unfinished { music });
    }
    let frames = u8::try_from(word(record, FINISHED)?.wrapping_sub(word(previous, FINISHED)?))
        .map_err(|_| data_failure(Some(record.index), "station finished frames"))?;
    Ok(Cut::Finished { music, frames })
}
