use core::ops::Range;

use game::state::video::{Oam, OamEntry, Video};
use oracle_record::FrameRecord;

use crate::replay::index::PlayedWindow;
use crate::replay::sprites::{SpritePicture, oam_bytes};
use crate::replay::{compare::Observation, data_failure, result::Outcome};

const DOOR_CURSOR: &str = "ridley.ordinary.door-cursor";
pub(crate) const PREPARED: &str = "ridley.ordinary.prepared-draws";
const PUBLISHED: &str = "ridley.ordinary.published-draws";
const SHADOW: Range<usize> = 0x0370..0x0590;
const LOW_BYTES: usize = 512;

fn image(field: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: field.into(),
        bytes,
    }
}

fn picture(field: &str, raw: &[u8], objects: u8) -> Result<Observation, Outcome> {
    Ok(image(field, SpritePicture::read(raw, objects)?.draws()))
}

fn produced(video: &Video, cursor: Option<usize>) -> Result<[Observation; 3], Outcome> {
    Ok([
        Observation::encoded(DOOR_CURSOR, &cursor)?,
        picture(
            PREPARED,
            &oam_bytes(&video.batch.oam),
            video.batch.registers.objects.0,
        )?,
        picture(
            PUBLISHED,
            &oam_bytes(&video.memory.oam),
            video.committed.objects.0,
        )?,
    ])
}

pub(crate) fn admit(video: &mut Video, seed: &FrameRecord) -> Result<(), Outcome> {
    let bad = || data_failure(Some(seed.index), "ordinary fight prepared OAM seed");
    let image = seed.wram.get(SHADOW).ok_or_else(bad)?;
    let (low, high) = image.split_at_checked(LOW_BYTES).ok_or_else(bad)?;
    let high_bytes = high.try_into().map_err(|_| bad())?;
    let mut prepared = Oam {
        high: high_bytes,
        ..Oam::default()
    };
    for (output, &[x, y, tile, attributes]) in prepared.low.iter_mut().zip(low.as_chunks::<4>().0) {
        *output = OamEntry {
            x,
            y,
            tile,
            attributes,
        };
    }
    video.batch.oam = prepared;
    video.memory.oam = crate::replay::landing_site::oam(seed)?;
    Ok(())
}

pub(crate) fn observations(
    record: &FrameRecord,
    expected_cursor: u8,
    video: &Video,
    door: Option<&Range<usize>>,
) -> Result<([Observation; 3], [Observation; 3]), Outcome> {
    let prepared = record
        .wram
        .get(SHADOW)
        .ok_or_else(|| data_failure(Some(record.index), PREPARED))?;
    let observed_cursor = door.filter(|span| span.len() == 8).map(|span| span.start);
    Ok((
        [
            Observation::encoded(DOOR_CURSOR, &Some(usize::from(expected_cursor)))?,
            picture(PREPARED, prepared, record.ppu.obsel)?,
            picture(PUBLISHED, &record.oam, record.ppu.obsel)?,
        ],
        produced(video, observed_cursor)?,
    ))
}

fn restored<'a>(run: &super::Run<'a>, cut: u64) -> Result<super::Run<'a>, Outcome> {
    run.restore_room(cut)
}

pub(crate) fn run(
    room: crate::replay::played::indexed::AdmittedRoom<'_, '_>,
    case: &crate::replay::index::Case,
    result: &mut crate::replay::runner::Receipt,
) -> Result<(), Outcome> {
    let Some(PlayedWindow::FightPicture { appends }) = &case.expectations.played else {
        return Err(data_failure(None, "ordinary fight picture witnesses"));
    };
    let mut continuation = None;
    room.replay(case, |run, turn, _| {
        let cut = turn.cut;
        let append = appends.iter().find(|append| append.cut == cut);
        let scope = append.map(|point| super::PictureScope::Fight(point.cursor));
        let frame = |current: &mut super::Run<'_>| {
            current.picture_scope = scope.unwrap_or(super::PictureScope::Room);
            turn.fields(current)
        };
        let video = &run.view()?.video.video;
        let held = append.map(|_| produced(video, None)).transpose()?;
        let checkpoint = if append.is_some() {
            Some(restored(run, cut)?)
        } else {
            None
        };
        let fields = frame(run)?;
        if let Some(mut saved) = checkpoint {
            let rerun = frame(&mut saved).map_err(|_| Outcome::CheckpointFailure { cut })?;
            compare_checkpoint(
                cut,
                (&rerun, &fields),
                (saved.view()?.state, run.view()?.state),
            )?;
            result.restored(1)?;
        }
        if let Some(resumed) = &mut continuation {
            let rerun = frame(resumed).map_err(|_| Outcome::CheckpointFailure { cut })?;
            compare_checkpoint(
                cut,
                (&rerun, &fields),
                (resumed.view()?.state, run.view()?.state),
            )?;
        }
        if matches!(appends.first(), Some(first) if first.cut == cut) {
            continuation = Some(restored(run, cut)?);
        }
        if let Some(value) = held {
            record_picture(result, cut, fields, &value)?;
        }
        Ok(())
    })?;
    if continuation.is_none() {
        return Err(data_failure(
            Some(case.end.cut_inclusive),
            "ordinary fight picture checkpoint",
        ));
    }
    Ok(())
}

fn compare_checkpoint(
    cut: u64,
    (rerun, fields): (&[Observation], &[Observation]),
    (restored, live): (&super::played::State, &super::played::State),
) -> Result<(), Outcome> {
    if rerun != fields || restored != live {
        return Err(Outcome::CheckpointFailure { cut });
    }
    Ok(())
}

fn record_picture(
    receipt: &mut crate::replay::runner::Receipt,
    cut: u64,
    fields: Vec<Observation>,
    held: &[Observation],
) -> Result<(), Outcome> {
    use crate::replay::readers::{ExpectedCut, FieldRole};
    let observed = ExpectedCut::select(fields, |field| match field {
        DOOR_CURSOR => Some(FieldRole::Semantic),
        PREPARED | PUBLISHED => Some(FieldRole::Output),
        _ => None,
    });
    if observed.semantic_count != 1 || observed.output_count != 2 {
        return Err(data_failure(Some(cut), "ordinary fight picture comparison"));
    }
    receipt.record(&observed, held, cut)
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ordinary_fight_image_reaches_both_native_door_cursors() {
    use std::io::Write as _;

    let index = crate::replay::index::Index::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scenarios/replay/index.toml")
            .as_path(),
    )
    .unwrap();
    let case = index
        .cases
        .iter()
        .find(|case| case.id.0 == "ridley/ordinary-picture")
        .unwrap();
    let result = crate::replay::run(case, &super::tests::sources());
    assert_eq!(result.outcome, Outcome::Pass, "{result:#?}");
    assert_eq!(result.counts.cuts, 2);
    assert_eq!(result.counts.restorations, 2);
    assert_eq!(result.counts.null_cuts, 0);
    writeln!(
        std::io::stdout().lock(),
        "{} {:?} {}",
        result.id.0,
        result.counts,
        result.observation_sha256,
    )
    .unwrap();
}

#[test]
fn hidden_entries_and_spare_slots_do_not_change_the_fight_picture() {
    let mut oam = Oam::default();
    for sprite in &mut oam.low {
        sprite.y = game::exact::oam::HIDDEN_Y;
    }
    oam.low[0].y = 12;
    oam.low[0].tile = 6;
    oam.low[2].y = 12;
    let shown = |sprites: &Oam| picture(PUBLISHED, &oam_bytes(sprites), 0).unwrap();
    let expected = shown(&oam);
    oam.low[1].attributes ^= 0x40;
    oam.low.swap(0, 1);
    assert_eq!(shown(&oam), expected);
    oam.low.swap(1, 2);
    assert_ne!(shown(&oam), expected);
    oam.low.swap(1, 2);
    oam.low[1].x = 3;
    assert_ne!(shown(&oam), expected);
}
