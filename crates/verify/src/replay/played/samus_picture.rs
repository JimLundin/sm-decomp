use core::ops::Range;

use game::state::video::{OAM_SPRITES, Oam, Video};

use super::{Frame, Outcome};
use crate::replay::{compare::Observation, data_failure};
use oracle_record::FrameRecord;

pub(crate) fn compare(
    frame: &Frame<'_>,
    video: &Video,
    span: Option<Range<usize>>,
    expected: &mut Vec<Observation>,
) -> Result<(), Outcome> {
    if is_ridley_undrawn(frame, span.as_ref()) {
        Err(difference(frame.cut, "drawn"))
    } else {
        compare_traced(frame, video, span, expected)
    }
}

fn difference(cut: u64, field: &str) -> Outcome {
    Outcome::Difference {
        cut,
        field: format!("samus-oam.{field}"),
    }
}

fn art_origin(record: &FrameRecord) -> [Option<u16>; 2] {
    [0x0b04, 0x0b06].map(|offset| origin_word(record, offset))
}

fn origin_word(record: &FrameRecord, offset: u16) -> Option<u16> {
    crate::source::WramWord {
        name: "SAMUS_ART_ORIGIN",
        offset,
    }
    .read(&record.wram)
    .ok()
}

fn is_ridley_undrawn(frame: &Frame<'_>, span: Option<&Range<usize>>) -> bool {
    crate::source::ROOM_PTR.read(&frame.current.wram).ok() == Some(0xe0b5)
        && art_origin(frame.previous) != art_origin(frame.current)
        && matches!(span, Some(range) if range.is_empty())
}

fn compare_traced(
    frame: &Frame<'_>,
    video: &Video,
    span: Option<Range<usize>>,
    expected: &mut Vec<Observation>,
) -> Result<(), Outcome> {
    let super::rows::RowLocation {
        row,
        local_cut: local,
    } = frame.place;
    let Some(native) = frame
        .witnesses
        .body(row, local, local)
        .and_then(|trace| trace.slots(local))
    else {
        return Ok(());
    };
    let active = span.ok_or_else(|| difference(frame.cut, "piece-count"))?;
    let paired = compare_spans(&active, &native, frame.cut)?;
    compare_picture(
        &video.batch.oam,
        crate::source::OAM.read(&frame.current.wram).ok(),
        paired,
    )
    .map_err(|slot| difference(frame.cut, &format!("prepared[{slot}]")))?;
    compare_picture(&video.memory.oam, Some(&frame.current.oam), paired)
        .map_err(|slot| difference(frame.cut, &format!("physical[{slot}]")))?;
    expected.extend(native_picture(frame.current, native)?);
    Ok(())
}

#[derive(Clone, Copy)]
struct PairedSlot {
    active: usize,
    native: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PairedSpans {
    active: usize,
    native: usize,
    pieces: usize,
}

impl PairedSpans {
    fn slots(self) -> impl Iterator<Item = PairedSlot> {
        let Self {
            active,
            native,
            pieces,
        } = self;
        (0..pieces).map(move |offset| PairedSlot {
            active: active.strict_add(offset),
            native: native.strict_add(offset),
        })
    }
}

fn compare_spans(
    active: &Range<usize>,
    native: &Range<usize>,
    cut: u64,
) -> Result<PairedSpans, Outcome> {
    if is_valid_span(active) && is_valid_span(native) && active.len() == native.len() {
        Ok(PairedSpans {
            active: active.start,
            native: native.start,
            pieces: active.len(),
        })
    } else {
        Err(Outcome::Difference {
            cut,
            field: "samus-oam.piece-count".into(),
        })
    }
}

const fn is_valid_span(span: &Range<usize>) -> bool {
    span.start <= span.end && span.end <= OAM_SPRITES
}

fn compare_picture(actual: &Oam, oam: Option<&[u8]>, spans: PairedSpans) -> Result<(), usize> {
    match spans.slots().find(|slot| {
        is_changed(
            actual,
            slot.active,
            oam.and_then(|bytes| native_piece(bytes, slot.native)),
        )
    }) {
        Some(slot) => Err(slot.native),
        None => Ok(()),
    }
}

fn is_changed(actual: &Oam, slot: usize, observed: Option<PicturePiece>) -> bool {
    observed.is_none() || piece(actual, slot) != observed
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PicturePiece {
    low: [u8; 4],
    high: u8,
}

fn piece(oam: &Oam, slot: usize) -> Option<PicturePiece> {
    let entry = oam.low.get(slot)?;
    let bits = oam.high.get(slot / 4)? >> (slot % 4).wrapping_mul(2);
    Some(PicturePiece {
        low: [entry.x, entry.y, entry.tile, entry.attributes],
        high: bits & 3,
    })
}

fn native_piece(bytes: &[u8], slot: usize) -> Option<PicturePiece> {
    let low = bytes
        .get(slot.wrapping_mul(4)..)?
        .first_chunk::<4>()
        .copied()?;
    let bits = bytes.get(512_usize.wrapping_add(slot / 4))? >> (slot % 4).wrapping_mul(2);
    Some(PicturePiece {
        low,
        high: bits & 3,
    })
}

fn native_picture(record: &FrameRecord, slots: Range<usize>) -> Result<[Observation; 4], Outcome> {
    let prepared = crate::source::OAM
        .read(&record.wram)
        .map_err(|_| data_failure(Some(record.index), "ordinary body prepared OAM rectangle"))?;
    if record.oam.len() == prepared.len() {
        native_observations(record, prepared, slots)
    } else {
        Err(data_failure(
            Some(record.index),
            "ordinary body physical OAM rectangle",
        ))
    }
}

fn native_observations(
    record: &FrameRecord,
    prepared: &[u8],
    slots: Range<usize>,
) -> Result<[Observation; 4], Outcome> {
    let body = if slots.is_empty() {
        BodyPicture::Hidden
    } else {
        BodyPicture::Visible
    };
    let visible = Observation::encoded("samus-oam.visible", &body)?;
    let pieces = i64::try_from(slots.len())
        .map_err(|_| data_failure(Some(record.index), "samus-oam.piece-count"))?;
    Ok([
        visible,
        Observation::quantity("samus-oam.piece-count", pieces),
        Observation {
            field: "samus-oam.prepared".into(),
            bytes: oam_bytes(prepared, slots.clone()),
        },
        Observation {
            field: "samus-oam.physical".into(),
            bytes: oam_bytes(&record.oam, slots),
        },
    ])
}

fn oam_bytes(bytes: &[u8], slots: Range<usize>) -> Vec<u8> {
    slots
        .filter_map(|slot| native_piece(bytes, slot))
        .flat_map(|piece| piece.low.into_iter().chain([piece.high]))
        .collect()
}

#[derive(serde::Serialize)]
enum BodyPicture {
    Hidden,
    Visible,
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ordinary_samus_strips_publish_through_restore() -> Result<(), Outcome> {
    use super::{Run, ordinary, rows::Playback, rows::Replay, seed_controller};

    let sources = super::tests::sources();
    let lock = super::read_lock(&sources)?;
    let row = "chain-any-0003-DFD7";
    let mut rows = super::open_rows(&sources, &lock, row)?;
    let seed = rows.record(6)?;
    let content = ordinary::Content::load(&sources.rom)?;
    let witnesses = rows.witnesses()?;
    let mut run = Run::from_record(&seed, &content, &witnesses)?;
    let live = run.view()?;
    let mut video = live.video.clone();
    let strips = COMPARED_STRIPS;
    for strip in strips {
        strip.seed(&mut video.video, &seed);
    }
    run.admit_snapshot(game::production::RoomSnapshot {
        room: live.state.clone(),
        video: Box::new(video),
        cartridge: run.production.cartridge().cloned().map(Box::new),
        clock: live.clock,
        progress: live.progress.clone(),
    })
    .map_err(|_| data_failure(Some(6), "ordinary Samus live strip seed"))?;
    let controller = seed_controller(&seed)?;
    let mut replay = Replay::new(Playback::new(seed, controller, 7..=15));
    let changed = replay.cuts().try_fold(0_usize, |changed, cut| {
        strip_turn(&mut run, strips, changed, replay.turn_at(&mut rows, cut)?)
    })?;
    assert_ne!(changed, 0, "the native run must change a Samus strip");
    super::tests::diagnostic(&format!(
        "ORDINARY SAMUS STRIPS row={row} cuts=7..15 changed={changed} restored=9"
    ));
    Ok(())
}

#[cfg(test)]
const COMPARED_STRIPS: &[ComparedStrip; 4] = &[
    ComparedStrip {
        diagnostic_name: "upper-first",
        vram_words: 0x6000..0x6080,
    },
    ComparedStrip {
        diagnostic_name: "upper-second",
        vram_words: 0x6100..0x6180,
    },
    ComparedStrip {
        diagnostic_name: "lower-first",
        vram_words: 0x6080..0x6100,
    },
    ComparedStrip {
        diagnostic_name: "lower-second",
        vram_words: 0x6180..0x6200,
    },
];

#[cfg(test)]
struct ComparedStrip {
    diagnostic_name: &'static str,
    vram_words: std::ops::Range<usize>,
}

#[cfg(test)]
#[derive(PartialEq, Eq)]
enum StripChange {
    Changed,
    Held,
}

#[cfg(test)]
impl ComparedStrip {
    fn seed(&self, video: &mut Video, seed: &FrameRecord) {
        video
            .memory
            .vram
            .as_mut_slice()
            .get_mut(self.vram_words.clone())
            .expect("seeded Samus strip")
            .copy_from_slice(
                seed.vram
                    .get(self.vram_words.clone())
                    .expect("native Samus strip"),
            );
    }

    fn compare(&self, turn: &super::rows::Turn, video: &Video) -> Result<StripChange, Outcome> {
        let expected = turn
            .current
            .vram
            .get(self.vram_words.clone())
            .expect("native Samus strip");
        let actual = video
            .memory
            .vram
            .as_slice()
            .get(self.vram_words.clone())
            .expect("played Samus strip");
        compared_strip(turn.cut, self.diagnostic_name, expected, actual)?;
        if turn.previous.vram.get(self.vram_words.clone()) == Some(expected) {
            Ok(StripChange::Held)
        } else {
            Ok(StripChange::Changed)
        }
    }
}

#[cfg(test)]
fn strip_turn(
    run: &mut super::Run,
    strips: &[ComparedStrip],
    changed: usize,
    turn: &super::rows::Turn,
) -> Result<usize, Outcome> {
    let _ = turn.advance_checked(run)?;
    let video = &run.view()?.video.video;
    let outcomes = strips
        .iter()
        .map(|strip| strip.compare(turn, video))
        .collect::<Result<Vec<StripChange>, Outcome>>()?;
    let count = outcomes
        .iter()
        .filter(|&change| change == &StripChange::Changed)
        .count();
    Ok(changed.saturating_add(count))
}

#[cfg(test)]
fn compared_strip(cut: u64, name: &str, expected: &[u16], actual: &[u16]) -> Result<(), Outcome> {
    if actual == expected {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut,
            field: format!("ordinary-samus-strips.{name}"),
        })
    }
}

#[cfg(test)]
mod tests;
