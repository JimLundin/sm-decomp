use crate::Streams;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

const MANIFEST: &str = "ladder.txt";

pub struct Ladder {
    directory: PathBuf,
    rungs: BTreeMap<u64, String>,
}

pub(crate) struct StoredRung {
    pub(crate) bytes: Vec<u8>,
    pub(crate) streams: Option<Streams>,
}

impl Ladder {
    pub fn open(root: &Path, inputs: &Path) -> Result<Self, String> {
        let name = inputs
            .file_stem()
            .ok_or_else(|| format!("{}: no movie name", inputs.display()))?;
        let directory = root.join(name);
        let manifest = directory.join(MANIFEST);
        let rungs = match std::fs::read_to_string(&manifest) {
            Ok(text) => text
                .lines()
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .map(|line| Rung::read(&manifest, line))
                .collect::<Result<Vec<Rung>, String>>(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(format!("{}: {error}", manifest.display())),
        }?;
        Ok(Self {
            directory,
            rungs: rungs
                .into_iter()
                .map(|Rung { frame, sha }| (frame, sha))
                .collect(),
        })
    }

    pub fn state_path(&self, frame: u64) -> PathBuf {
        self.directory.join(format!("{frame:06}.lss"))
    }

    pub fn record_path(&self, frame: u64) -> PathBuf {
        self.directory.join(format!("{frame:06}.record"))
    }

    pub fn frames(&self) -> core::iter::Copied<std::collections::btree_map::Keys<'_, u64, String>> {
        self.rungs.keys().copied()
    }

    pub fn record_sha256(&self, frame: u64) -> Option<&str> {
        self.rungs.get(&frame).map(String::as_str)
    }

    pub(crate) fn read_record(&self, frame: u64) -> Result<StoredRung, String> {
        let path = self.record_path(frame);
        let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let sha = hex(&Sha256::digest(&bytes));
        if self.record_sha256(frame) == Some(sha.as_str()) {
            let streams = oracle_record::lsnes::read_with_streams(&bytes)
                .map_err(|error| format!("rung {frame}'s record: {error}"))?
                .streams;
            Ok(StoredRung { bytes, streams })
        } else {
            Err(format!(
                "rung {frame}'s record is not the one its manifest lists"
            ))
        }
    }

    pub(crate) fn resume_path(&self, frame: u64) -> Result<PathBuf, String> {
        let _ = self.read_record(frame)?;
        Ok(self.state_path(frame))
    }

    pub fn nearest(&self, frame: u64) -> Option<u64> {
        self.rungs
            .range(0..=frame)
            .next_back()
            .map(|(&rung, _)| rung)
    }

    pub fn add(&mut self, frame: u64, record: &[u8], state: &Path) -> Result<(), String> {
        std::fs::create_dir_all(&self.directory)
            .map_err(|error| format!("{}: {error}", self.directory.display()))?;
        let record_path = self.record_path(frame);
        std::fs::write(&record_path, record)
            .map_err(|error| format!("{}: {error}", record_path.display()))?;
        let state_path = self.state_path(frame);
        let _ = std::fs::copy(state, &state_path)
            .map_err(|error| format!("{}: {error}", state.display()))?;
        let _ = self.rungs.insert(frame, hex(&Sha256::digest(record)));
        let listed = self
            .rungs
            .iter()
            .map(|(at, sha)| format!("{at} {sha}\n"))
            .collect::<Vec<String>>()
            .concat();
        let manifest = self.directory.join(MANIFEST);
        std::fs::write(
            &manifest,
            format!("# oracle ladder: rung frame, SHA-256 of its record\n{listed}"),
        )
        .map_err(|error| format!("{}: {error}", manifest.display()))
    }
}

const PLAIN_END: usize = 0x3_244b;
struct RecordPart {
    name: &'static str,
    bytes: core::ops::Range<usize>,
}

fn present(record: &[u8], bytes: core::ops::Range<usize>) -> &[u8] {
    match record.get(bytes.start..bytes.end.min(record.len())) {
        Some(present) => present,
        None => &[],
    }
}

const PARTS: &[RecordPart] = &[
    RecordPart {
        name: "magic",
        bytes: 0..4,
    },
    RecordPart {
        name: "cut",
        bytes: 4..20,
    },
    RecordPart {
        name: "frame",
        bytes: 20..24,
    },
    RecordPart {
        name: "pad",
        bytes: 24..26,
    },
    RecordPart {
        name: "cpu",
        bytes: 26..42,
    },
    RecordPart {
        name: "capture",
        bytes: 42..43,
    },
    RecordPart {
        name: "wram",
        bytes: 43..0x2_002b,
    },
    RecordPart {
        name: "vram",
        bytes: 0x2_002b..0x3_002b,
    },
    RecordPart {
        name: "cgram",
        bytes: 0x3_002b..0x3_022b,
    },
    RecordPart {
        name: "oam",
        bytes: 0x3_022b..0x3_044b,
    },
    RecordPart {
        name: "sram",
        bytes: 0x3_044b..PLAIN_END,
    },
    RecordPart {
        name: "streams",
        bytes: PLAIN_END..usize::MAX,
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartDifference {
    pub part: String,
    pub bytes: usize,
}

fn part_difference(part: &RecordPart, left: &[u8], right: &[u8]) -> Option<PartDifference> {
    let start = part.bytes.start;
    let end = part.bytes.end;
    let a = present(left, start..end);
    let b = present(right, start..end);
    let differing = a
        .iter()
        .enumerate()
        .filter(|&(index, x)| b.get(index) != Some(x))
        .count()
        .strict_add(b.len().saturating_sub(a.len()));
    if differing > 0 {
        Some(PartDifference {
            part: part.name.to_owned(),
            bytes: differing,
        })
    } else {
        None
    }
}

pub fn differences(left: &[u8], right: &[u8]) -> Vec<PartDifference> {
    let length = if left.len() == right.len() {
        None
    } else {
        Some(PartDifference {
            part: "length".to_owned(),
            bytes: left.len().abs_diff(right.len()),
        })
    };
    PARTS
        .iter()
        .filter_map(|part| part_difference(part, left, right))
        .chain(length)
        .collect()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<String>>()
        .concat()
}

#[cfg(test)]
mod tests;

struct Rung {
    frame: u64,
    sha: String,
}

impl Rung {
    fn read(manifest: &Path, line: &str) -> Result<Self, String> {
        let (number, sha) = line
            .split_once(' ')
            .ok_or_else(|| format!("{}: {line}", manifest.display()))?;
        let frame = number
            .parse()
            .map_err(|error| format!("{}: {line}: {error}", manifest.display()))?;
        Ok(Self {
            frame,
            sha: sha.trim().to_owned(),
        })
    }
}
