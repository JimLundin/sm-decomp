//! Native receipts for the ordinary fight's object-strip transfers.

use super::Frame;
use crate::replay::{compare::Observation, data_failure, result::Outcome};
use crate::source::{VRAM_WRITE_QUEUE, WramWord};
use boss_ceres_ridley::{FightRibs, RibBeat as Beat, RibWait};
use data::assets::ridley_ribs::STRIP_WORDS;
use data::dma::BusAddress;
use game::production::played;
use game::state::video::{Video, VramSource, VramStep, VramTransfer};
use oracle_record::FrameRecord;
use std::ops::Range;

const STRIP_STARTS: [u16; 2] = [0x7220, 0x7320];
const STRIP_BYTES: u16 = 64;
const NEXT_BEAT: WramWord = WramWord {
    name: "CERES_RIDLEY_RIBS_NEXT_BEAT",
    offset: 0x780a,
};
const BEAT_WAIT: WramWord = WramWord {
    name: "CERES_RIDLEY_RIBS_WAIT",
    offset: 0x780c,
};

const BEAT_FIELD: &str = "ridley.ribs.beat";
const WAIT_FIELD: &str = "ridley.ribs.wait";
const UPLOADS_FIELD: &str = "ridley.ribs.uploads";
const UPPER_FIELD: &str = "ridley.ribs.vram.upper";
const LOWER_FIELD: &str = "ridley.ribs.vram.lower";

pub(in crate::replay) fn decode_clock(wram: &[u8]) -> Result<FightRibs, Outcome> {
    let bad = || data_failure(None, "native ribs beat and wait");
    let beat = match NEXT_BEAT.read(wram).map_err(|_| bad())? {
        0xda71 | 0xda89 => Beat::Closed,
        0xda77 => Beat::Opening,
        0xda7d => Beat::Wide,
        0xda83 => Beat::Closing,
        _ => return Err(bad()),
    };
    let wait = BEAT_WAIT.read(wram).map_err(|_| bad())?;
    let remaining = u8::try_from(wait)
        .ok()
        .and_then(RibWait::new)
        .ok_or_else(bad)?;
    Ok(FightRibs { beat, remaining })
}

fn clock(state: FightRibs) -> (Beat, u16) {
    (state.beat, u16::from(state.remaining.get()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Receipt {
    destination: u16,
    source: BusAddress,
    bytes: u16,
}

fn receipts(record: &FrameRecord) -> Result<Vec<Receipt>, Outcome> {
    // At a serviced cut the NMI clears the tail but leaves the descriptors.
    // Read the leading adjacent rows, which precede the room's other uploads.
    let table = VRAM_WRITE_QUEUE
        .read(&record.wram)
        .map_err(|_| data_failure(Some(record.index), UPLOADS_FIELD))?;
    Ok(table
        .as_chunks::<7>()
        .0
        .iter()
        .zip(STRIP_STARTS)
        .filter_map(|(&[ll, lh, sl, sh, bank, dl, dh], destination)| {
            let from = BusAddress {
                bank,
                offset: u16::from_le_bytes([sl, sh]),
            };
            let to = u16::from_le_bytes([dl, dh]);
            let bytes = u16::from_le_bytes([ll, lh]);
            (to == destination && bytes == STRIP_BYTES && from.bank == 0xb0).then_some(Receipt {
                destination: to,
                source: from,
                bytes,
            })
        })
        .collect())
}

fn span(start: u16) -> Range<usize> {
    let start = usize::from(start);
    start..start + STRIP_WORDS
}

fn observations(
    (beat, wait): (Beat, u16),
    receipts: &[Receipt],
    vram: &[u16],
) -> Result<[Observation; 5], Outcome> {
    let beat = match beat {
        Beat::Closed => 0,
        Beat::Opening => 1,
        Beat::Wide => 2,
        Beat::Closing => 3,
    };
    let upload_bytes = receipts.iter().flat_map(|receipt| {
        receipt
            .bytes
            .to_le_bytes()
            .into_iter()
            .chain(receipt.source.offset.to_le_bytes())
            .chain([receipt.source.bank])
            .chain(receipt.destination.to_le_bytes())
    });
    let strip = |field: &str, start| {
        let words = vram
            .get(span(start))
            .ok_or_else(|| data_failure(None, field))?;
        Ok(Observation {
            field: field.into(),
            bytes: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        })
    };
    let [upper, lower] = STRIP_STARTS;
    Ok([
        Observation::quantity(BEAT_FIELD, beat),
        Observation::quantity(WAIT_FIELD, i64::from(wait)),
        Observation {
            field: UPLOADS_FIELD.into(),
            bytes: upload_bytes.collect(),
        },
        strip(UPPER_FIELD, upper)?,
        strip(LOWER_FIELD, lower)?,
    ])
}

pub(super) fn admit(video: &mut Video, seed: &FrameRecord) -> Result<(), Outcome> {
    for start in STRIP_STARTS {
        let words = seed
            .vram
            .get(span(start))
            .ok_or_else(|| data_failure(Some(seed.index), "ribs origin VRAM"))?;
        video
            .memory
            .vram
            .get_mut(span(start))
            .ok_or_else(|| data_failure(Some(seed.index), "ribs origin destination"))?
            .copy_from_slice(words);
    }
    Ok(())
}

pub(super) fn compare(
    frame: Frame<'_>,
    state: &played::State,
    serviced: &[VramTransfer],
    (expected, actual): (&mut Vec<Observation>, &mut Vec<Observation>),
) -> Result<(), Outcome> {
    if !frame
        .witnesses
        .ribs
        .iter()
        .any(|window| window.contains(frame.place))
    {
        return Ok(());
    }
    let record = frame.current;
    let native = receipts(record)?;
    let ridley = state
        .station
        .ridley
        .ok_or_else(|| data_failure(Some(frame.cut), BEAT_FIELD))?;
    let observed = production_receipts(serviced);
    expected.extend(observations(
        clock(decode_clock(&record.wram)?),
        &native,
        &record.vram,
    )?);
    actual.extend(observations(
        clock(ridley.ribs),
        &observed,
        &state.room_video.video.memory.vram,
    )?);
    Ok(())
}

fn production_receipts(writes: &[VramTransfer]) -> Vec<Receipt> {
    writes
        .iter()
        .filter_map(|write| {
            let VramSource::Words { from, words } = &write.source else {
                return None;
            };
            if from.bank != 0xb0 {
                return None;
            }
            let destination = match write.step {
                VramStep::Row => write.to.0,
                VramStep::Column => write.to.0 | 0x8000,
            };
            Some(Receipt {
                destination,
                source: *from,
                bytes: u16::try_from(words.len().saturating_mul(2)).unwrap_or(u16::MAX),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
