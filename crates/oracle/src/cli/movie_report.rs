use super::lag_log::{FrameInput, LagFrame};
use super::requests::{LagComparison, SeedReport};
use super::{RoomSeed, differing, word};
use crate::{FrameRecord, PadPoll};
use std::path::PathBuf;
use std::{collections::VecDeque, fmt::Write};

pub(super) fn lag_difference(
    frame: usize,
    record: &FrameRecord,
    row: &LagFrame,
    comparison: LagComparison,
) -> Option<String> {
    let w = |address| word(&record.wram, address);
    let input = match record.nmi().map(|nmi| nmi.pad_poll) {
        Some(PadPoll::Read) => FrameInput::Read,
        Some(PadPoll::Skipped) | None => FrameInput::Unread,
    };
    let positions = [
        ("game state", w(0x0998), row.game_state),
        ("room", w(0x079b), row.room),
        ("Samus X", w(0x0af6), row.x),
        ("Samus Y", w(0x0afa), row.y),
    ];
    let timing = [
        ("frame counter", w(0x05b6), row.frame_counter),
        ("NMI counter", w(0x05b8), row.nmi_counter),
    ];
    let (timing, lag) = match comparison {
        LagComparison::Full => {
            let lag = if input != row.input {
                Some("lag flag")
            } else {
                None
            };
            (timing.as_slice(), lag)
        }
        LagComparison::Positions => (&[][..], None),
    };
    let changed_word = |&(name, actual, expected)| {
        if actual != expected { Some(name) } else { None }
    };
    let differences: Vec<_> = timing
        .iter()
        .filter_map(changed_word)
        .chain(lag)
        .chain(positions.iter().filter_map(changed_word))
        .collect();
    if differences.is_empty() {
        return None;
    }
    Some(format!(
        "frame {frame}: {} fields differ [{}]",
        differences.len(),
        differences.join(", ")
    ))
}

pub(super) struct SeedObserver {
    seeds: Vec<RoomSeed>,
    directory: PathBuf,
    history: VecDeque<Box<[u8]>>,
    next: usize,
    matched: usize,
    checked: usize,
    report_style: SeedReport,
}

impl SeedObserver {
    pub(super) fn new(seeds: Vec<RoomSeed>, directory: PathBuf, report_style: SeedReport) -> Self {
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

    pub(super) fn observe(&mut self, frame: u64, record: &FrameRecord) {
        self.history.push_back(record.wram.clone());
        if self.history.len() > 7 {
            self.history.pop_front();
        }
        while let Some(seed) = self
            .seeds
            .get(self.next)
            .filter(|seed| seed.movie_frame + 3 <= frame)
        {
            self.next += 1;
            let matched = captured_seed(
                seed,
                SeedFrame {
                    frame,
                    history: &self.history,
                },
                &self.directory,
                self.report_style,
            );
            self.tally(matched);
        }
    }

    fn tally(&mut self, room: Option<SeedRoom>) {
        match room {
            Some(SeedRoom::Same) => {
                self.checked += 1;
                self.matched += 1;
            }
            Some(SeedRoom::Different) => self.checked += 1,
            None => (),
        }
    }

    pub(super) fn print_summary(self) {
        println!(
            "room seeds in the same room: {} of {}",
            self.matched, self.checked
        );
    }
}

pub(super) struct SeedFrame<'a> {
    pub frame: u64,
    pub history: &'a VecDeque<Box<[u8]>>,
}

fn captured_seed(
    seed: &RoomSeed,
    observed: SeedFrame<'_>,
    directory: &std::path::Path,
    report_style: SeedReport,
) -> Option<SeedRoom> {
    let capture = crate::seed::capture_wram(directory, seed.room_index).ok()?;
    let (matched, report) = seed_comparison(seed, observed, &capture, report_style);
    print!("{report}");
    Some(matched)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SeedRoom {
    Same,
    Different,
}

pub(super) fn seed_comparison(
    seed: &RoomSeed,
    SeedFrame { frame, history }: SeedFrame<'_>,
    capture: &[u8],
    report_style: SeedReport,
) -> (SeedRoom, String) {
    let counts: Vec<usize> = history
        .iter()
        .map(|wram| differing(wram, capture))
        .collect();
    let (best, offset) = counts
        .iter()
        .copied()
        .enumerate()
        .map(|(age, count)| (count, age))
        .min()
        .unwrap_or((usize::MAX, 0));
    let newest = history.len() - 1;
    let at = (frame - 1) as i64 - (newest - offset) as i64 - seed.movie_frame as i64;
    let wram = &history[offset];
    let (matched, room) = if u32::from(word(wram, 0x079b)) == seed.room.0 {
        (SeedRoom::Same, "match")
    } else {
        (SeedRoom::Different, "DIFFERS")
    };
    let mut report = String::new();
    if report_style == SeedReport::Ranges {
        writeln!(report, "  differing per frame, oldest first: {counts:?}").unwrap();
        let ranges = ranges(wram, capture);
        for &(start, end, count) in ranges.iter().take(60) {
            writeln!(report, "  {start:05X}-{end:05X} {count} bytes").unwrap();
        }
        writeln!(report, "  {} ranges", ranges.len()).unwrap();
    }
    writeln!(
        report,
        "seed {:4} frame {:6}: room {}; WRAM bytes differing {best} at frame offset {at:+}",
        seed.room_index, seed.movie_frame, room
    )
    .unwrap();
    (matched, report)
}

fn ranges(left: &[u8], right: &[u8]) -> Vec<(usize, usize, usize)> {
    let mut ranges: Vec<(usize, usize, usize)> = Vec::new();
    for (address, _) in left
        .iter()
        .zip(right)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
    {
        match ranges.last_mut() {
            Some((_, end, count)) if address - *end < 16 => {
                *end = address;
                *count += 1;
            }
            _ => ranges.push((address, address, 1)),
        }
    }
    ranges
}
