use super::{
    Report, Stop,
    rows::{ReportSeed, Rows, SeededCuts},
};
use crate::replay::{data_failure, result::Outcome, zebes};
use game::production::Production;
use oracle_record::FrameRecord;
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

struct Flown {
    previous: FrameRecord,
    held: u64,
}

enum Landing {
    Failed(Outcome),
    Stopped { held: u64, outcome: Outcome },
}

pub(crate) fn play(
    rows: &mut Rows,
    rom: &Path,
    row: &str,
    SeededCuts { seed, cuts }: SeededCuts,
) -> Result<Report, Outcome> {
    let &start = cuts.start();
    let report_seed = ReportSeed {
        row: row.to_owned(),
        start,
        seed_held: SEED.to_vec(),
    };

    let &end = cuts.end();
    let mut production = zebes::admit_seed(rom, &seed)?;
    let flown = (start.saturating_add(1)..=end).try_fold(
        Flown {
            previous: seed,
            held: 0,
        },
        |flown, cut| fly(rows, &mut production, &flown, cut),
    );
    match flown {
        Ok(Flown { held, .. }) => Ok(rows.report(report_seed, held, Stop::End)),
        Err(Landing::Stopped { held, outcome }) => {
            Ok(rows.report(report_seed, held, Stop::At(outcome)))
        }
        Err(Landing::Failed(outcome)) => Err(outcome),
    }
}

fn fly(
    rows: &mut Rows,
    production: &mut Production,
    flown: &Flown,
    cut: u64,
) -> Result<Flown, Landing> {
    rows.admit(BORROWED, MASKED);
    let current = rows.record(cut).map_err(Landing::Failed)?;
    if current.video_frame == flown.previous.video_frame.wrapping_add(1) {
        match zebes::play_cut(production, &flown.previous, &current, cut) {
            Ok(()) => Ok(Flown {
                previous: current,
                held: flown.held.saturating_add(1),
            }),
            Err(outcome) => Err(Landing::Stopped {
                held: flown.held,
                outcome,
            }),
        }
    } else {
        Err(Landing::Failed(data_failure(
            Some(cut),
            "played flight row join",
        )))
    }
}
