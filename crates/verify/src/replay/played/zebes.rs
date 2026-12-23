use super::{
    Report, Stop,
    rows::{ReportSeed, Rows, SeededCuts},
};
use crate::replay::{data_failure, result::Outcome, zebes};
use std::path::Path;

const SEED: &[&str] = &[
    "station blackout, carried health, landing destination, palette and sprite buffer",
    "carried video including the affine graphics",
];
const BORROWED: &[&str] = &["work completion (T1)"];
pub(crate) const MASKED: &[&str] = &[
    "interrupted setup frames (E2, T1)",
    "the composed scene outside the sampled pixels",
    "Landing Site room initialization (R2)",
];

pub(crate) fn play(
    rows: &mut Rows<'_>,
    rom: &Path,
    row: &str,
    SeededCuts {
        seed: mut previous,
        cuts,
    }: SeededCuts,
) -> Result<Report, Outcome> {
    let &start = cuts.start();
    let report_seed = ReportSeed {
        row,
        start,
        seed_held: SEED,
    };

    let &end = cuts.end();
    let mut production = zebes::admit_seed(rom, &previous)?;
    let mut held = 0u64;
    for cut in start.saturating_add(1)..=end {
        rows.admit(BORROWED, MASKED);
        let current = rows.record(cut)?;
        if current.video_frame != previous.video_frame.wrapping_add(1) {
            return Err(data_failure(Some(cut), "played flight row join"));
        }
        if let Err(outcome) = zebes::play_cut(&mut production, &previous, &current, cut) {
            return Ok(rows.report(report_seed, held, Stop::At(outcome)));
        }
        held = held.saturating_add(1);
        previous = current;
    }
    Ok(rows.report(report_seed, held, Stop::End))
}
