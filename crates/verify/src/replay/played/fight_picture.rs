use core::ops::Range;

use game::state::video::{Oam, ObjectSelect, Video};
use oracle_record::FrameRecord;

use crate::replay::index::PlayedWindow;
use crate::replay::sprites::{SpritePicture, oam_bytes};
use crate::replay::{
    compare::{Observation, ObservationLanes},
    data_failure,
    result::Outcome,
};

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
    let ObjectSelect(prepared_objects) = video.batch.registers.objects;
    let ObjectSelect(published_objects) = video.committed.objects;
    Ok([
        Observation::encoded(DOOR_CURSOR, &cursor)?,
        picture(PREPARED, &oam_bytes(&video.batch.oam), prepared_objects)?,
        picture(PUBLISHED, &oam_bytes(&video.memory.oam), published_objects)?,
    ])
}

pub(crate) fn admit(video: &mut Video, seed: &FrameRecord) -> Result<(), Outcome> {
    let bad = || data_failure(Some(seed.index), "ordinary fight prepared OAM seed");
    let image = seed.wram.get(SHADOW).ok_or_else(bad)?;
    let (low, high) = image.split_at_checked(LOW_BYTES).ok_or_else(bad)?;
    let high_bytes = high.try_into().ok().ok_or_else(bad)?;
    let prepared = Oam {
        high: high_bytes,
        low: crate::replay::sprites::oam_low(low).ok_or_else(bad)?,
    };
    video.batch.stage_oam(&prepared);
    video
        .memory
        .show_oam(crate::replay::landing_site::oam(seed)?);
    Ok(())
}

pub(crate) fn observations(
    record: &FrameRecord,
    expected_cursor: u8,
    video: &Video,
    door: Option<&Range<usize>>,
) -> Result<ObservationLanes<[Observation; 3]>, Outcome> {
    let prepared = record
        .wram
        .get(SHADOW)
        .ok_or_else(|| data_failure(Some(record.index), PREPARED))?;
    let observed_cursor = door.filter(|span| span.len() == 8).map(|span| span.start);
    Ok(ObservationLanes {
        expected: [
            Observation::encoded(DOOR_CURSOR, &Some(usize::from(expected_cursor)))?,
            picture(PREPARED, prepared, record.ppu.obsel)?,
            picture(PUBLISHED, &record.oam, record.ppu.obsel)?,
        ],
        actual: produced(video, observed_cursor)?,
    })
}

struct HeldPicture {
    scope: super::PictureScope,
    observations: [Observation; 3],
}

impl HeldPicture {
    fn read(video: &Video, cursor: u8) -> Result<Self, Outcome> {
        Ok(Self {
            scope: super::PictureScope::Fight(cursor),
            observations: produced(video, None)?,
        })
    }
}

pub(crate) fn run(
    room: crate::replay::played::indexed::AdmittedRoom,
    case: &crate::replay::index::Case<crate::replay::index::Borrowed>,
    result: &mut crate::replay::runner::Receipt,
) -> Result<(), Outcome> {
    let Some(PlayedWindow::FightPicture { appends }) = &case.expectations.played else {
        return Err(data_failure(None, "ordinary fight picture witnesses"));
    };
    let mut continuation = None;
    let crate::replay::played::indexed::RoomPlayback {
        mut run,
        mut rows,
        playback,
    } = crate::replay::played::indexed::RoomPlayback::new(room, case.end.cut_inclusive);
    let mut replay = crate::replay::played::rows::Replay::new(playback);
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut)?;
        let held = fight_cut(
            &mut run,
            continuation.as_mut(),
            FightCut { appends, turn, cut },
            result,
        )?;
        if matches!(appends.first(), Some(first) if first.cut == cut) {
            continuation = Some(run.restore_room(cut)?);
        }
        if let Some(HeldFields { fields, picture }) = held {
            record_picture(result, cut, fields, &picture.observations)?;
        }
    }
    match continuation {
        None => Err(data_failure(
            Some(case.end.cut_inclusive),
            "ordinary fight picture checkpoint",
        )),
        Some(_) => Ok(()),
    }
}

struct HeldFields {
    fields: Vec<Observation>,
    picture: HeldPicture,
}

struct FightCut<'a> {
    appends: &'a [crate::replay::index::DoorAppend; 2],
    turn: &'a super::rows::Turn,
    cut: u64,
}

fn fight_cut(
    run: &mut super::Run,
    continuation: Option<&mut super::Run>,
    FightCut { appends, turn, cut }: FightCut<'_>,
    result: &mut crate::replay::runner::Receipt,
) -> Result<Option<HeldFields>, Outcome> {
    let append = appends.iter().find(|append| append.cut == cut);
    let video = &run.view()?.video.video;
    let held = append
        .map(|point| HeldPicture::read(video, point.cursor))
        .transpose()?;
    let scope = match &held {
        Some(picture) => picture.scope,
        None => super::PictureScope::Room,
    };
    let checkpoint = match held {
        Some(_) => Some(run.restore_room(cut)?),
        None => None,
    };
    let fields = scoped_fields(run, scope, turn)?;
    if let Some(mut saved) = checkpoint {
        let _rerun = resumed_kept(&mut saved, run, turn, &fields)?;
        result.restored(1)?;
    }
    if let Some(resumed) = continuation {
        let _rerun = resumed_kept(resumed, run, turn, &fields)?;
    }
    Ok(held.map(|picture| HeldFields { fields, picture }))
}

fn scoped_fields(
    current: &mut super::Run,
    scope: super::PictureScope,
    turn: &super::rows::Turn,
) -> Result<Vec<Observation>, Outcome> {
    current.scope_pictures(scope);
    turn.fields(current)
}

fn resumed_kept(
    resumed: &mut super::Run,
    live: &super::Run,
    turn: &super::rows::Turn,
    fields: &[Observation],
) -> Result<Vec<Observation>, Outcome> {
    let cut = turn.cut;
    let rerun = scoped_fields(resumed, live.picture_scope, turn)
        .map_err(|_| Outcome::CheckpointFailure { cut })?;
    let restored = resumed.view()?.state;
    checkpoint_kept(rerun, fields, [restored, live.view()?.state], cut)
}

fn checkpoint_kept(
    rerun: Vec<Observation>,
    fields: &[Observation],
    [restored, live]: [&game::production::played::State; 2],
    cut: u64,
) -> Result<Vec<Observation>, Outcome> {
    if rerun == fields && restored == live {
        Ok(rerun)
    } else {
        Err(Outcome::CheckpointFailure { cut })
    }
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
        Err(data_failure(Some(cut), "ordinary fight picture comparison"))
    } else {
        receipt.record(&observed, held, cut)
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ordinary_fight_image_reaches_both_native_door_cursors() {
    use std::io::Write;

    let index = crate::replay::index::Index::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scenarios/replay/index.toml")
            .as_path(),
    )
    .unwrap();
    let case = index
        .cases
        .iter()
        .find(|case| case.id.as_str() == "ridley/ordinary-picture")
        .unwrap();
    let result = crate::replay::run(case, &index.operations, &super::tests::sources());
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
    use game::state::video::{OAM_SPRITES, OamEntry};
    let hidden = OamEntry {
        y: game::exact::sprites::HIDDEN_Y,
        ..OamEntry::default()
    };
    let shown = |first: [OamEntry; 3]| {
        let low: Vec<OamEntry> = first
            .into_iter()
            .chain(std::iter::repeat_n(hidden, OAM_SPRITES - 3))
            .collect();
        let sprites = Oam {
            low: low.try_into().expect("the fight OAM holds every sprite"),
            ..Oam::default()
        };
        picture(PUBLISHED, &oam_bytes(&sprites), 0).unwrap()
    };
    let tiled = OamEntry {
        y: 12,
        tile: 6,
        ..OamEntry::default()
    };
    let plain = OamEntry {
        y: 12,
        ..OamEntry::default()
    };
    let flipped = OamEntry {
        attributes: 0x40,
        ..hidden
    };
    let expected = shown([tiled, hidden, plain]);
    assert_eq!(shown([flipped, tiled, plain]), expected);
    assert_ne!(shown([flipped, plain, tiled]), expected);
    assert_ne!(
        shown([flipped, OamEntry { x: 3, ..tiled }, plain]),
        expected
    );
}
