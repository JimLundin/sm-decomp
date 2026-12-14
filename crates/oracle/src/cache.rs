use crate::lock::Sha256;
use crate::record::lean::{self, LEAN_HEAD};
use crate::record::{Cut, FrameRecord, NmiKind};
use std::fmt::Write as _;
use std::io::{BufWriter, Write as _};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Pins {
    pub seed_record: Option<Sha256>,
    pub seed_words: Option<Sha256>,
    pub pads: Sha256,
    pub lsnes: Sha256,
    pub server: Sha256,
}

impl Pins {
    #[must_use]
    pub fn of(row: &crate::lock::Row, lsnes: Sha256) -> Self {
        Self {
            seed_record: row.seed_record,
            seed_words: row.seed_words,
            pads: row.pads,
            lsnes,
            server: crate::lsnes::server_sha256(),
        }
    }
}

const fn cut_letter(record: &FrameRecord) -> char {
    match record.cut {
        Cut::NmiReturn(nmi) => match nmi.kind {
            NmiKind::Requested => 'R',
            NmiKind::Overrun => 'O',
        },
        Cut::VblankWithoutNmi => 'V',
        Cut::NmiStillRunning { .. } => 'S',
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
    offset: u64,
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
        let length = u64::try_from(self.scratch.len()).unwrap_or(u64::MAX);
        let _ = writeln!(
            self.index,
            "{} {} {length} {}",
            self.frames,
            self.offset,
            cut_letter(record)
        );
        self.offset = self.offset.saturating_add(length);
        self.frames = self.frames.saturating_add(1);
        Ok(())
    }

    pub fn finish(mut self, id: &str, pins: &Pins) -> std::io::Result<u64> {
        self.records.flush()?;
        let shown = |pin: Option<Sha256>| match pin {
            Some(pin) => pin.to_string(),
            None => "-".to_owned(),
        };
        let text = format!(
            "{LEAN_HEAD}\nrow {id}\nseed_record {}\nseed_words {}\npads {}\nframes {}\nlsnes {}\nserver {}\n# frame offset length cut\n{}",
            shown(pins.seed_record),
            shown(pins.seed_words),
            pins.pads,
            self.frames,
            pins.lsnes,
            pins.server,
            self.index,
        );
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
