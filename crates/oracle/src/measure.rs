use crate::record::{ApuAccessKind, FrameRecord, Hit, NmiKind};
use std::collections::BTreeMap;
use std::fmt::Write;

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

pub(crate) fn word(wram: &[u8], address: usize) -> Result<u16, String> {
    let &pair = wram
        .get(address..)
        .and_then(<[u8]>::first_chunk::<2>)
        .ok_or_else(|| format!("work RAM too short for word at {address:05X}"))?;
    Ok(u16::from_le_bytes(pair))
}

const DOOR_STATES: [u16; 3] = [0x09, 0x0a, 0x0b];

#[derive(Clone, Copy, Debug)]
struct BeamMoment {
    frame: usize,
    line: u16,
}

#[derive(Clone, Copy, Debug)]
struct Decompression {
    entry: u32,
    source: u32,
    start: BeamMoment,
    end: Option<BeamMoment>,
}

#[derive(Clone, Copy, Debug)]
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
    pub fn frame(&mut self, record: &FrameRecord) -> Result<(), String> {
        let room = word(&record.wram, 0x079b)?;
        let door = word(&record.wram, 0x078d)?;
        let state = word(&record.wram, 0x0998)?;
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
        self.count_port_accesses(record)?;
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
            room,
            door,
            state,
            hdma_end,
            apu_writes,
        });
        Ok(())
    }

    fn count_port_accesses(&mut self, record: &FrameRecord) -> Result<(), String> {
        for access in &record.apu_log {
            let port = usize::from(access.port & 3);
            let counts = match access.kind {
                ApuAccessKind::CpuWrite => &mut self.cpu_port_writes,
                ApuAccessKind::CpuRead => &mut self.cpu_port_reads,
            };
            let count = counts.get_mut(port).ok_or("invalid APU port")?;
            *count = count.strict_add(1);
        }
        Ok(())
    }

    fn decompression(&mut self, index: usize, hit: &Hit) {
        let &Hit { pc, beam, .. } = hit;
        if DECOMPRESSION_ENTRIES.contains(&pc) {
            let [low, high, bank, _] = hit.peek;
            let source = u32::from_le_bytes([low, high, bank, 0]);
            self.open_decompression = Some(self.decompressions.len());
            self.decompressions.push(Decompression {
                entry: pc,
                source,
                start: BeamMoment {
                    frame: index,
                    line: beam.v,
                },
                end: None,
            });
        } else if DECOMPRESSION_RETURNS.contains(&pc)
            && let Some(open) = self.open_decompression.take()
            && let Some(call) = self.decompressions.get_mut(open)
        {
            call.end = Some(BeamMoment {
                frame: index,
                line: beam.v,
            });
        }
    }

    fn report_decompressions(&self, text: &mut String, rom: &[u8]) {
        for call in &self.decompressions {
            let DecompressedSize { output, commands } = inspect_commands(rom, call.source);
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
                call.start.frame,
                call.start.line,
                call.source,
                mix.join(" ")
            );
        }
    }

    fn report_hdma(&self, text: &mut String) {
        let ends: Vec<u16> = self
            .frames
            .iter()
            .filter_map(|frame| frame.hdma_end)
            .collect::<std::collections::BinaryHeap<u16>>()
            .into_sorted_vec();
        if let (Some(min), Some(median), Some(max)) =
            (ends.first(), ends.get(ends.len() / 2), ends.last())
        {
            let _ = writeln!(
                text,
                "- HDMA object handler finished on {} frames: line min {}, median {}, max {}",
                ends.len(),
                min,
                median,
                max
            );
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
        for found in consecutive_frames(&self.frames, |frame| frame.overrun.is_some())
            .into_iter()
            .filter_map(|run| span(&self.frames, run))
        {
            busy_report(&mut text, &found);
        }
        for found in consecutive_frames(&self.frames, |frame| DOOR_STATES.contains(&frame.state))
            .into_iter()
            .filter_map(|run| span(&self.frames, run))
        {
            door_report(&mut text, &found);
        }
        self.report_decompressions(&mut text, rom);
        self.report_hdma(&mut text);
        let _ = writeln!(
            text,
            "- APU ports: CPU writes {:?}, CPU reads {:?} (ports 0-3)",
            self.cpu_port_writes, self.cpu_port_reads
        );
        text
    }
}

#[derive(Clone, Copy)]
struct FrameRun {
    first: usize,
    last: usize,
}

fn consecutive_frames(frames: &[Frame], include: impl Fn(&Frame) -> bool) -> Vec<FrameRun> {
    let mut spans: Vec<FrameRun> = Vec::new();
    for (index, _) in frames
        .iter()
        .enumerate()
        .filter(|(_, frame)| include(frame))
    {
        match spans.last_mut() {
            Some(run) if run.last.checked_add(1) == Some(index) => run.last = index,
            _ => spans.push(FrameRun {
                first: index,
                last: index,
            }),
        }
    }
    spans
}

struct Span {
    run: FrameRun,
    before: Frame,
    during: Vec<Frame>,
    after: Frame,
}

fn span(frames: &[Frame], run: FrameRun) -> Option<Span> {
    let FrameRun { first, last } = run;
    Some(Span {
        run,
        before: frames.get(first.saturating_sub(1)).copied()?,
        during: frames.get(first..=last)?.to_vec(),
        after: frames
            .get(last.checked_add(1)?)
            .or_else(|| frames.last())
            .copied()?,
    })
}

struct InterruptedAddress {
    pc: u32,
    count: usize,
}

fn busy_report(text: &mut String, found: &Span) {
    let Span {
        run: FrameRun { first, last },
        before,
        during,
        after,
    } = found;
    let mut pcs: BTreeMap<u32, usize> = BTreeMap::new();
    for pc in during.iter().filter_map(|frame| frame.overrun) {
        let count = pcs.entry(pc).or_default();
        *count = count.strict_add(1);
    }
    let mut ranked: Vec<InterruptedAddress> = pcs
        .into_iter()
        .map(|(pc, count)| InterruptedAddress { pc, count })
        .collect();
    ranked.sort_unstable_by(|a, b| match b.count.cmp(&a.count) {
        std::cmp::Ordering::Equal => b.pc.cmp(&a.pc),
        order @ (std::cmp::Ordering::Less | std::cmp::Ordering::Greater) => order,
    });
    let histogram: Vec<String> = ranked
        .iter()
        .take(4)
        .map(|InterruptedAddress { pc, count }| format!("${pc:06X}:{count}"))
        .collect();
    let _ = writeln!(
        text,
        "  - busy span frames {first}-{last} ({} frames): room {:04X} -> {:04X}, door {:04X}; interrupted {}",
        during.len(),
        before.room,
        after.room,
        after.door,
        histogram.join(" ")
    );
}

fn door_report(text: &mut String, found: &Span) {
    let Span {
        run: FrameRun { first, last },
        before,
        during,
        after,
    } = found;
    let busy = during
        .iter()
        .filter(|frame| frame.overrun.is_some())
        .count();
    let uploads: usize = during.iter().map(|frame| frame.apu_writes).sum();
    let _ = writeln!(
        text,
        "  - door transition frames {first}-{last} ({} frames, {busy} busy): room {:04X} -> {:04X}; APU port writes {uploads}",
        during.len(),
        before.room,
        after.room
    );
}

fn decompression_duration(call: &Decompression) -> String {
    match call.end {
        Some(BeamMoment { frame, line }) => {
            let lines = frame
                .strict_sub(call.start.frame)
                .strict_mul(262)
                .strict_add(usize::from(line))
                .saturating_sub(usize::from(call.start.line));
            format!("{lines} lines")
        }
        None => "unfinished".to_owned(),
    }
}

struct CommandHeader {
    opcode: u8,
    output_bytes: usize,
}

fn next_command(rom: &[u8], address: &mut CommandAddress) -> Option<CommandHeader> {
    let header = address.read(rom)?;
    match header {
        0xff => None,
        0xe0..=0xfe => {
            let low = address.read(rom)?;
            let length = (usize::from(header & 3) << 8) | usize::from(low);
            Some(CommandHeader {
                opcode: (header >> 2) & 7,
                output_bytes: length.strict_add(1),
            })
        }
        _ => Some(CommandHeader {
            opcode: header >> 5,
            output_bytes: usize::from(header & 0x1f).strict_add(1),
        }),
    }
}

struct CommandAddress {
    address: u32,
}

impl CommandAddress {
    fn read(&mut self, rom: &[u8]) -> Option<u8> {
        let address = self.address;
        let bank = (address >> 16) & 0x7f;
        const { assert!(usize::BITS >= 22) };
        let offset = usize::try_from((bank << 15) | (address & 0x7fff)).ok()?;
        self.address = if address & 0xffff == 0xffff {
            (address & 0xff_0000).strict_add(0x1_0000) | 0x8000
        } else {
            address.checked_add(1)?
        };
        rom.get(offset).copied()
    }
}

#[derive(Default)]
struct DecompressedSize {
    output: usize,
    commands: [usize; 8],
}

impl DecompressedSize {
    fn record(&mut self, command: &CommandHeader) {
        if let Some(count) = self.commands.get_mut(usize::from(command.opcode)) {
            *count = count.strict_add(1);
        }
        self.output = self.output.strict_add(command.output_bytes);
    }
}

pub fn decompressed_size(rom: &[u8], source: u32) -> (usize, [usize; 8]) {
    let DecompressedSize { output, commands } = inspect_commands(rom, source);
    (output, commands)
}

fn inspect_commands(rom: &[u8], source: u32) -> DecompressedSize {
    let mut address = CommandAddress { address: source };
    let mut observed = DecompressedSize::default();
    while let Some(command) = next_command(rom, &mut address) {
        let parameters = match command.opcode {
            0 => command.output_bytes,
            2 | 4 | 5 => 2,
            _ => 1,
        };
        observed.record(&command);
        for _ in 0..parameters {
            let _ = address.read(rom);
        }
    }
    observed
}
