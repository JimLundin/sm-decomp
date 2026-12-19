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
        if let Some(hits) = self.hits.as_mut() {
            write_hits(hits, self.frames, record);
        }
        let whole = matches!(
            usize::try_from(self.frames),
            Ok(position) if position.is_multiple_of(lean::KEY_INTERVAL)
        );
        lean::encode(record, &mut self.memories, whole, &mut self.scratch);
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
