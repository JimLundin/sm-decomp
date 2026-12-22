use super::{
    OAM_SPRITES, Oam, Observation, Outcome, Range, compare_picture, compare_spans, native_picture,
};

#[test]
fn samus_picture_accepts_valid_spans_and_rejects_invalid_pairs() {
    assert_eq!(
        compare_spans(&(0..0), &(OAM_SPRITES..OAM_SPRITES), 20),
        Ok(())
    );
    let full = 0..OAM_SPRITES;
    assert_eq!(compare_spans(&full, &full, 20), Ok(()));
    assert_eq!(compare_spans(&(3..4), &(1..2), 20), Ok(()));
    let reversed = Range { start: 3, end: 2 };
    let beyond = OAM_SPRITES..usize::MAX;
    for (active, native) in [
        (0..1, 0..2),
        (reversed.clone(), 0..0),
        (0..0, reversed),
        (beyond.clone(), beyond),
    ] {
        assert_eq!(
            compare_spans(&active, &native, 20),
            Err(Outcome::Difference {
                cut: 20,
                field: "samus-oam.piece-count".into(),
            })
        );
    }
}

#[test]
fn samus_picture_observes_native_counts_and_bytes() {
    let mut record = oracle_record::lsnes::blank();
    record.oam[0] = 7;
    let [_, empty, empty_prepared, empty_physical] = native_picture(&record, 0..0).unwrap();
    assert_eq!(empty, Observation::quantity("samus-oam.piece-count", 0));
    assert_eq!(empty_prepared.bytes.len(), 0);
    assert_eq!(empty_physical.bytes.len(), 0);

    let [_, full, prepared, physical] = native_picture(&record, 0..OAM_SPRITES).unwrap();
    assert_eq!(full, Observation::quantity("samus-oam.piece-count", 128));
    assert_eq!(prepared.bytes.len(), 640);
    assert_eq!(physical.bytes.len(), 640);
    assert_eq!(prepared.bytes.first(), Some(&0));
    assert_eq!(physical.bytes.first(), Some(&7));
}

#[test]
fn samus_picture_reports_the_first_different_native_slot() {
    let mut oam = Oam::default();
    oam.low[0].x = 1;
    oam.low[1].x = 1;
    let native = [0; 544];
    assert_eq!(compare_picture(&oam, Some(&native), 0..2, 3..5), Err(3));
}
