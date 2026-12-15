use core::ops::Range;

use game::state::video::{Oam, OamEntry, Video};
use oracle_record::FrameRecord;

use crate::replay::index::PlayedWindow;
use crate::replay::{compare::Observation, data_failure, result::Outcome};

pub(super) const DOOR_CURSOR: &str = "ridley.ordinary.door-cursor";
pub(super) const PREPARED: &str = "ridley.ordinary.prepared-oam";
pub(super) const PHYSICAL: &str = "ridley.ordinary.physical-oam";
const SHADOW: Range<usize> = 0x0370..0x0590;
const LOW_BYTES: usize = 512;

fn image(field: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: field.into(),
        bytes,
    }
}

fn packed(oam: &Oam) -> Vec<u8> {
    oam.low
        .iter()
        .flat_map(|entry| [entry.x, entry.y, entry.tile, entry.attributes])
        .chain(oam.high)
        .collect()
}

pub(super) fn admit(video: &mut Video, seed: &FrameRecord) -> Result<(), Outcome> {
    let bad = || data_failure(Some(seed.index), "ordinary fight prepared OAM seed");
    let image = seed.wram.get(SHADOW).ok_or_else(bad)?;
    let (low, high) = image.split_at_checked(LOW_BYTES).ok_or_else(bad)?;
    let high = high.try_into().map_err(|_| bad())?;
    let mut prepared = Oam {
        high,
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

pub(super) fn append_observations(
    record: &FrameRecord,
    expected_cursor: u8,
    video: &Video,
    door: Option<&Range<usize>>,
    (expected, actual): (&mut Vec<Observation>, &mut Vec<Observation>),
) -> Result<(), Outcome> {
    let prepared = record
        .wram
        .get(SHADOW)
        .ok_or_else(|| data_failure(Some(record.index), PREPARED))?;
    let cursor = |start: i64| Observation::quantity(DOOR_CURSOR, start);
    let observed_cursor = door
        .filter(|span| span.len() == 8)
        .and_then(|span| i64::try_from(span.start).ok())
        .unwrap_or(-1);
    expected.extend([
        cursor(i64::from(expected_cursor)),
        image(PREPARED, prepared.to_vec()),
        image(PHYSICAL, record.oam.to_vec()),
    ]);
    actual.extend([
        cursor(observed_cursor),
        image(PREPARED, packed(&video.batch.oam)),
        image(PHYSICAL, packed(&video.memory.oam)),
    ]);
    Ok(())
}

fn restored<'a>(run: &super::Run<'a>, cut: u64) -> Result<super::Run<'a>, Outcome> {
    let failed = || Outcome::CheckpointFailure { cut };
    let mut restored = run.clone();
    let state = &mut restored.state;
    let ridley = state.station.ridley.as_mut().ok_or_else(failed)?;
    let clock = canonical::to_bytes(&ridley.wings);
    ridley.wings = canonical::from_bytes(&clock).map_err(|_| failed())?;
    let camera = canonical::to_bytes(&state.camera);
    state.camera = canonical::from_bytes(&camera).map_err(|_| failed())?;
    let view = &mut state.passage.room.entry.view;
    let encoded_view = canonical::to_bytes(view);
    *view = canonical::from_bytes(&encoded_view).map_err(|_| failed())?;
    let video = state.room_video.picture_checkpoint();
    *state.room_video.video = Video::default();
    state
        .room_video
        .restore_picture(&video)
        .map_err(|_| failed())?;
    if state != &run.state {
        return Err(failed());
    }
    Ok(restored)
}

pub(super) fn run(
    mut room: crate::replay::played::indexed::AdmittedRoom<'_, '_>,
    case: &crate::replay::index::Case,
    result: &mut crate::replay::runner::Receipt,
) -> Result<(), Outcome> {
    let Some(PlayedWindow::FightPicture { appends }) = &case.expectations.played else {
        return Err(data_failure(None, "ordinary fight picture witnesses"));
    };
    admit(&mut room.run.state.room_video.video, &room.seed)?;
    let mut continuation = None;
    room.replay(case, |run, turn, _| {
        let cut = turn.cut;
        let append = appends.iter().find(|append| append.cut == cut);
        let scope = append.map(|point| super::PictureScope::Fight(point.cursor));
        let frame = |run: &mut super::Run<'_>| {
            run.picture_scope = scope.unwrap_or(super::PictureScope::Room);
            turn.fields(run)
        };
        let held = append.map(|_| {
            let video = &run.state.room_video.video;
            [
                Observation::quantity(DOOR_CURSOR, -1),
                image(PREPARED, packed(&video.batch.oam)),
                image(PHYSICAL, packed(&video.memory.oam)),
            ]
        });
        let fields = frame(run)?;
        if let Some(checkpoint) = &mut continuation {
            let rerun = frame(checkpoint).map_err(|_| Outcome::CheckpointFailure { cut })?;
            compare_checkpoint(cut, (&rerun, &fields), (&checkpoint.state, &run.state))?;
        }
        if matches!(appends.first(), Some(first) if first.cut == cut) {
            continuation = Some(restored(run, cut)?);
        }
        if let Some(held) = held {
            record_picture(result, cut, fields, &held)?;
        }
        Ok(())
    })?;
    if continuation.is_none() {
        return Err(data_failure(
            Some(case.end.cut_inclusive),
            "ordinary fight picture checkpoint",
        ));
    }
    result.restored(1)?;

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
        PREPARED | PHYSICAL => Some(FieldRole::Output),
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
    assert_eq!(result.counts.restorations, 1);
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
