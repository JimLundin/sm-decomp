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
    let differs = |field: &str| Outcome::Difference {
        cut: frame.cut,
        field: format!("samus-oam.{field}"),
    };
    let origin = |record: &FrameRecord| {
        [0x0b04, 0x0b06].map(|offset| {
            crate::source::WramWord {
                name: "SAMUS_ART_ORIGIN",
                offset,
            }
            .read(&record.wram)
            .ok()
        })
    };
    let ridley_room = crate::source::ROOM_PTR.read(&frame.current.wram).ok() == Some(0xe0b5);
    if ridley_room
        && origin(frame.previous) != origin(frame.current)
        && matches!(&span, Some(range) if range.is_empty())
    {
        return Err(differs("drawn"));
    }
    let (row, local) = frame.place;
    let Some(native) = frame
        .witnesses
        .body(row, local, local)
        .and_then(|trace| trace.slots(local))
    else {
        return Ok(());
    };
    let active = span.ok_or_else(|| differs("piece-count"))?;
    let count = compare_spans(&active, &native, frame.cut)?;
    compare_picture(
        &video.batch.oam,
        crate::source::OAM.read(&frame.current.wram).ok(),
        active.clone(),
        native.clone(),
    )
    .map_err(|slot| differs(&format!("prepared[{slot}]")))?;
    compare_picture(
        &video.memory.oam,
        Some(&frame.current.oam),
        active,
        native.clone(),
    )
    .map_err(|slot| differs(&format!("physical[{slot}]")))?;
    expected.extend(native_picture(frame.current, native, count)?);
    Ok(())
}

fn compare_spans(active: &Range<usize>, native: &Range<usize>, cut: u64) -> Result<i64, Outcome> {
    let length = |span: &Range<usize>| {
        span.end
            .checked_sub(span.start)
            .filter(|_| span.end <= OAM_SPRITES)
    };
    let difference = || Outcome::Difference {
        cut,
        field: "samus-oam.piece-count".into(),
    };
    let native_count = length(native)
        .filter(|&count| Some(count) == length(active))
        .ok_or_else(difference)?;
    i64::try_from(native_count).map_err(|_| difference())
}

fn compare_picture(
    actual: &Oam,
    expected: Option<&[u8]>,
    span: Range<usize>,
    native: Range<usize>,
) -> Result<(), usize> {
    for (slot, native_slot) in span.zip(native) {
        let observed = expected
            .and_then(|bytes| native_piece(bytes, native_slot))
            .ok_or(native_slot)?;
        if piece(actual, slot) != Some(observed) {
            return Err(native_slot);
        }
    }
    Ok(())
}

fn piece(oam: &Oam, slot: usize) -> Option<([u8; 4], u8)> {
    let entry = oam.low.get(slot)?;
    let bits = oam.high.get(slot / 4)? >> (slot % 4).wrapping_mul(2);
    Some(([entry.x, entry.y, entry.tile, entry.attributes], bits & 3))
}

fn native_piece(bytes: &[u8], slot: usize) -> Option<([u8; 4], u8)> {
    let low = bytes
        .get(slot.wrapping_mul(4)..)?
        .first_chunk::<4>()
        .copied()?;
    let bits = bytes.get(512_usize.wrapping_add(slot / 4))? >> (slot % 4).wrapping_mul(2);
    Some((low, bits & 3))
}

fn native_picture(
    record: &FrameRecord,
    slots: Range<usize>,
    count: i64,
) -> Result<[Observation; 4], Outcome> {
    let prepared = crate::source::OAM
        .read(&record.wram)
        .map_err(|_| data_failure(Some(record.index), "ordinary body prepared OAM rectangle"))?;
    if record.oam.len() != prepared.len() {
        return Err(data_failure(
            Some(record.index),
            "ordinary body physical OAM rectangle",
        ));
    }
    picture(slots, count, |slot| {
        (
            native_piece(prepared, slot),
            native_piece(&record.oam, slot),
        )
    })
}

type Piece = ([u8; 4], u8);

#[derive(serde::Serialize)]
enum BodyPicture {
    Hidden,
    Visible,
}

fn append_piece(bytes: &mut Vec<u8>, piece: Option<Piece>) {
    if let Some((low, high)) = piece {
        bytes.extend(low);
        bytes.push(high);
    }
}

fn picture(
    span: Range<usize>,
    count: i64,
    mut entries: impl FnMut(usize) -> (Option<Piece>, Option<Piece>),
) -> Result<[Observation; 4], Outcome> {
    let mut prepared = Vec::new();
    let mut physical = Vec::new();
    let body = if span.is_empty() {
        BodyPicture::Hidden
    } else {
        BodyPicture::Visible
    };
    let visible = Observation::encoded("samus-oam.visible", &body)?;
    let count = Observation::quantity("samus-oam.piece-count", count);
    for slot in span {
        let (batch, memory) = entries(slot);
        append_piece(&mut prepared, batch);
        append_piece(&mut physical, memory);
    }
    Ok([
        visible,
        count,
        Observation {
            field: "samus-oam.prepared".into(),
            bytes: prepared,
        },
        Observation {
            field: "samus-oam.physical".into(),
            bytes: physical,
        },
    ])
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ordinary_samus_strips_publish_through_restore() -> Result<(), Outcome> {
    use super::{Run, ordinary, rows::Playback, seed_controller};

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
    let strips = [
        ("upper-first", 0x6000..0x6080),
        ("upper-second", 0x6100..0x6180),
        ("lower-first", 0x6080..0x6100),
        ("lower-second", 0x6180..0x6200),
    ];
    for (_, range) in &strips {
        video.video.memory.vram.as_mut_slice()[range.clone()]
            .copy_from_slice(&seed.vram[range.clone()]);
    }
    run.production = run
        .played
        .admit((
            live.state.clone(),
            Box::new(video),
            run.production.world().cartridge.clone(),
            live.clock,
            live.progress.clone(),
        ))
        .map_err(|_| data_failure(Some(6), "ordinary Samus live strip seed"))?;
    let controller = seed_controller(&seed)?;
    let mut changed = 0_usize;
    rows.replay(
        Playback::new(seed, controller, 7..=15),
        (),
        |(), turn, _| {
            let _ = turn.advance_checked(&mut run)?;
            let current_video = &run.view()?.video.video;
            for (name, range) in &strips {
                let expected = &turn.current.vram[range.clone()];
                let actual = &current_video.memory.vram.as_slice()[range.clone()];
                compared_strip(turn.cut, name, expected, actual)?;
                changed = changed
                    .saturating_add(usize::from(&turn.previous.vram[range.clone()] != expected));
            }
            Ok(())
        },
    )?;
    assert!(changed > 0, "the native run must change a Samus strip");
    super::tests::diagnostic(format_args!(
        "ORDINARY SAMUS STRIPS row={row} cuts=7..15 changed={changed} restored=9"
    ));
    Ok(())
}

#[cfg(test)]
fn compared_strip(cut: u64, name: &str, expected: &[u16], actual: &[u16]) -> Result<(), Outcome> {
    if actual != expected {
        return Err(Outcome::Difference {
            cut,
            field: format!("ordinary-samus-strips.{name}"),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
