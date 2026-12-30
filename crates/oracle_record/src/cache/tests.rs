use super::*;
use crate::lock::Start;
use std::num::TryFromIntError;

const SHA: &str = "36f9967524b6959d84129fe8fc770ce83127c08b51bfaf8dd066208e9383a172";
const LSNES: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const SERVER: &str = "2222222222222222222222222222222222222222222222222222222222222222";

fn frame(index: u64) -> Result<FrameRecord, TryFromIntError> {
    const WRAM_BYTES: usize = 0x400;
    const COUNT_BYTE: usize = 0x123;
    const GROUP_BYTE: usize = 0x200;
    const VRAM_WORDS: u16 = 0x100;
    const COUNT_WORD: u16 = 0x40;
    let count = u8::try_from(index % 251)?;
    let group = u8::try_from(index / 100)?;
    let wram = (0..WRAM_BYTES)
        .map(|offset| match offset {
            COUNT_BYTE => count,
            GROUP_BYTE => group,
            _ => 0x55,
        })
        .collect();
    let vram = (0..VRAM_WORDS)
        .map(|offset| match offset {
            COUNT_WORD => u16::from(count),
            _ => offset,
        })
        .collect();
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

struct EncodedFrame {
    number: u64,
    bytes: Vec<u8>,
}

impl EncodedFrame {
    fn generated(number: u64, memories: &mut lean::Memories) -> std::io::Result<Self> {
        let bytes = lean::encode(
            &frame(number).map_err(std::io::Error::other)?,
            memories,
            lean::MemoryRecord::at(number),
        )
        .map_err(std::io::Error::other)?;
        Ok(Self { number, bytes })
    }

    fn index_line(&self, offset: usize) -> String {
        format!("{} {offset} {} V\n", self.number, self.bytes.len())
    }
}

fn offset_of(encoded: &[EncodedFrame], position: usize) -> usize {
    encoded
        .iter()
        .take(position)
        .map(|frame| frame.bytes.len())
        .sum()
}

fn lean_tier(root: &Path, row: &Row, frames: u64) -> std::io::Result<()> {
    let directory = root.join(row.id.as_str());
    std::fs::create_dir_all(&directory)?;
    let mut memories = lean::Memories::default();
    let encoded = (0..frames)
        .map(|number| EncodedFrame::generated(number, &mut memories))
        .collect::<std::io::Result<Vec<EncodedFrame>>>()?;
    let lines: String = encoded
        .iter()
        .enumerate()
        .map(|(position, frame)| frame.index_line(offset_of(&encoded, position)))
        .collect();
    let index = format!(
        "{LEAN_HEAD}\nrow {}\nseed_record -\nseed_words -\npads {SHA}\nframes {frames}\nlsnes {LSNES}\nserver {SERVER}\n# frame offset length cut\n{lines}",
        row.id.as_str()
    );
    let records: Vec<u8> = encoded.into_iter().flat_map(|frame| frame.bytes).collect();
    std::fs::write(directory.join(RECORDS_FILE), records)?;
    std::fs::write(directory.join(INDEX_FILE), index)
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
fn the_records_read_in_order_and_out_of_it() -> Result<(), String> {
    for (number, count, group) in [(250, 250, 2), (251, 0, 2), (25_599, 248, 255)] {
        let record = frame(number).map_err(|error| error.to_string())?;
        assert_eq!(record.wram.get(0x123), Some(&count));
        assert_eq!(record.wram.get(0x200), Some(&group));
        assert_eq!(record.vram.get(0x40), Some(&u16::from(count)));
    }
    let _ = frame(25_600)
        .err()
        .ok_or("the hundred-frame group must fit in one byte")?;

    let key = u64::try_from(lean::KEY_INTERVAL).map_err(|error| error.to_string())?;
    let frames = key.saturating_add(40);
    let row = row(frames).expect("invented row pins");
    let root = std::env::temp_dir().join(format!("oracle-record-lean-tier-{}", std::process::id()));
    lean_tier(&root, &row, frames).expect("invented records");
    let mut cache = Cache::open(&root, &row).expect("the cache opens");
    let in_order: Vec<FrameRecord> = cache
        .records()
        .map(|record| record.expect("a record"))
        .collect();
    let expected = usize::try_from(frames).map_err(|error| error.to_string())?;
    assert_eq!(in_order.len(), expected);
    for (number, read) in in_order.iter().enumerate() {
        let index = u64::try_from(number).map_err(|error| error.to_string())?;
        check_frame(read, index);
    }
    for position in [frames.saturating_sub(1), 3, key.saturating_add(1), 0] {
        let read = cache.record(Frame(position)).expect("a record");
        check_frame(&read, position);
    }
    let range = check_missing_frames(&mut cache, frames);
    drop(cache);
    std::fs::remove_dir_all(root).expect("fixture cleanup");
    range
}

fn check_missing_frames(cache: &mut Cache, frames: u64) -> Result<(), String> {
    for missing in [Frame(frames), Frame(u64::MAX)] {
        let error = cache
            .record(missing)
            .err()
            .ok_or_else(|| format!("read an out-of-range frame {missing:?}"))?;
        let CacheError::OutOfRange(frame) = error else {
            return Err(format!("expected OutOfRange, got {error}"));
        };
        missing_frame(frame, missing)?;
    }
    Ok(())
}

fn missing_frame(frame: Frame, expected: Frame) -> Result<(), String> {
    if frame == expected {
        Ok(())
    } else {
        Err(format!(
            "expected out-of-range frame {expected:?}, got {frame:?}"
        ))
    }
}

#[derive(Clone, Copy)]
enum DeltaFault {
    OtherRecordLocation,
    WrongCut,
}

#[test]
fn a_mismatched_delta_blocks_the_next_record_in_a_seek_or_walk() -> Result<(), String> {
    check_mismatched_delta(DeltaFault::OtherRecordLocation)?;
    check_mismatched_delta(DeltaFault::WrongCut)
}

fn check_mismatched_delta(fault: DeltaFault) -> Result<(), String> {
    let bad = Frame(1);
    let next = Frame(2);
    let key = u64::try_from(lean::KEY_INTERVAL).expect("key interval");
    let after = key.saturating_add(1);
    let row = row(after.saturating_add(1)).expect("invented row pins");
    let root = std::env::temp_dir().join(format!("oracle-record-bad-link-{}", std::process::id()));
    lean_tier(&root, &row, row.frames.count()).expect("invented records");
    let mut cache = Cache::open(&root, &row).expect("the cache opens");
    let [_, entry, following, ..] = cache.entries.as_mut_slice() else {
        return Err("two consecutive deltas".to_owned());
    };
    match fault {
        DeltaFault::OtherRecordLocation => entry.point_at(following),
        DeltaFault::WrongCut => entry.recut(CutKind::NmiStillRunning),
    }
    let sought = cache.record(next);
    let walked = Vec::from_iter(cache.records().take(3));
    let past_broken = cache
        .record(Frame(after))
        .expect("the next key starts an independent interval");
    let recovered = cache.record(Frame(0)).expect("recover at a valid record");
    drop(cache);
    std::fs::remove_dir_all(&root).expect("fixture cleanup");
    let seek_error = sought
        .err()
        .ok_or_else(|| format!("accepted a mismatched delta seeking {next:?}"))?;
    check_mismatch(&seek_error, bad)?;
    let [Ok(_), Err(first), Err(second)] = walked.as_slice() else {
        return Err("expected one record and two mismatched deltas".to_owned());
    };
    check_mismatch(first, bad)?;
    check_mismatch(second, bad)?;
    check_frame(&past_broken, after);
    check_frame(&recovered, 0);
    Ok(())
}

impl Entry {
    const fn point_at(&mut self, other: &Self) {
        self.offset = other.offset;
        self.length = other.length;
    }

    const fn recut(&mut self, cut: CutKind) {
        self.cut = cut;
    }
}

fn check_mismatch(error: &CacheError, expected: Frame) -> Result<(), String> {
    let CacheError::Mismatch(frame) = error else {
        return Err(format!("expected Mismatch, got {error}"));
    };
    if frame == &expected {
        Ok(())
    } else {
        Err(format!("expected {expected:?}, got {frame:?}"))
    }
}

#[test]
fn a_key_record_cannot_borrow_memory_from_an_earlier_read() -> Result<(), String> {
    let interval = u64::try_from(lean::KEY_INTERVAL).expect("key interval");
    let key = Frame(interval);
    let row = row(interval.saturating_add(1)).expect("invented row pins");
    let root = std::env::temp_dir().join(format!("oracle-record-bad-key-{}", std::process::id()));
    lean_tier(&root, &row, row.frames.count()).expect("invented records");
    let mut cache = Cache::open(&root, &row).expect("the cache opens");
    let [_, delta, .., next_key] = cache.entries.as_mut_slice() else {
        return Err("a delta and an independent key".to_owned());
    };
    next_key.point_at(delta);
    let fresh = cache.record(key);
    let _ = cache.record(Frame(0)).expect("intact first record");
    let seek = cache.record(key);
    let _ = cache
        .record(Frame(interval.saturating_sub(1)))
        .expect("intact predecessor");
    let next = cache.record(key);
    drop(cache);
    std::fs::remove_dir_all(root).expect("fixture cleanup");
    for (path, result) in [("fresh", fresh), ("seek", seek), ("next", next)] {
        let error = result
            .err()
            .ok_or_else(|| format!("{path} read of key {key:?} borrowed a base"))?;
        let CacheError::Record {
            frame,
            error: CodecError::NoBase,
        } = error
        else {
            return Err(format!(
                "{path} read of key {key:?} expected a missing base error: {error}"
            ));
        };
        assert_eq!(frame, key);
    }
    Ok(())
}

fn index(frames: &str) -> String {
    format!(
        "{LEAN_HEAD}\nrow area-brinstar\nseed_record {SHA}\nseed_words -\npads {SHA}\nframes {frames}\nlsnes {LSNES}\nserver {SERVER}\n# frame offset length cut\n0 0 10 R\n1 10 12 O\n"
    )
}

#[test]
fn an_index_gives_its_pins_and_frames() {
    let Index { header, entries } = parse_index(Path::new("lean.txt"), &index("2")).unwrap();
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

fn malformed_line(error: &CacheError, expected: usize) -> Result<(), String> {
    let CacheError::Malformed { line, .. } = error else {
        return Err(format!("expected Malformed, got {error}"));
    };
    if line == &expected {
        Ok(())
    } else {
        Err(format!("expected {expected:?}, got {line:?}"))
    }
}

#[test]
fn a_malformed_index_names_its_line() -> Result<(), String> {
    let parsed = parse_index(Path::new("lean.txt"), &index("two"));
    malformed_line(&parsed.unwrap_err(), 6)?;
    let unpinned = index("2").replacen(&format!("server {SERVER}"), "server -", 1);
    let invalid = parse_index(Path::new("lean.txt"), &unpinned);
    malformed_line(&invalid.unwrap_err(), 8)
}

#[test]
fn an_index_of_an_older_layout_version_is_refused_as_older() -> Result<(), String> {
    for older in [
        "# sm-decomp record cache lean 1",
        "# sm-decomp record cache lean 2",
    ] {
        let text = index("2").replacen(LEAN_HEAD, older, 1);
        let parsed = parse_index(Path::new("lean.txt"), &text);
        let error = parsed.unwrap_err();
        let CacheError::OlderFormat(_) = error else {
            return Err(format!("expected OlderFormat, got {error}"));
        };
    }
    for unknown in [
        "# sm-decomp record cache lean 4",
        "# sm-decomp record cache lean",
        "# sm-decomp record cache lean 3 extra",
    ] {
        let wrong = index("2").replacen(LEAN_HEAD, unknown, 1);
        let parsed = parse_index(Path::new("lean.txt"), &wrong);
        malformed_line(&parsed.unwrap_err(), 1)?;
    }
    Ok(())
}

#[test]
fn a_hits_file_gives_the_watched_addresses_and_each_frames_hits() {
    let text = "# watched 90bf25,8081a6\n# frame pc line dot peek\n3 90bf25 40 512 0000a201\n3 8081a6 41 8 00000000\n7 90bf25 2 0 00000000\n";
    let Hits { watched, hits } = parse_hits(Path::new("hits.txt"), text).unwrap();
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
fn a_malformed_hit_names_its_line() -> Result<(), String> {
    let text = "# watched 90bf25\n# frame pc line dot peek\n3 90bf25 40\n";
    let parsed = parse_hits(Path::new("hits.txt"), text);
    malformed_line(&parsed.unwrap_err(), 3)
}

#[test]
fn index_rows_have_exactly_four_columns_and_follow_their_predecessor() -> Result<(), String> {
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
        malformed_line(&parsed.unwrap_err(), 11)?;
    }
    Ok(())
}

fn stale_pin(error: &CacheError, expected: Pin) -> Result<(), String> {
    let CacheError::Stale(pin) = error else {
        return Err(format!("expected Stale, got {error}"));
    };
    if pin == &expected {
        Ok(())
    } else {
        Err(format!("expected {expected:?}, got {pin:?}"))
    }
}

#[test]
fn the_first_stale_pin_precedes_later_mismatches() -> Result<(), String> {
    let Index { header, entries } = parse_index(Path::new("lean.txt"), &index("2")).unwrap();
    let generated = row(3).unwrap();
    let mut expected = Row {
        seed_words: Some(generated.pads),
        pads: Sha256::try_from(SERVER).unwrap(),
        ..generated
    };
    let check = |row: &Row| header.validate(row, entries.len());
    let error = check(&expected).unwrap_err();
    let CacheError::WrongRow(_) = error else {
        return Err(format!("expected WrongRow, got {error}"));
    };
    expected.id.clone_from(&header.row);
    stale_pin(&check(&expected).unwrap_err(), Pin::SeedRecord)?;
    let record_matches = Row {
        seed_record: header.seed_record,
        ..expected
    };
    stale_pin(&check(&record_matches).unwrap_err(), Pin::SeedWords)?;
    let words_match = Row {
        seed_words: header.seed_words,
        ..record_matches
    };
    stale_pin(&check(&words_match).unwrap_err(), Pin::Pads)?;
    let pads_match = Row {
        pads: header.pads,
        ..words_match
    };
    stale_pin(&check(&pads_match).unwrap_err(), Pin::Frames)?;
    let pins_match = Row {
        frames: header.frames,
        ..pads_match
    };
    stale_pin(&header.validate(&pins_match, 1).unwrap_err(), Pin::Frames)?;
    check(&pins_match).map_err(|validation| validation.to_string())
}

#[test]
fn lean_header_and_rows_round_trip_in_the_installed_format() {
    let fixture = index("2");
    let Index { header, entries } = parse_index(Path::new("lean.txt"), &fixture).unwrap();
    let encoded: String = std::iter::once(header.to_string())
        .chain(entries.iter().map(|entry| entry.to_string() + "\n"))
        .collect();
    assert_eq!(encoded, fixture);
}

#[test]
fn a_missing_header_value_names_its_own_line() -> Result<(), String> {
    let path = Path::new("lean.txt");
    let text = index("2");
    for (count, expected) in [(0, 1), (1, 2), (4, 5), (7, 8)] {
        let partial = text.lines().take(count).collect::<Vec<&str>>().join("\n");
        let parsed = parse_index(path, &partial);
        let Err(CacheError::Malformed { line, .. }) = parsed else {
            return Err(format!(
                "incomplete index with {count} header lines: {parsed:?}"
            ));
        };
        assert_eq!(line, expected);
    }
    Ok(())
}

#[test]
fn unreadable_index_bytes_name_their_line() -> Result<(), String> {
    let row = row(2).unwrap();
    let root = std::env::temp_dir().join(format!("cache-index-bytes-{}", std::process::id()));
    let directory = root.join(row.id.as_str());
    std::fs::create_dir_all(&directory).unwrap();
    let text = index("2");
    let broken = [text.as_bytes(), b"2 22 3 \xff\n"].concat();
    std::fs::write(directory.join(INDEX_FILE), broken).unwrap();
    let error = Cache::open(&root, &row).unwrap_err();
    std::fs::remove_dir_all(root).unwrap();
    malformed_line(&error, text.lines().count().saturating_add(1))
}

#[test]
fn a_short_read_during_a_seek_names_the_first_unreadable_record() {
    let row = row(3).unwrap();
    let root = std::env::temp_dir().join(format!("cache-short-read-{}", std::process::id()));
    lean_tier(&root, &row, row.frames.count()).unwrap();
    let mut cache = Cache::open(&root, &row).unwrap();
    let path = root.join(row.id.as_str()).join(RECORDS_FILE);
    let bytes = std::fs::read(&path).unwrap();
    let first_end = cache.entries.first().unwrap().length;
    std::fs::write(&path, bytes.get(..first_end).unwrap()).unwrap();
    let error = cache.record(Frame(2)).unwrap_err();
    drop(cache);
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(error.frame(), Some(Frame(1)));
}
