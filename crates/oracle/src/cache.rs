use crate::lock::{Frame, FrameCount, Row, Sha256};
use oracle_record::cache::{CutKind, Entry, Header, Recorder};
use oracle_record::{FrameRecord, lean};
use std::fmt::Write as _;
use std::io::{BufWriter, Write as _};
use std::path::{Path, PathBuf};

fn remove_stale_file(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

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
        remove_stale_file(&directory.join("lean.txt"))?;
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
    pub fn watching(self, addresses: &[u32]) -> Self {
        let hits = if addresses.is_empty() {
            None
        } else {
            let list: Vec<String> = addresses.iter().map(|pc| format!("{pc:06x}")).collect();
            Some(format!(
                "# watched {}\n# frame pc line dot peek\n",
                list.join(",")
            ))
        };
        Self { hits, ..self }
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
            None => remove_stale_file(&hits_path)?,
        }
        std::fs::write(self.directory.join("lean.txt"), text)?;
        Ok(self.offset)
    }
}

#[cfg(test)]
mod tests;
