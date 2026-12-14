use super::lag_log::LagFrame;
use super::{RoomSeed, differing, word};
use crate::FrameRecord;
use std::path::PathBuf;
use std::{collections::VecDeque, fmt::Write};

pub(super) fn lag_difference(
    frame: usize,
    record: &FrameRecord,
    row: &LagFrame,
    positions_only: bool,
) -> Option<String> {
    let w = |address| word(&record.wram, address);
    let compared = if positions_only { 3 } else { 0 };
    let lagged = u16::from(!matches!(record.nmi(), Some(nmi) if nmi.polled));
    let fields = [
        ("frame counter", w(0x05b6), row.frame_counter),
        ("NMI counter", w(0x05b8), row.nmi_counter),
        ("lag flag", lagged, u16::from(row.lagged)),
        ("game state", w(0x0998), row.game_state),
        ("room", w(0x079b), row.room),
        ("Samus X", w(0x0af6), row.x),
        ("Samus Y", w(0x0afa), row.y),
    ];
    let differences: Vec<_> = fields
        .into_iter()
        .skip(compared)
        .filter(|(_, actual, expected)| actual != expected)
        .map(|(name, _, _)| name)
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
    show_ranges: bool,
}

impl SeedObserver {
    pub(super) fn new(seeds: Vec<RoomSeed>, directory: PathBuf, show_ranges: bool) -> Self {
        Self {
            seeds,
            directory,
            history: VecDeque::new(),
            next: 0,
            matched: 0,
            checked: 0,
            show_ranges,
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
                self.show_ranges,
            );
            self.checked += usize::from(matched.is_some());
            self.matched += usize::from(matched == Some(true));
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
    show_ranges: bool,
) -> Option<bool> {
    let capture = crate::seed::capture_wram(directory, seed.room_index).ok()?;
    let (matched, report) = seed_comparison(seed, observed, &capture, show_ranges);
    print!("{report}");
    Some(matched)
}

pub(super) fn seed_comparison(
    seed: &RoomSeed,
    SeedFrame { frame, history }: SeedFrame<'_>,
    capture: &[u8],
    show_ranges: bool,
) -> (bool, String) {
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
    let matched = u32::from(word(wram, 0x079b)) == seed.room.0;
    let mut report = String::new();
    if show_ranges {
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
        seed.room_index,
        seed.movie_frame,
        if matched { "match" } else { "DIFFERS" }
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
