use oracle_record::{Cut, FrameRecord};
use render::light::{Level, ScreenLight};

use super::{PREPARING, enemy_tiles_written, source};

fn mirror(value: u8) -> Vec<u8> {
    std::iter::repeat_n(0, 0x51)
        .chain([value])
        .chain(std::iter::repeat_n(0, 0x100 - 0x52))
        .collect()
}

#[test]
fn the_brightness_mirror_reads_as_a_level_and_whether_the_screen_is_blanked() {
    let read = |value| super::brightness(&mirror(value)).ok();
    assert_eq!(read(0x80), Some(ScreenLight::Blank(Level::BLACK)));
    assert_eq!(read(0x0F), Some(ScreenLight::FULL));
    assert_eq!(read(0x8F), Some(ScreenLight::Blank(Level::FULL)));
    assert_eq!(
        read(0x1F),
        Some(ScreenLight::FULL),
        "the bits between drive nothing"
    );
}

#[test]
fn the_brightness_observation_keeps_the_text_the_baseline_digests_hold() {
    assert_eq!(
        super::brightness_text(ScreenLight::Blank(Level::BLACK)),
        "Brightness { level: Level(0), blanking: Blanked }"
    );
    assert_eq!(
        super::brightness_text(ScreenLight::FULL),
        "Brightness { level: Level(15), blanking: Shown }"
    );
}

fn timing_at(cuts: [u64; 8]) -> super::Preparation {
    use super::Readiness;
    super::Preparation {
        row: "arrival".to_owned(),
        work: cuts
            .into_iter()
            .zip([
                Readiness::StandardBackground,
                Readiness::StandardObjectsFinished,
                Readiness::BeamGraphics,
                Readiness::RoomEffects,
                Readiness::FinalMusicWait,
                Readiness::EnemyGraphics,
                Readiness::EnemyActors,
                Readiness::Ready,
            ])
            .map(|(cut, readiness)| super::CutWork { cut, readiness })
            .collect(),
    }
}

fn arrival_timing() -> super::Preparation {
    timing_at([1, 2, 3, 4, 5, 7, 8, 9])
}

#[test]
fn preparation_reads_the_work_at_its_row_cuts() {
    use super::Readiness;
    let timing = arrival_timing();
    assert_eq!(
        timing.at(super::RowLocation::new("arrival", 6), 16),
        Ok(Readiness::NotYet)
    );
    assert_eq!(
        timing.at(super::RowLocation::new("arrival", 7), 17),
        Ok(Readiness::EnemyGraphics)
    );
    assert_eq!(
        timing.at(super::RowLocation::new("other", 7), 17),
        Err(super::Outcome::Unsupported {
            cut: Some(17),
            dependency: "room preparation timing for other".into(),
        })
    );
}

#[test]
fn preparation_requires_each_kind_of_work_on_ordered_distinct_cuts() {
    use super::{PreparationFault, Readiness};
    let timing = arrival_timing();
    assert_eq!(timing.fault(), None);
    for (
        index,
        &super::CutWork {
            readiness: removed, ..
        },
    ) in timing.work.iter().enumerate()
    {
        let without = super::Preparation {
            row: timing.row.clone(),
            work: timing
                .work
                .iter()
                .take(index)
                .chain(timing.work.iter().skip(index + 1))
                .copied()
                .collect(),
        };
        let expected = if removed == Readiness::Ready {
            PreparationFault::Unfinished
        } else {
            PreparationFault::Missing(removed)
        };
        assert_eq!(without.fault(), Some(expected));
    }
    assert_eq!(
        timing_at([1, 3, 2, 4, 5, 7, 8, 9]).fault(),
        Some(PreparationFault::Unordered)
    );
    assert_eq!(
        timing_at([1, 1, 3, 4, 5, 7, 8, 9]).fault(),
        Some(PreparationFault::Unordered)
    );
}

const ENEMY_SOURCE: usize = 0x0e7c;
const ENEMY_DESTINATION: usize = 0x0e7e;

fn write_word(record: &mut FrameRecord, offset: usize, value: u16) {
    let word = record
        .wram
        .get_mut(offset..)
        .and_then(|tail| tail.first_chunk_mut::<2>())
        .expect("fixture word fits");
    word.copy_from_slice(&value.to_le_bytes());
}

struct EnemyUpload {
    previous: FrameRecord,
    current: FrameRecord,
}

fn enemy_upload_records(prior: u16, next: u16) -> EnemyUpload {
    use oracle_record::{Nmi, NmiKind, PadPoll, lsnes};

    let mut previous = lsnes::blank();
    let mut current = FrameRecord {
        cut: Cut::NmiReturn(Nmi {
            kind: NmiKind::Requested,
            interrupted_pc: 0,
            pad_poll: PadPoll::Skipped,
        }),
        ..lsnes::blank()
    };
    write_word(
        &mut previous,
        usize::from(source::GAME_STATE.offset),
        PREPARING,
    );
    write_word(&mut previous, ENEMY_SOURCE, prior);
    write_word(&mut current, ENEMY_SOURCE, next);
    EnemyUpload { previous, current }
}

struct UploadCase {
    prior: u16,
    next: u16,
    destination: u16,
    uploaded: Option<usize>,
}

const UPLOAD_CASES: &[UploadCase] = &[
    UploadCase {
        prior: 0,
        next: 0x7000,
        destination: 0x6c00,
        uploaded: None,
    },
    UploadCase {
        prior: 0,
        next: 0x7800,
        destination: 0x7000,
        uploaded: Some(0x400),
    },
    UploadCase {
        prior: 0x7000,
        next: 0x7800,
        destination: 0x7000,
        uploaded: None,
    },
    UploadCase {
        prior: 0x7800,
        next: 0x8000,
        destination: 0x7400,
        uploaded: Some(0x800),
    },
    UploadCase {
        prior: 0x8800,
        next: 0x9001,
        destination: 0x7c00,
        uploaded: None,
    },
    UploadCase {
        prior: 0x9000,
        next: 0x9800,
        destination: 0x8000,
        uploaded: Some(0x1400),
    },
    UploadCase {
        prior: 0x9000,
        next: 0x9800,
        destination: 0x7fff,
        uploaded: None,
    },
    UploadCase {
        prior: 0x9800,
        next: 0xa000,
        destination: 0x8400,
        uploaded: None,
    },
];

#[test]
fn enemy_tiles_written_checks_both_edges_of_the_native_upload() {
    for &UploadCase {
        prior,
        next,
        destination: dest,
        uploaded,
    } in UPLOAD_CASES
    {
        let EnemyUpload {
            previous,
            mut current,
        } = enemy_upload_records(prior, next);
        write_word(&mut current, ENEMY_DESTINATION, dest);
        assert_eq!(enemy_tiles_written(&previous, &current), Ok(uploaded));
    }
}

#[test]
fn enemy_upload_requires_a_native_destination_word() {
    let EnemyUpload {
        previous,
        current: complete,
    } = enemy_upload_records(0x9000, 0x9800);
    let current = FrameRecord {
        wram: complete.wram.get(..ENEMY_DESTINATION).unwrap().into(),
        ..complete
    };
    assert_eq!(
        enemy_tiles_written(&previous, &current),
        Err(super::data_failure(None, "ENEMY_TILE_DESTINATION"))
    );
}
