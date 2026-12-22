use oracle_record::{Cut, FrameRecord};
use render::light::{Level, ScreenLight};

use super::{PREPARING, enemy_tiles_written, source};

fn mirror(value: u8) -> Vec<u8> {
    let mut wram = Vec::from_iter(std::iter::repeat_n(0, 0x100));
    wram[0x51] = value;
    wram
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

#[test]
fn preparation_requires_each_kind_of_work_on_ordered_distinct_cuts() {
    use super::{Preparation, Readiness};
    let mut timing = Preparation {
        row: "arrival".to_owned(),
        work: vec![
            (1, Readiness::StandardBackground),
            (2, Readiness::StandardObjectsFinished),
            (3, Readiness::BeamGraphics),
            (4, Readiness::RoomEffects),
            (5, Readiness::FinalMusicWait),
            (7, Readiness::EnemyGraphics),
            (8, Readiness::EnemyActors),
            (9, Readiness::Ready),
        ],
    };
    assert!(timing.valid());
    assert_eq!(timing.at(("arrival", 6), 16), Ok(Readiness::NotYet));
    assert!(matches!(
        timing.at(("other", 7), 17),
        Err(super::Outcome::Unsupported { cut: Some(17), .. })
    ));
    for index in 0..timing.work.len() {
        let saved = timing.work.remove(index);
        assert!(!timing.valid());
        timing.work.insert(index, saved);
    }
    timing.work.swap(1, 2);
    assert!(!timing.valid());
    timing.work.swap(1, 2);
    timing.work[1].0 = timing.work[0].0;
    assert!(!timing.valid());
}

#[test]
fn enemy_tiles_written_checks_both_edges_of_the_native_upload() {
    use oracle_record::{Nmi, NmiKind, PadPoll, lsnes};

    let mut previous = lsnes::blank();
    let mut current = lsnes::blank();
    let write = |record: &mut FrameRecord, offset: usize, value: u16| {
        record.wram[offset..][..2].copy_from_slice(&value.to_le_bytes());
    };
    write(
        &mut previous,
        usize::from(source::GAME_STATE.offset),
        PREPARING,
    );
    current.cut = Cut::NmiReturn(Nmi {
        kind: NmiKind::Requested,
        interrupted_pc: 0,
        pad_poll: PadPoll::Skipped,
    });

    for (prior, next, dest, uploaded) in [
        (0, 0x7000, 0x6c00, None),
        (0, 0x7800, 0x7000, Some(0x400)),
        (0x7000, 0x7800, 0x7000, None),
        (0x7800, 0x8000, 0x7400, Some(0x800)),
        (0x8800, 0x9001, 0x7c00, None),
        (0x9000, 0x9800, 0x8000, Some(0x1400)),
        (0x9000, 0x9800, 0x7fff, None),
        (0x9800, 0xa000, 0x8400, None),
    ] {
        write(&mut previous, 0x0e7c, prior);
        write(&mut current, 0x0e7c, next);
        write(&mut current, 0x0e7e, dest);
        assert_eq!(enemy_tiles_written(&previous, &current), Ok(uploaded));
    }

    current.wram = current.wram[..0x0e7e].into();
    write(&mut current, 0x0e7c, 0x9800);
    assert_eq!(
        enemy_tiles_written(&previous, &current),
        Err(super::data_failure(None, "ENEMY_TILE_DESTINATION"))
    );
}
