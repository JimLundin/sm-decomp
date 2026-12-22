use super::*;
use crate::lock::Start;
use std::fmt::Write as _;
use std::num::TryFromIntError;

const SHA: &str = "36f9967524b6959d84129fe8fc770ce83127c08b51bfaf8dd066208e9383a172";
const LSNES: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const SERVER: &str = "2222222222222222222222222222222222222222222222222222222222222222";

fn frame(index: u64) -> Result<FrameRecord, TryFromIntError> {
    let count = u8::try_from(index % 251)?;
    // One byte stores the hundred-frame group, so the last valid index is 25,599.
    let group = u8::try_from(index / 100)?;
    let mut wram = vec![0x55; 0x400];
    if let Some(byte) = wram.get_mut(0x123) {
        *byte = count;
    }
    if let Some(byte) = wram.get_mut(0x200) {
        *byte = group;
    }
    let mut vram: Box<[u16]> = (0..0x100).collect();
    if let Some(word) = vram.get_mut(0x40) {
        *word = u16::from(count);
    }
    Ok(FrameRecord::fixture(index, wram, vram, 0x20))
}

fn row(frames: u64) -> Option<Row> {
    Some(Row {
        id: RowId("lean-tier".to_owned()),
        start: Start::PowerOn,
        seed_record: None,
        seed_words: None,
        pads: Sha256::try_from(SHA).ok()?,
        frames: FrameCount(frames),
    })
}

fn lean_tier(root: &Path, row: &Row, frames: u64) -> std::io::Result<()> {
    let directory = root.join(&row.id.0);
    std::fs::create_dir_all(&directory)?;
    let mut records = Vec::new();
    let mut memories = lean::Memories::default();
    let mut index = format!(
        "{LEAN_HEAD}\nrow {}\nseed_record -\nseed_words -\npads {SHA}\nframes {frames}\nlsnes {LSNES}\nserver {SERVER}\n# frame offset length cut\n",
        row.id.0
    );
    for number in 0..frames {
        let offset = records.len();
        lean::encode(
            &frame(number).map_err(std::io::Error::other)?,
            &mut memories,
            lean::MemoryRecord::at(number),
            &mut records,
        )
        .map_err(std::io::Error::other)?;
        let length = records.len().saturating_sub(offset);
        let _ = writeln!(index, "{number} {offset} {length} V");
    }
    std::fs::write(directory.join(FILES.1), records)?;
    std::fs::write(directory.join(FILES.0), index)
}

fn check_frame(read: &FrameRecord, index: u64) {
    let expected = frame(index).expect("the generated frame fits");
    assert_eq!(read.index, expected.index);
    assert_eq!(read.wram, expected.wram, "frame {index}");
    assert_eq!(read.vram, expected.vram, "frame {index}");
    assert_eq!(read.cgram, expected.cgram, "frame {index}");
    assert_eq!(read.oam, expected.oam, "frame {index}");
    assert_eq!(read.sram, expected.sram, "frame {index}");
}

#[test]
fn the_records_read_in_order_and_out_of_it() -> Result<(), TryFromIntError> {
    for (number, count, group) in [(250, 250, 2), (251, 0, 2), (25_599, 248, 255)] {
        let record = frame(number)?;
        assert_eq!(record.wram.get(0x123), Some(&count));
        assert_eq!(record.wram.get(0x200), Some(&group));
        assert_eq!(record.vram.get(0x40), Some(&u16::from(count)));
    }
    let _ = frame(25_600).expect_err("the hundred-frame group must fit in one byte");

    let key = u64::try_from(lean::KEY_INTERVAL)?;
    let frames = key.saturating_add(40);
    let row = row(frames).expect("invented row pins");
    let root = std::env::temp_dir().join(format!("oracle-record-lean-tier-{}", std::process::id()));
    lean_tier(&root, &row, frames).expect("invented records");
    let mut cache = Cache::open(&root, &row).expect("the cache opens");
    let in_order: Vec<FrameRecord> = cache
        .records()
        .map(|record| record.expect("a record").1)
        .collect();
    assert_eq!(in_order.len(), usize::try_from(frames)?);
    for (number, read) in in_order.iter().enumerate() {
        check_frame(read, u64::try_from(number)?);
    }
    for position in [frames.saturating_sub(1), 3, key.saturating_add(1), 0] {
        let read = cache.record(Frame(position)).expect("a record");
        check_frame(&read, position);
    }
    for missing in [Frame(frames), Frame(u64::MAX)] {
        assert!(matches!(
            cache.record(missing),
            Err(CacheError::OutOfRange(frame)) if frame == missing
        ));
    }
    drop(cache);
    std::fs::remove_dir_all(root).expect("fixture cleanup");
    Ok(())
}

#[test]
fn a_mismatched_delta_blocks_the_next_record_in_a_seek_or_walk() {
    check_mismatched_delta(|entry, next| {
        entry.offset = next.offset;
        entry.length = next.length;
    });
    check_mismatched_delta(|entry, _| entry.cut = CutKind::NmiStillRunning);
}

fn check_mismatched_delta(corrupt: impl FnOnce(&mut Entry, &Entry)) {
    let bad = Frame(1);
    let next = Frame(2);
    let key = u64::try_from(lean::KEY_INTERVAL).expect("key interval");
    let after_key = Frame(key.saturating_add(1));
    let row = row(after_key.0.saturating_add(1)).expect("invented row pins");
    let root = std::env::temp_dir().join(format!("oracle-record-bad-link-{}", std::process::id()));
    lean_tier(&root, &row, row.frames.0).expect("invented records");
    let mut cache = Cache::open(&root, &row).expect("the cache opens");
    let [_, entry, following, ..] = cache.entries.as_mut_slice() else {
        panic!("two consecutive deltas");
    };
    corrupt(entry, following);
    let sought = cache.record(next);
    let walked: Vec<_> = cache.records().take(3).collect();
    let past_broken = cache
        .record(after_key)
        .expect("the next key starts an independent interval");
    let recovered = cache.record(Frame(0)).expect("recover at a valid record");
    drop(cache);
    std::fs::remove_dir_all(&root).expect("fixture cleanup");
    assert!(matches!(sought, Err(CacheError::Mismatch(frame)) if frame == bad));
    assert!(matches!(
        walked.as_slice(),
        [Ok(_), Err(CacheError::Mismatch(first)), Err(CacheError::Mismatch(second))]
            if *first == bad && *second == bad
    ));
    check_frame(&past_broken, after_key.0);
    check_frame(&recovered, 0);
}

#[test]
fn a_key_record_cannot_borrow_memory_from_an_earlier_read() {
    let key = Frame(u64::try_from(lean::KEY_INTERVAL).expect("key interval"));
    let row = row(key.0.saturating_add(1)).expect("invented row pins");
    let root = std::env::temp_dir().join(format!("oracle-record-bad-key-{}", std::process::id()));
    lean_tier(&root, &row, row.frames.0).expect("invented records");
    let mut cache = Cache::open(&root, &row).expect("the cache opens");
    let [_, delta, .., next_key] = cache.entries.as_mut_slice() else {
        panic!("a delta and an independent key");
    };
    next_key.offset = delta.offset;
    next_key.length = delta.length;
    let fresh = cache.record(key);
    let _ = cache.record(Frame(0)).expect("intact first record");
    let seek = cache.record(key);
    let _ = cache
        .record(Frame(key.0.saturating_sub(1)))
        .expect("intact predecessor");
    let next = cache.record(key);
    drop(cache);
    std::fs::remove_dir_all(root).expect("fixture cleanup");
    for result in [fresh, seek, next] {
        assert!(matches!(
            result,
            Err(CacheError::Record { frame, error: CodecError::NoBase }) if frame == key
        ));
    }
}

fn index(frames: &str) -> String {
    format!(
        "{LEAN_HEAD}\nrow area-brinstar\nseed_record {SHA}\nseed_words -\npads {SHA}\nframes {frames}\nlsnes {LSNES}\nserver {SERVER}\n# frame offset length cut\n0 0 10 R\n1 10 12 O\n"
    )
}

#[test]
fn an_index_gives_its_pins_and_frames() {
    let parsed = parse_index(Path::new("lean.txt"), &index("2"));
    let Ok((header, entries)) = parsed else {
        return assert!(parsed.is_ok());
    };
    assert_eq!(header.row, RowId("area-brinstar".to_owned()));
    assert_eq!(header.seed_record, Sha256::try_from(SHA).ok());
    assert_eq!(header.seed_words, None);
    assert_eq!(header.frames, FrameCount(2));
    assert_eq!(
        header.recorder,
        Recorder {
            lsnes: Sha256([0x11; 32]),
            server: Sha256([0x22; 32]),
        }
    );
    assert_eq!(
        entries.last(),
        Some(&Entry {
            frame: Frame(1),
            offset: 10,
            length: 12,
            cut: CutKind::Overrun,
        })
    );
}

#[test]
fn a_malformed_index_names_its_line() {
    let parsed = parse_index(Path::new("lean.txt"), &index("two"));
    assert!(matches!(parsed, Err(CacheError::Malformed { line: 6, .. })));
    let unpinned = index("2").replacen(&format!("server {SERVER}"), "server -", 1);
    let invalid = parse_index(Path::new("lean.txt"), &unpinned);
    assert!(matches!(
        invalid,
        Err(CacheError::Malformed { line: 8, .. })
    ));
}

#[test]
fn an_index_of_an_older_layout_version_is_refused_as_older() {
    for older in [
        "# sm-decomp record cache lean 1",
        "# sm-decomp record cache lean 2",
    ] {
        let text = index("2").replacen(LEAN_HEAD, older, 1);
        let parsed = parse_index(Path::new("lean.txt"), &text);
        assert!(matches!(parsed, Err(CacheError::OlderFormat(_))));
    }
    for unknown in [
        "# sm-decomp record cache lean 4",
        "# sm-decomp record cache lean",
        "# sm-decomp record cache lean 3 extra",
    ] {
        let wrong = index("2").replacen(LEAN_HEAD, unknown, 1);
        let parsed = parse_index(Path::new("lean.txt"), &wrong);
        assert!(matches!(parsed, Err(CacheError::Malformed { line: 1, .. })));
    }
}

#[test]
fn a_hits_file_gives_the_watched_addresses_and_each_frames_hits() {
    let text = "# watched 90bf25,8081a6\n# frame pc line dot peek\n3 90bf25 40 512 0000a201\n3 8081a6 41 8 00000000\n7 90bf25 2 0 00000000\n";
    let parsed = parse_hits(Path::new("hits.txt"), text);
    let Ok((watched, hits)) = parsed else {
        return assert!(parsed.is_ok());
    };
    assert_eq!(watched, [0x90_BF25, 0x80_81A6]);
    assert_eq!(hits.keys().copied().collect::<Vec<_>>(), [3, 7]);
    assert_eq!(
        hits.get(&3).and_then(|frame| frame.first()),
        Some(&Hit {
            pc: 0x90_BF25,
            beam: Beam { v: 40, h: 512 },
            peek: [0x01, 0xA2, 0x00, 0x00],
        })
    );
    assert_eq!(hits.get(&3).map(Vec::len), Some(2));
}

#[test]
fn a_malformed_hit_names_its_line() {
    let text = "# watched 90bf25\n# frame pc line dot peek\n3 90bf25 40\n";
    let parsed = parse_hits(Path::new("hits.txt"), text);
    assert!(matches!(parsed, Err(CacheError::Malformed { line: 3, .. })));
}

#[test]
fn index_rows_have_exactly_four_columns_and_follow_their_predecessor() {
    for replacement in [
        "1 10 12 O extra",
        "0 10 12 O",
        "2 10 12 O",
        "1 10 12 Z",
        "1 9 12 O",
        "1 11 12 O",
        "1 10 0 O",
        &format!("1 10 {} O", usize::MAX),
    ] {
        let text = index("2").replace("1 10 12 O", replacement);
        let parsed = parse_index(Path::new("lean.txt"), &text);
        assert!(matches!(
            parsed,
            Err(CacheError::Malformed { line: 11, .. })
        ));
    }
}

#[test]
fn the_first_stale_pin_precedes_later_mismatches() {
    let (header, entries) = parse_index(Path::new("lean.txt"), &index("2")).unwrap();
    let mut expected = row(3).unwrap();
    expected.seed_words = Some(expected.pads);
    expected.pads = Sha256::try_from(SERVER).unwrap();
    let check = |row: &Row| header.validate(row, entries.len());
    assert!(matches!(check(&expected), Err(CacheError::WrongRow(_))));
    expected.id.clone_from(&header.row);
    assert!(matches!(
        check(&expected),
        Err(CacheError::Stale(Pin::SeedRecord))
    ));
    expected.seed_record = header.seed_record;
    assert!(matches!(
        check(&expected),
        Err(CacheError::Stale(Pin::SeedWords))
    ));
    expected.seed_words = header.seed_words;
    assert!(matches!(
        check(&expected),
        Err(CacheError::Stale(Pin::Pads))
    ));
    expected.pads = header.pads;
    assert!(matches!(
        check(&expected),
        Err(CacheError::Stale(Pin::Frames))
    ));
    expected.frames = header.frames;
    assert!(matches!(
        header.validate(&expected, 1),
        Err(CacheError::Stale(Pin::Frames))
    ));
    assert!(check(&expected).is_ok());
}

#[test]
fn lean_header_and_rows_round_trip_in_the_installed_format() {
    let fixture = index("2");
    let (header, entries) = parse_index(Path::new("lean.txt"), &fixture).unwrap();
    let mut encoded = header.to_string();
    for entry in entries {
        writeln!(encoded, "{entry}").unwrap();
    }
    assert_eq!(encoded, fixture);
}

#[test]
fn a_missing_header_value_names_its_own_line() {
    let path = Path::new("lean.txt");
    let text = index("2");
    for (count, expected) in [(0, 1), (1, 2), (4, 5), (7, 8)] {
        let partial = text.lines().take(count).collect::<Vec<_>>().join("\n");
        let Err(CacheError::Malformed { line, .. }) = parse_index(path, &partial) else {
            panic!("incomplete index with {count} header lines");
        };
        assert_eq!(line, expected);
    }
}

#[test]
fn unreadable_index_bytes_name_their_line() {
    let row = row(2).unwrap();
    let root = std::env::temp_dir().join(format!("cache-index-bytes-{}", std::process::id()));
    let directory = root.join(&row.id.0);
    std::fs::create_dir_all(&directory).unwrap();
    let text = index("2");
    let broken = [text.as_bytes(), b"2 22 3 \xff\n"].concat();
    std::fs::write(directory.join(FILES.0), broken).unwrap();
    let error = Cache::open(&root, &row).unwrap_err();
    std::fs::remove_dir_all(root).unwrap();
    assert!(matches!(
        error,
        CacheError::Malformed { line, .. } if line == text.lines().count().saturating_add(1)
    ));
}

#[test]
fn a_short_read_during_a_seek_names_the_first_unreadable_record() {
    let row = row(3).unwrap();
    let root = std::env::temp_dir().join(format!("cache-short-read-{}", std::process::id()));
    lean_tier(&root, &row, row.frames.0).unwrap();
    let mut cache = Cache::open(&root, &row).unwrap();
    let path = root.join(&row.id.0).join(FILES.1);
    let bytes = std::fs::read(&path).unwrap();
    let first_end = cache.entries.first().unwrap().length;
    std::fs::write(&path, bytes.get(..first_end).unwrap()).unwrap();
    let error = cache.record(Frame(2)).unwrap_err();
    drop(cache);
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(error.frame(), Some(Frame(1)));
}
