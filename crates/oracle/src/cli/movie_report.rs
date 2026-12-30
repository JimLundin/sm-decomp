use super::lag_log::{FrameInput, LagFrame};
use super::requests::{LagComparison, SeedReport};
use super::{RoomSeed, differing, word};
use crate::{FrameRecord, PadPoll};
use std::collections::VecDeque;
use std::path::PathBuf;

const fn word_difference(name: &str, actual: u16, expected: u16) -> Option<&str> {
    if actual == expected { None } else { Some(name) }
}

pub(super) fn lag_difference(
    frame: usize,
    record: &FrameRecord,
    row: &LagFrame,
    comparison: LagComparison,
) -> Result<Option<String>, String> {
    let w = |address| word(&record.wram, address);
    let input = match record.nmi().map(|nmi| nmi.pad_poll) {
        Some(PadPoll::Read) => FrameInput::Read,
        Some(PadPoll::Skipped) | None => FrameInput::Unread,
    };
    let positions = [
        word_difference("game state", w(0x0998)?, row.game_state),
        word_difference("room", w(0x079b)?, row.room),
        word_difference("Samus X", w(0x0af6)?, row.x),
        word_difference("Samus Y", w(0x0afa)?, row.y),
    ];
    let timing = [
        word_difference("frame counter", w(0x05b6)?, row.frame_counter),
        word_difference("NMI counter", w(0x05b8)?, row.nmi_counter),
    ];
    let checks = match comparison {
        LagComparison::Full => timing.as_slice(),
        LagComparison::Positions => &[],
    };
    let lag = if comparison == LagComparison::Full && input != row.input {
        Some("lag flag")
    } else {
        None
    };
    let differences: Vec<&str> = checks
        .iter()
        .copied()
        .flatten()
        .chain(lag)
        .chain(positions.iter().copied().flatten())
        .collect();
    Ok(differences_line(frame, &differences))
}

fn differences_line(frame: usize, differences: &[&str]) -> Option<String> {
    if differences.is_empty() {
        None
    } else {
        Some(format!(
            "frame {frame}: {} fields differ [{}]",
            differences.len(),
            differences.join(", ")
        ))
    }
}

pub(super) struct SeedObserver {
    seeds: Vec<RoomSeed>,
    directory: PathBuf,
    history: VecDeque<Vec<u8>>,
    next: usize,
    matched: usize,
    checked: usize,
    report_style: SeedReport,
}

impl SeedObserver {
    pub(super) const fn new(
        seeds: Vec<RoomSeed>,
        directory: PathBuf,
        report_style: SeedReport,
    ) -> Self {
        Self {
            seeds,
            directory,
            history: VecDeque::new(),
            next: 0,
            matched: 0,
            checked: 0,
            report_style,
        }
    }

    pub(super) fn observe(&mut self, frame: u64, record: &FrameRecord) -> Result<(), String> {
        self.history.push_back(record.wram.clone());
        if self.history.len() > 7 {
            let _ = self.history.pop_front();
        }
        while let Some(seed) = self
            .seeds
            .get(self.next)
            .filter(|seed| matches!(seed.movie_frame.checked_add(3), Some(ready) if ready <= frame))
        {
            self.next = self.next.strict_add(1);
            let matched = captured_seed(
                seed,
                SeedFrame {
                    frame,
                    history: &self.history,
                },
                &self.directory,
                self.report_style,
            )?;
            self.tally(matched);
        }
        Ok(())
    }

    const fn tally(&mut self, room: Option<SeedRoom>) {
        match room {
            Some(SeedRoom::Same) => {
                self.checked = self.checked.strict_add(1);
                self.matched = self.matched.strict_add(1);
            }
            Some(SeedRoom::Different) => self.checked = self.checked.strict_add(1),
            None => (),
        }
    }

    pub(super) fn print_summary(&self) -> Result<(), String> {
        write!(
            super::Output::Line,
            "room seeds in the same room: {} of {}",
            self.matched,
            self.checked
        )
    }
}

pub(super) struct SeedFrame<'a> {
    pub frame: u64,
    pub history: &'a VecDeque<Vec<u8>>,
}

fn captured_seed(
    seed: &RoomSeed,
    observed: SeedFrame<'_>,
    directory: &std::path::Path,
    report_style: SeedReport,
) -> Result<Option<SeedRoom>, String> {
    let Some(capture) = crate::seed::optional_capture_wram(directory, seed.room_index)? else {
        return Ok(None);
    };
    let comparison = seed_comparison(seed, observed, &capture, report_style)?;
    write!(super::Output::Report, "{}", comparison.report)?;
    Ok(Some(comparison.room))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SeedRoom {
    Same,
    Different,
}

pub(super) struct SeedComparison {
    pub room: SeedRoom,
    pub report: String,
}

impl std::fmt::Display for SeedRoom {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Same => "match",
            Self::Different => "DIFFERS",
        })
    }
}

pub(super) fn seed_comparison(
    seed: &RoomSeed,
    SeedFrame { frame, history }: SeedFrame<'_>,
    capture: &[u8],
    report_style: SeedReport,
) -> Result<SeedComparison, String> {
    let counts: Vec<usize> = history
        .iter()
        .map(|wram| differing(wram, capture))
        .collect();
    let (offset, best) = counts
        .iter()
        .copied()
        .enumerate()
        .min_by_key(|&(_, count)| count)
        .ok_or("no frames for seed comparison")?;
    let age = history.len().strict_sub(offset);
    let at = i128::from(frame)
        .strict_sub(i128::try_from(age).map_err(|error| error.to_string())?)
        .strict_sub(i128::from(seed.movie_frame));
    let wram = history.get(offset).ok_or("missing seed frame")?;
    let room = if oracle_record::room_seeds::Room(u32::from(word(wram, 0x079b)?)) == seed.room {
        SeedRoom::Same
    } else {
        SeedRoom::Different
    };
    let ranged = match report_style {
        SeedReport::Ranges => range_report(&counts, wram, capture),
        SeedReport::Summary => String::new(),
    };
    let report = format!(
        "{ranged}seed {:4} frame {:6}: room {}; WRAM bytes differing {best} at frame offset {at:+}\n",
        seed.room_index, seed.movie_frame, room
    );
    Ok(SeedComparison { room, report })
}

fn range_report(counts: &[usize], wram: &[u8], capture: &[u8]) -> String {
    let ranges = ranges(wram, capture);
    let lines = ranges
        .iter()
        .take(60)
        .map(DifferenceRange::line)
        .collect::<Vec<String>>()
        .concat();
    format!(
        "  differing per frame, oldest first: {counts:?}\n{lines}  {} ranges\n",
        ranges.len()
    )
}

struct DifferenceRange {
    start: usize,
    end: usize,
    count: usize,
}

impl DifferenceRange {
    const fn extend_to(&mut self, address: usize) {
        self.end = address;
        self.count = self.count.strict_add(1);
    }

    fn line(&self) -> String {
        let Self { start, end, count } = self;
        format!("  {start:05X}-{end:05X} {count} bytes\n")
    }
}

fn ranges(left: &[u8], right: &[u8]) -> Vec<DifferenceRange> {
    left.iter()
        .enumerate()
        .filter(|&(address, a)| right.get(address) != Some(a))
        .map(|(address, _)| address)
        .fold(Vec::new(), widen)
}

fn widen(mut ranges: Vec<DifferenceRange>, address: usize) -> Vec<DifferenceRange> {
    match ranges.last_mut() {
        Some(range) if address.abs_diff(range.end) < 16 => range.extend_to(address),
        _ => ranges.push(DifferenceRange {
            start: address,
            end: address,
            count: 1,
        }),
    }
    ranges
}
