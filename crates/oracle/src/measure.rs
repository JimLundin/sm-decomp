use oracle_record::{ApuAccessKind, FrameRecord, Hit, NmiKind};
use std::collections::BinaryHeap;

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
    let Some(&[low, high, ..]) = wram.get(address..) else {
        return Err(format!("work RAM too short for word at {address:05X}"));
    };
    Ok(u16::from_le_bytes([low, high]))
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

impl Decompression {
    const fn returned_at(&mut self, end: BeamMoment) {
        self.end = Some(end);
    }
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

#[derive(Clone, Copy)]
enum Watch {
    Busy,
    Door,
}

impl Watch {
    fn is_watched(self, frame: &Frame) -> bool {
        match self {
            Self::Busy => frame.overrun.is_some(),
            Self::Door => DOOR_STATES.contains(&frame.state),
        }
    }
}

#[derive(Debug, Default)]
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
        } else if DECOMPRESSION_RETURNS.contains(&pc) {
            self.decompression_returned(BeamMoment {
                frame: index,
                line: beam.v,
            });
        }
    }

    fn decompression_returned(&mut self, moment: BeamMoment) {
        if let Some(call) = self
            .open_decompression
            .take()
            .and_then(|open| self.decompressions.get_mut(open))
        {
            call.returned_at(moment);
        }
    }

    fn report_hdma(&self) -> String {
        let ends: Vec<u16> = self
            .frames
            .iter()
            .filter_map(|frame| frame.hdma_end)
            .collect::<BinaryHeap<u16>>()
            .into_sorted_vec();
        match (ends.first(), ends.get(ends.len() / 2), ends.last()) {
            (Some(min), Some(median), Some(max)) => format!(
                "- HDMA object handler finished on {} frames: line min {}, median {}, max {}\n",
                ends.len(),
                min,
                median,
                max
            ),
            _ => String::new(),
        }
    }

    fn spans(&self, include: Watch) -> Vec<Span> {
        consecutive_frames(&self.frames, include)
            .into_iter()
            .filter_map(|run| span(&self.frames, run))
            .collect()
    }

    pub fn report(&self, rom: &[u8]) -> String {
        let frames = self.frames.len();
        let overrun = self
            .frames
            .iter()
            .filter(|frame| frame.overrun.is_some())
            .count();
        let summary = format!("- frames {frames}, busy (overrun NMI) frames {overrun}\n");
        let busy = self.spans(Watch::Busy);
        let doors = self.spans(Watch::Door);
        let ports = format!(
            "- APU ports: CPU writes {:?}, CPU reads {:?} (ports 0-3)\n",
            self.cpu_port_writes, self.cpu_port_reads
        );
        std::iter::once(summary)
            .chain(busy.iter().map(busy_report))
            .chain(doors.iter().map(door_report))
            .chain(
                self.decompressions
                    .iter()
                    .map(|call| decompression_report(call, rom)),
            )
            .chain([self.report_hdma(), ports])
            .collect()
    }
}

fn decompression_report(call: &Decompression, rom: &[u8]) -> String {
    let DecompressedSize { output, commands } = inspect_commands(rom, call.source);
    let mix: Vec<String> = commands
        .iter()
        .enumerate()
        .filter(|&(_, &count)| count > 0)
        .map(|(command, count)| format!("{command}:{count}"))
        .collect();
    let duration = decompression_duration(call);
    format!(
        "  - decompression ${:06X} at frame {} line {}: source ${:06X}, {output} bytes out, commands {}; {duration}\n",
        call.entry,
        call.start.frame,
        call.start.line,
        call.source,
        mix.join(" ")
    )
}

#[derive(Clone, Copy)]
struct FrameRun {
    first: usize,
    last: usize,
}

fn consecutive_frames(frames: &[Frame], include: Watch) -> Vec<FrameRun> {
    let included: Vec<usize> = frames
        .iter()
        .enumerate()
        .filter(|(_, frame)| include.is_watched(frame))
        .map(|(index, _)| index)
        .collect();
    included
        .chunk_by(|&earlier, &later| earlier.checked_add(1) == Some(later))
        .filter_map(frame_run)
        .collect()
}

fn frame_run(indices: &[usize]) -> Option<FrameRun> {
    Some(FrameRun {
        first: indices.first().copied()?,
        last: indices.last().copied()?,
    })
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

#[derive(PartialEq, Eq)]
struct InterruptedAddress {
    count: usize,
    pc: u32,
}

fn interrupted_address(run: &[u32]) -> Option<InterruptedAddress> {
    run.first().map(|&pc| InterruptedAddress {
        count: run.len(),
        pc,
    })
}

fn busy_report(found: &Span) -> String {
    let Span {
        run: FrameRun { first, last },
        before,
        during,
        after,
    } = found;
    let mut ranked = during
        .iter()
        .filter_map(|frame| frame.overrun)
        .collect::<BinaryHeap<u32>>()
        .into_sorted_vec()
        .chunk_by(u32::eq)
        .filter_map(interrupted_address)
        .collect::<Vec<InterruptedAddress>>();
    ranked.sort_by(|left, right| left.count.cmp(&right.count).then(left.pc.cmp(&right.pc)));
    let histogram: Vec<String> = ranked
        .iter()
        .rev()
        .take(4)
        .map(|InterruptedAddress { pc, count }| format!("${pc:06X}:{count}"))
        .collect();
    format!(
        "  - busy span frames {first}-{last} ({} frames): room {:04X} -> {:04X}, door {:04X}; interrupted {}\n",
        during.len(),
        before.room,
        after.room,
        after.door,
        histogram.join(" ")
    )
}

fn door_report(found: &Span) -> String {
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
    format!(
        "  - door transition frames {first}-{last} ({} frames, {busy} busy): room {:04X} -> {:04X}; APU port writes {uploads}\n",
        during.len(),
        before.room,
        after.room
    )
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
