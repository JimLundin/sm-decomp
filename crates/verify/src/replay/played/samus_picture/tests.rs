use super::{
    OAM_SPRITES, Oam, Observation, Outcome, Range, compare_picture, compare_spans, native_picture,
};

#[test]
fn samus_picture_counts_valid_spans_and_rejects_invalid_pairs() {
    assert_eq!(
        compare_spans(&(0..0), &(OAM_SPRITES..OAM_SPRITES), 20),
        Ok(0)
    );
    let full = 0..OAM_SPRITES;
    assert_eq!(compare_spans(&full, &full, 20), Ok(128));
    assert_eq!(compare_spans(&(3..4), &(1..2), 20), Ok(1));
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
    let native = crate::source::OAM.read(&record.wram).unwrap();
    assert!(native.iter().all(|&byte| byte == 0));
    record.oam[0] = 7;
    for (span, count) in [(0..0, 0), (0..OAM_SPRITES, 128)] {
        let verified = compare_spans(&span, &span, 20).unwrap();
        let [_, pieces, prepared, physical] = native_picture(&record, span, verified).unwrap();
        assert_eq!(
            pieces,
            Observation::quantity("samus-oam.piece-count", count)
        );
        assert_eq!(prepared.bytes.len(), usize::try_from(count).unwrap() * 5);
        assert_eq!(prepared.bytes.first(), (count > 0).then_some(&0));
        assert_eq!(physical.bytes.first(), (count > 0).then_some(&7));
    }
}

#[test]
fn samus_picture_reports_the_first_different_native_slot() {
    let mut oam = Oam::default();
    oam.low[0].x = 1;
    oam.low[1].x = 1;
    let native = [0; 544];
    assert_eq!(compare_picture(&oam, Some(&native), 0..2, 3..5), Err(3));
}
