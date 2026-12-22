use crate::record::{ApuAccessKind, FrameRecord, Hit, NmiKind};
use std::collections::BTreeMap;
use std::fmt::Write as _;

pub const HDMA_HANDLER_RETURNS: [u32; 2] = [0x88_8516, 0x88_851b];
pub const DECOMPRESSION_ENTRIES: [u32; 2] = [0x80_b119, 0x80_b271];
pub const DECOMPRESSION_RETURNS: [u32; 2] = [0x80_b13f, 0x80_b296];
pub const PEEK: u32 = 0x47;
pub const WATCHED: [u32; 6] = [
    HDMA_HANDLER_RETURNS[0],
    HDMA_HANDLER_RETURNS[1],
    DECOMPRESSION_ENTRIES[0],
    DECOMPRESSION_ENTRIES[1],
    DECOMPRESSION_RETURNS[0],
    DECOMPRESSION_RETURNS[1],
];

fn word(wram: &[u8], address: usize) -> u16 {
    u16::from_le_bytes([wram[address], wram[address + 1]])
}

const DOOR_STATES: [u16; 3] = [0x09, 0x0a, 0x0b];

#[derive(Clone, Copy, Debug)]
struct Decompression {
    entry: u32,
    source: u32,
    start: (usize, u16),
    end: Option<(usize, u16)>,
}

#[derive(Clone, Debug)]
struct Frame {
    overrun: Option<u32>,
    room: u16,
    door: u16,
    state: u16,
    hdma_end: Option<u16>,
    apu_writes: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Measurements {
    frames: Vec<Frame>,
    decompressions: Vec<Decompression>,
    open_decompression: Option<usize>,
    cpu_port_writes: [usize; 4],
    cpu_port_reads: [usize; 4],
}

impl Measurements {
    pub fn frame(&mut self, record: &FrameRecord) {
        let index = self.frames.len();
        for hit in &record.hits {
            self.decompression(index, hit);
        }
        let hdma_end = record
            .hits
            .iter()
            .filter(|hit| HDMA_HANDLER_RETURNS.contains(&hit.pc))
            .map(|hit| hit.beam.v)
            .next_back();
        for access in &record.apu_log {
            let port = usize::from(access.port & 3);
            match access.kind {
                ApuAccessKind::CpuWrite => self.cpu_port_writes[port] += 1,
                ApuAccessKind::CpuRead => self.cpu_port_reads[port] += 1,
            }
        }
        let apu_writes = record
            .apu_log
            .iter()
            .filter(|access| access.kind == ApuAccessKind::CpuWrite)
            .count();
        self.frames.push(Frame {
            overrun: record
                .nmi()
                .filter(|nmi| nmi.kind == NmiKind::Overrun)
                .map(|nmi| nmi.interrupted_pc),
            room: word(&record.wram, 0x079b),
            door: word(&record.wram, 0x078d),
            state: word(&record.wram, 0x0998),
            hdma_end,
            apu_writes,
        });
    }

    fn decompression(&mut self, index: usize, hit: &Hit) {
        let (pc, beam) = (hit.pc, hit.beam);
        if DECOMPRESSION_ENTRIES.contains(&pc) {
            let [low, high, bank, _] = hit.peek;
            let source = u32::from_le_bytes([low, high, bank, 0]);
            self.open_decompression = Some(self.decompressions.len());
            self.decompressions.push(Decompression {
                entry: pc,
                source,
                start: (index, beam.v),
                end: None,
            });
        } else if DECOMPRESSION_RETURNS.contains(&pc)
            && let Some(open) = self.open_decompression.take()
        {
            self.decompressions[open].end = Some((index, beam.v));
        }
    }

    pub fn report(&self, rom: &[u8]) -> String {
        let mut text = String::new();
        let frames = self.frames.len();
        let overrun = self
            .frames
            .iter()
            .filter(|frame| frame.overrun.is_some())
            .count();
        let _ = writeln!(
            text,
            "- frames {frames}, busy (overrun NMI) frames {overrun}"
        );
        for span in consecutive_frames(&self.frames, |frame| frame.overrun.is_some()) {
            busy_report(&mut text, &self.frames, span);
        }
        for span in consecutive_frames(&self.frames, |frame| DOOR_STATES.contains(&frame.state)) {
            door_report(&mut text, &self.frames, span);
        }
        for call in &self.decompressions {
            let (output, commands) = decompressed_size(rom, call.source);
            let mix: Vec<String> = commands
                .iter()
                .enumerate()
                .filter(|&(_, &count)| count > 0)
                .map(|(command, count)| format!("{command}:{count}"))
                .collect();
            let duration = decompression_duration(call);
            let _ = writeln!(
                text,
                "  - decompression ${:06X} at frame {} line {}: source ${:06X}, {output} bytes out, commands {}; {duration}",
                call.entry,
                call.start.0,
                call.start.1,
                call.source,
                mix.join(" ")
            );
        }
        let ends: Vec<u16> = self
            .frames
            .iter()
            .filter_map(|frame| frame.hdma_end)
            .collect();
        if !ends.is_empty() {
            let mut sorted = ends.clone();
            sorted.sort_unstable();
            let _ = writeln!(
                text,
                "- HDMA object handler finished on {} frames: line min {}, median {}, max {}",
                ends.len(),
                sorted[0],
                sorted[sorted.len() / 2],
                sorted[sorted.len() - 1]
            );
        }
        let _ = writeln!(
            text,
            "- APU ports: CPU writes {:?}, CPU reads {:?} (ports 0-3)",
            self.cpu_port_writes, self.cpu_port_reads
        );
        text
    }
}

fn consecutive_frames(frames: &[Frame], include: impl Fn(&Frame) -> bool) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    for (index, _) in frames
        .iter()
        .enumerate()
        .filter(|(_, frame)| include(frame))
    {
        match spans.last_mut() {
            Some((_, end)) if *end + 1 == index => *end = index,
            _ => spans.push((index, index)),
        }
    }
    spans
}

fn busy_report(text: &mut String, frames: &[Frame], (first, last): (usize, usize)) {
    let before = &frames[first.saturating_sub(1)];
    let after = &frames[(last + 1).min(frames.len() - 1)];
    let mut pcs: BTreeMap<u32, usize> = BTreeMap::new();
    for frame in &frames[first..=last] {
        *pcs.entry(frame.overrun.unwrap_or_default()).or_default() += 1;
    }
    let mut pcs: Vec<(usize, u32)> = pcs.into_iter().map(|(pc, count)| (count, pc)).collect();
    pcs.sort_unstable_by(|a, b| b.cmp(a));
    let histogram: Vec<String> = pcs
        .iter()
        .take(4)
        .map(|(count, pc)| format!("${pc:06X}:{count}"))
        .collect();
    let _ = writeln!(
        text,
        "  - busy span frames {first}-{last} ({} frames): room {:04X} -> {:04X}, door {:04X}; interrupted {}",
        last - first + 1,
        before.room,
        after.room,
        after.door,
        histogram.join(" ")
    );
}

fn door_report(text: &mut String, frames: &[Frame], (first, last): (usize, usize)) {
    let busy = frames[first..=last]
        .iter()
        .filter(|frame| frame.overrun.is_some())
        .count();
    let uploads: usize = frames[first..=last]
        .iter()
        .map(|frame| frame.apu_writes)
        .sum();
    let _ = writeln!(
        text,
        "  - door transition frames {first}-{last} ({} frames, {busy} busy): room {:04X} -> {:04X}; APU port writes {uploads}",
        last - first + 1,
        frames[first.saturating_sub(1)].room,
        frames[(last + 1).min(frames.len() - 1)].room
    );
}

fn decompression_duration(call: &Decompression) -> String {
    let Some((frame, line)) = call.end else {
        return "unfinished".to_owned();
    };
    let lines = ((frame - call.start.0) * 262 + usize::from(line))
        .saturating_sub(usize::from(call.start.1));
    format!("{lines} lines")
}

fn next_command(next: &mut impl FnMut() -> Option<u8>) -> Option<(u8, usize)> {
    let header = next()?;
    match header >> 5 {
        7 if header == 0xff => None,
        7 => {
            let low = next()?;
            let length = (usize::from(header & 3) << 8) | usize::from(low);
            Some(((header >> 2) & 7, length + 1))
        }
        command => Some((command, usize::from(header & 0x1f) + 1)),
    }
}

pub fn decompressed_size(rom: &[u8], source: u32) -> (usize, [usize; 8]) {
    let mut address = source;
    let mut next = || {
        let bank = (address >> 16) & 0x7f;
        const { assert!(usize::BITS >= 22) };
        let offset = usize::try_from((bank << 15) | (address & 0x7fff))
            .expect("22-bit ROM offset fits usize");
        address = if address & 0xffff == 0xffff {
            ((address & 0xff_0000) + 0x1_0000) | 0x8000
        } else {
            address + 1
        };
        rom.get(offset).copied()
    };
    let mut output = 0;
    let mut commands = [0; 8];
    while let Some((command, length)) = next_command(&mut next) {
        commands[usize::from(command)] += 1;
        output += length;
        let parameters = match command {
            0 => length,
            2 | 4 | 5 => 2,
            _ => 1,
        };
        for _ in 0..parameters {
            next();
        }
    }
    (output, commands)
}
