use game::state::video::OamEntry;
use oracle_record::{FrameRecord, lsnes};

use super::{
    BodyPicture, OAM_SPRITES, Oam, Observation, Outcome, PairedSpans, Range, compare_picture,
    compare_spans, native_picture,
};

#[test]
fn samus_picture_accepts_valid_span_pairs() {
    assert_eq!(
        compare_spans(&(0..0), &(OAM_SPRITES..OAM_SPRITES), 20),
        Ok(PairedSpans {
            active: 0,
            native: OAM_SPRITES,
            pieces: 0,
        })
    );
    let full = 0..OAM_SPRITES;
    assert_eq!(
        compare_spans(&full, &full, 20),
        Ok(PairedSpans {
            active: 0,
            native: 0,
            pieces: OAM_SPRITES,
        })
    );
    assert_eq!(
        compare_spans(&(3..4), &(1..2), 20),
        Ok(PairedSpans {
            active: 3,
            native: 1,
            pieces: 1,
        })
    );
}

#[test]
fn samus_picture_rejects_invalid_span_pairs() {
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
    let record = FrameRecord {
        oam: std::iter::once(7)
            .chain(std::iter::repeat_n(0, 511))
            .chain([0b11_10_01_00])
            .chain(std::iter::repeat_n(0, 31))
            .collect(),
        ..lsnes::blank()
    };
    let [hidden, empty, empty_prepared, empty_physical] = native_picture(&record, 0..0).unwrap();
    assert_eq!(
        hidden,
        Observation::encoded("samus-oam.visible", &BodyPicture::Hidden).unwrap()
    );
    assert_eq!(empty, Observation::quantity("samus-oam.piece-count", 0));
    assert_eq!(empty_prepared.bytes.len(), 0);
    assert_eq!(empty_physical.bytes.len(), 0);

    let [visible, full, prepared, physical] = native_picture(&record, 0..OAM_SPRITES).unwrap();
    assert_eq!(
        visible,
        Observation::encoded("samus-oam.visible", &BodyPicture::Visible).unwrap()
    );
    assert_eq!(full, Observation::quantity("samus-oam.piece-count", 128));
    assert_eq!(prepared.bytes.len(), 640);
    assert_eq!(physical.bytes.len(), 640);
    assert_eq!(prepared.bytes.first(), Some(&0));
    assert_eq!(physical.bytes.first(), Some(&7));
    let high: Vec<u8> = physical
        .bytes
        .iter()
        .skip(4)
        .step_by(5)
        .take(4)
        .copied()
        .collect();
    assert_eq!(high, [0, 1, 2, 3]);
}

#[test]
fn samus_picture_reports_the_first_different_native_slot() {
    let entry = OamEntry {
        x: 1,
        ..OamEntry::default()
    };
    let oam = Oam {
        low: [entry; OAM_SPRITES],
        ..Oam::default()
    };
    let native = [0; 544];
    assert_eq!(
        compare_picture(
            &oam,
            Some(&native),
            PairedSpans {
                active: 0,
                native: 3,
                pieces: 2,
            },
        ),
        Err(3)
    );
}
