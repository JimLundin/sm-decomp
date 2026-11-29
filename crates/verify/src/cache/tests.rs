use super::*;
use crate::lock::{RowId, Start};
use oracle_record::{CpuRegisters, Pad, PpuRegisters};
use std::fmt::Write as _;

const SHA: &str = "36f9967524b6959d84129fe8fc770ce83127c08b51bfaf8dd066208e9383a172";
const LSNES: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const SERVER: &str = "2222222222222222222222222222222222222222222222222222222222222222";

/// Frame `index` of an invented row, whose WRAM byte $123 and VRAM word $40 count frames
/// and WRAM byte $200 counts hundreds of them, so a frame's changes alone don't make it.
fn frame(index: u64) -> FrameRecord {
    let count = u8::try_from(index % 251).unwrap_or_default();
    let mut wram = vec![0x55; 0x400];
    if let Some(byte) = wram.get_mut(0x123) {
        *byte = count;
    }
    if let Some(byte) = wram.get_mut(0x200) {
        *byte = u8::try_from(index / 100).unwrap_or_default();
    }
    let mut vram: Box<[u16]> = (0..0x100).collect();
    if let Some(word) = vram.get_mut(0x40) {
        *word = u16::from(count);
    }
    FrameRecord {
        index,
        video_frame: 0,
        pad: Pad(0),
        cut: Cut::VblankWithoutNmi,
        joypad_reads: 0,
        wait_entry: None,
        overscan: false,
        cpu: CpuRegisters::default(),
        wram: wram.into_boxed_slice(),
        vram,
        cgram: vec![0x7FFF; 0x100].into_boxed_slice(),
        oam: vec![1; 0x220].into_boxed_slice(),
        sram: vec![2; 0x20].into_boxed_slice(),
        ppu: PpuRegisters::default(),
        apu_log: Vec::new(),
        hits: Vec::new(),
    }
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

/// Writes `row`'s cache of `frames` invented records under `root`.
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
        let whole = usize::try_from(number)
            .is_ok_and(|position| position.is_multiple_of(lean::KEY_INTERVAL));
        lean::encode(&frame(number), &mut memories, whole, &mut records);
        let length = records.len().saturating_sub(offset);
        let _ = writeln!(index, "{number} {offset} {length} V");
    }
    std::fs::write(directory.join(FILES.1), records)?;
    std::fs::write(directory.join(FILES.0), index)
}

/// Whether `a` and `b` are the same frame with the same memories.
fn same(a: &FrameRecord, b: &FrameRecord) -> bool {
    (a.index, &a.wram, &a.vram, &a.cgram) == (b.index, &b.wram, &b.vram, &b.cgram)
        && (&a.oam, &a.sram) == (&b.oam, &b.sram)
}

#[test]
fn the_records_read_in_order_and_out_of_it() {
    let key = u64::try_from(lean::KEY_INTERVAL).unwrap_or(u64::MAX);
    let frames = key.saturating_add(40);
    let row = row(frames).expect("invented row pins");
    let root = std::env::temp_dir().join(format!("verify-lean-tier-{}", std::process::id()));
    lean_tier(&root, &row, frames).expect("invented records");
    let cache = Cache::open(&root, &row).expect("the cache opens");
    let in_order: Vec<FrameRecord> = cache
        .records()
        .map(|record| record.expect("a record").1)
        .collect();
    assert_eq!(in_order.len(), usize::try_from(frames).unwrap_or(0));
    assert!(
        in_order
            .iter()
            .zip(0..)
            .all(|(read, number)| same(read, &frame(number)))
    );
    for position in [frames.saturating_sub(1), 3, key.saturating_add(1), 0] {
        let entry = usize::try_from(position)
            .ok()
            .and_then(|position| cache.entries().get(position))
            .expect("an entry");
        let read = cache.record(entry).expect("a record");
        assert!(same(&read, &frame(position)), "frame {position}");
    }
    drop(cache);
    std::fs::remove_dir_all(root).expect("fixture cleanup");
}

fn index(frames: &str) -> String {
    format!(
        "{LEAN_HEAD}\nrow area-brinstar\nseed_record {SHA}\nseed_words -\npads {SHA}\nframes {frames}\nlsnes {LSNES}\nserver {SERVER}\n# frame offset length cut\n0 0 10 R\n1 10 12 O\n"
    )
}

#[test]
fn an_index_gives_its_pins_and_frames() {
    let parsed = parse_index(Path::new("lean.txt"), &index("2"));
    let Ok(parsed) = parsed else {
        return assert!(parsed.is_ok());
    };
    assert_eq!(parsed.row, "area-brinstar");
    assert_eq!(parsed.seed_record, Sha256::try_from(SHA).ok());
    assert_eq!(parsed.seed_words, None);
    assert_eq!(parsed.frames, FrameCount(2));
    assert_eq!(
        parsed.recorder,
        Recorder {
            lsnes: Sha256([0x11; 32]),
            server: Sha256([0x22; 32]),
        }
    );
    assert_eq!(
        parsed.entries.last(),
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
    let parsed = parse_index(Path::new("lean.txt"), &unpinned);
    assert!(matches!(parsed, Err(CacheError::Malformed { line: 8, .. })));
}

#[test]
fn an_index_of_an_older_layout_version_is_refused_as_older() {
    let older = index("2").replacen(LEAN_HEAD, "# sm-decomp record cache lean 1", 1);
    let parsed = parse_index(Path::new("lean.txt"), &older);
    assert!(matches!(parsed, Err(CacheError::OlderFormat(_))));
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
