use super::{Pad, Row, Sha256, Sources};
use crate::lock::{FrameCount, Lock};
use std::path::{Path, PathBuf};

#[test]
fn a_row_reads_the_pinned_native_seed_and_pads_without_movies() {
    const FORMAT2_TEXT: &str = include_str!("../../../verify/src/lock/format2.toml");
    let lock = Lock::parse(FORMAT2_TEXT).expect("the fixture parses");
    let fixture_row = lock.rows.into_iter().next().expect("the fixture has a row");
    let bundle = std::env::temp_dir().join(format!("oracle-corpus-sources-{}", std::process::id()));
    let state = b"synthetic native state";
    let words = b"0012=3400\n";
    let pads = b"0000\n0001\n";
    let pad_path = write_bundle(&bundle, state, words, pads);
    let row = Row {
        seed_record: Some(Sha256::of(state)),
        seed_words: Some(Sha256::of(words)),
        pads: Sha256::of(pads),
        frames: FrameCount(1),
        ..fixture_row
    };

    let sources = Sources::read(&bundle, &row).unwrap();
    assert_eq!(sources.pads, [Pad(0), Pad(1)]);
    let seed = sources.seed.unwrap();
    assert_eq!(seed.words.first().expect("a seed word").offset, 0x12);

    let two_frames = Row {
        frames: FrameCount(2),
        ..row.clone()
    };
    assert_eq!(
        read_error(&bundle, &two_frames).as_deref(),
        Some(
            format!(
                "not run: {}: expected 2 frames and a preview pad, got 2 pads",
                pad_path.display()
            )
            .as_str()
        )
    );
    check_pin_refusals(&bundle, &row, pads);
    std::fs::remove_dir_all(bundle).unwrap();
}

fn read_error(bundle: &Path, row: &Row) -> Option<String> {
    Sources::read(bundle, row)
        .err()
        .map(|error| error.to_string())
}

fn check_pin_refusals(bundle: &Path, row: &Row, pads: &[u8]) {
    let seed_dir = bundle.join("seeds/capture-a");
    let pad_path = bundle.join("pads").join("row-alpha.pads");
    let words_path = seed_dir.join("0003.words");
    std::fs::write(&pad_path, b"0000\n0002\n").unwrap();
    assert_eq!(
        read_error(bundle, row).as_deref(),
        Some("not run: Pads pin differs from the lock")
    );
    std::fs::write(&pad_path, pads).unwrap();
    std::fs::remove_file(&words_path).unwrap();
    assert_eq!(
        read_error(bundle, row).as_deref(),
        Some("not run: SeedWords pin differs from the lock")
    );
    std::fs::write(seed_dir.join("0003.lss"), b"another state").unwrap();
    assert_eq!(
        read_error(bundle, row).as_deref(),
        Some("not run: Seed pin differs from the lock")
    );
}

fn write_bundle(bundle: &Path, state: &[u8], words: &[u8], pads: &[u8]) -> PathBuf {
    let seed_dir = bundle.join("seeds/capture-a");
    let pads_dir = bundle.join("pads");
    std::fs::create_dir_all(&seed_dir).unwrap();
    std::fs::create_dir_all(&pads_dir).unwrap();
    let pad_path = pads_dir.join("row-alpha.pads");
    let words_path = seed_dir.join("0003.words");
    std::fs::write(seed_dir.join("0003.lss"), state).unwrap();
    std::fs::write(&words_path, words).unwrap();
    std::fs::write(&pad_path, pads).unwrap();
    pad_path
}
