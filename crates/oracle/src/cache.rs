use crate::lock::{Frame, FrameCount, Row, Sha256};
use crate::record::cache::{CutKind, Entry, Header, Recorder};
use crate::record::{FrameRecord, lean};
use std::fmt::Write as _;
use std::io::{BufWriter, Write as _};
use std::path::{Path, PathBuf};

fn write_hits(hits: &mut String, frame: u64, record: &FrameRecord) {
    for hit in &record.hits {
        let _ = writeln!(
            hits,
            "{frame} {:06x} {} {} {:08x}",
            hit.pc,
            hit.beam.v,
            hit.beam.h,
            u32::from_le_bytes(hit.peek)
        );
    }
}

pub struct Writer {
    directory: PathBuf,
    records: BufWriter<std::fs::File>,
    memories: lean::Memories,
    scratch: Vec<u8>,
    offset: usize,
    index: String,
    frames: u64,
    hits: Option<String>,
}

impl Writer {
    pub fn create(root: &Path, id: &str) -> std::io::Result<Self> {
        let directory = root.join(id);
        std::fs::create_dir_all(&directory)?;
        match std::fs::remove_file(directory.join("lean.txt")) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            Ok(()) | Err(_) => {}
        }
        let records = BufWriter::new(std::fs::File::create(directory.join("lean.bin"))?);
        Ok(Self {
            directory,
            records,
            memories: lean::Memories::default(),
            scratch: Vec::with_capacity(0x6_0000),
            offset: 0,
            index: String::new(),
            frames: 0,
            hits: None,
        })
    }

    #[must_use]
    pub fn watching(mut self, addresses: &[u32]) -> Self {
        self.hits = if addresses.is_empty() {
            None
        } else {
            let list: Vec<String> = addresses.iter().map(|pc| format!("{pc:06x}")).collect();
            Some(format!(
                "# watched {}\n# frame pc line dot peek\n",
                list.join(",")
            ))
        };
        self
    }

    pub fn push(&mut self, record: &FrameRecord) -> std::io::Result<()> {
        self.scratch.clear();
        lean::encode(
            record,
            &mut self.memories,
            lean::MemoryRecord::at(self.frames),
            &mut self.scratch,
        )
        .map_err(std::io::Error::other)?;
        if let Some(hits) = self.hits.as_mut() {
            write_hits(hits, self.frames, record);
        }
        self.records.write_all(&self.scratch)?;
        let entry = Entry {
            frame: Frame(self.frames),
            offset: self.offset,
            length: self.scratch.len(),
            cut: CutKind::of(record.cut),
        };
        let _ = writeln!(self.index, "{entry}");
        self.offset = self
            .offset
            .checked_add(entry.length)
            .ok_or(std::io::ErrorKind::FileTooLarge)?;
        self.frames = self
            .frames
            .checked_add(1)
            .ok_or(std::io::ErrorKind::FileTooLarge)?;
        Ok(())
    }

    pub fn finish(mut self, row: &Row, lsnes: Sha256) -> std::io::Result<usize> {
        self.records.flush()?;
        let header = Header {
            row: row.id.clone(),
            seed_record: row.seed_record,
            seed_words: row.seed_words,
            pads: row.pads,
            frames: FrameCount(self.frames),
            recorder: Recorder {
                lsnes,
                server: crate::lsnes::server_sha256(),
            },
        };
        let text = format!("{header}{}", self.index);
        let hits_path = self.directory.join("hits.txt");
        match &self.hits {
            Some(hits) => std::fs::write(&hits_path, hits)?,
            None => match std::fs::remove_file(&hits_path) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
                Ok(()) | Err(_) => {}
            },
        }
        std::fs::write(self.directory.join("lean.txt"), text)?;
        Ok(self.offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lock::{RowId, Start};
    use crate::lsnes::protocol_tests::Sandbox;
    use crate::record::cache::{Cache, CutKind};
    use crate::{Beam, CpuMode, Cut, Hit, Nmi, NmiKind, PadPoll, ScanHeight};

    #[test]
    fn the_writer_and_reader_agree_on_lean_v3_keys_deltas_and_pins() {
        let sandbox = Sandbox::new();
        let row = Row {
            id: RowId("synthetic-row".into()),
            start: Start::PowerOn,
            seed_record: None,
            seed_words: None,
            pads: Sha256::of(b"synthetic pads"),
            frames: FrameCount(2),
        };
        let lsnes = Sha256::of(b"synthetic recorder");
        let path = sandbox.path();
        let mut writer = Writer::create(path, &row.id.0)
            .unwrap()
            .watching(&[0x80_9000]);
        let mut record = crate::record::lsnes::blank();
        record.cpu.mode = CpuMode::Emulation;
        writer.push(&record).unwrap();
        record.index = 1;
        record.wram[0x1234] = 0x5A;
        record.scan = ScanHeight::Overscan;
        record.cut = Cut::NmiReturn(Nmi {
            kind: NmiKind::Requested,
            interrupted_pc: 0x80_8343,
            pad_poll: PadPoll::Read,
        });
        record.hits.push(Hit {
            pc: 0x80_9000,
            beam: Beam { v: 18, h: 20 },
            peek: [1, 2, 3, 4],
        });
        writer.push(&record).unwrap();
        let length = writer.finish(&row, lsnes).unwrap();
        let root = path.join(&row.id.0);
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
        assert_eq!(cache.entries()[1].cut, CutKind::Requested);
        let data = std::fs::read(root.join("lean.bin")).unwrap();
        assert_eq!(&data[..6], b"SMFL\x02W");
        assert_eq!(&data[cache.entries()[1].offset..][..6], b"SMFL\x02D");
        let delta = cache.record(Frame(1)).unwrap();
        assert_eq!(delta.wram[0x1234], 0x5A);
        assert_eq!(delta.cpu.mode, CpuMode::Emulation);
        assert_eq!(delta.scan, ScanHeight::Overscan);
        assert_eq!(delta.cut, record.cut);
        assert_eq!(delta.hits, record.hits);
        let first = cache.record(Frame(0)).unwrap();
        assert_eq!(first.wram[0x1234], 0);
        assert!(first.hits.is_empty());
    }
}
