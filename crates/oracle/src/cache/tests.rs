use super::{Frame, FrameCount, Row, Sha256, Writer};
use crate::lock::{RowId, Start};
use crate::lsnes::protocol_tests::Sandbox;
use crate::record::cache::{Cache, CutKind};
use crate::{Beam, CpuMode, Cut, Hit, Nmi, NmiKind, PadPoll, ScanHeight};

fn synthetic_row() -> Row {
    Row {
        id: RowId("synthetic-row".into()),
        start: Start::PowerOn,
        seed_record: None,
        seed_words: None,
        pads: Sha256::of(b"synthetic pads"),
        frames: FrameCount(2),
    }
}

fn second_frame(first_frame: crate::FrameRecord) -> crate::FrameRecord {
    let wram = crate::with_byte(&first_frame.wram, 0x1234, 0x5A)
        .expect("a work-RAM byte")
        .into_boxed_slice();
    crate::FrameRecord {
        index: 1,
        wram,
        scan: ScanHeight::Overscan,
        cut: Cut::NmiReturn(Nmi {
            kind: NmiKind::Requested,
            interrupted_pc: 0x80_8343,
            pad_poll: PadPoll::Read,
        }),
        hits: Vec::from([Hit {
            pc: 0x80_9000,
            beam: Beam { v: 18, h: 20 },
            peek: [1, 2, 3, 4],
        }]),
        ..first_frame
    }
}

#[test]
fn the_writer_and_reader_agree_on_lean_v3_keys_deltas_and_pins() {
    let sandbox = Sandbox::new();
    let row = synthetic_row();
    let lsnes = Sha256::of(b"synthetic recorder");
    let path = sandbox.path();
    let mut writer = Writer::create(path, row.id.as_str())
        .unwrap()
        .watching(&[0x80_9000]);
    let blank = crate::record::lsnes::blank();
    let cpu = blank.cpu;
    let first_frame = crate::FrameRecord {
        cpu: crate::CpuRegisters {
            mode: CpuMode::Emulation,
            ..cpu
        },
        ..blank
    };
    writer.push(&first_frame).unwrap();
    let record = second_frame(first_frame);
    writer.push(&record).unwrap();
    let length = writer.finish(&row, lsnes).unwrap();
    let root = path.join(row.id.as_str());
    let index = std::fs::read_to_string(root.join("lean.txt")).unwrap();
    assert_eq!(
        index.lines().next(),
        Some("# sm-decomp record cache lean 3")
    );
    let mut cache = Cache::open(path, &row).unwrap();
    assert_eq!(cache.recorder().server, crate::lsnes::server_sha256());
    assert_eq!(cache.recorder().lsnes, lsnes);
    assert_eq!(cache.watched(), [0x80_9000]);
    assert_eq!(cache.bytes(), length);
    let second = cache.entries().get(1).expect("a second entry");
    assert_eq!(second.cut, CutKind::Requested);
    check_lean_records(&mut cache, &root.join("lean.bin"), &record);
}

fn check_lean_records(cache: &mut Cache, lean: &std::path::Path, record: &crate::FrameRecord) {
    let data = std::fs::read(lean).unwrap();
    assert_eq!(data.first_chunk(), Some(b"SMFL\x02W"));
    let second = cache.entries().get(1).expect("a second entry");
    let delta_bytes = data.get(second.offset..).expect("the delta entry");
    assert_eq!(delta_bytes.first_chunk(), Some(b"SMFL\x02D"));
    let delta = cache.record(Frame(1)).unwrap();
    assert_eq!(delta.wram.get(0x1234), Some(&0x5A));
    assert_eq!(delta.cpu.mode, CpuMode::Emulation);
    assert_eq!(delta.scan, ScanHeight::Overscan);
    assert_eq!(delta.cut, record.cut);
    assert_eq!(delta.hits, record.hits);
    let first = cache.record(Frame(0)).unwrap();
    assert_eq!(first.wram.get(0x1234), Some(&0));
    assert_eq!(first.hits.len(), 0);
}
