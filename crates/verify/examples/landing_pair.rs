//! Observer-only experiment for the first upright soft landing on a pair of recordings.

use oracle_record::NmiKind;
use serde::Deserialize;
use std::error::Error;
use std::io::{self, Write};
use std::path::Path;
use verify::cache::Cache;
use verify::lock::{Frame, Lock, RowId};
use verify::source::SAMUS_X_POS;

#[derive(Deserialize)]
struct Recipe {
    control_row: String,
    candidate_row: String,
    event: Event,
}

#[derive(Deserialize)]
struct Event {
    watch: Vec<u32>,
    sequence: Vec<u32>,
    control_cut: u64,
    candidate_cut: u64,
}

struct Landing {
    cut: Frame,
    x: u16,
}

fn landing(
    root: &Path,
    lock: &Lock,
    row_id: &str,
    event: &Event,
) -> Result<Landing, Box<dyn Error>> {
    let row = lock.row(&RowId(row_id.to_owned())).ok_or("missing row")?;
    let mut cache = Cache::open(root, row)?;
    if !event.watch.iter().all(|pc| cache.watched().contains(pc)) {
        return Err("missing requested watch".into());
    }
    let entry = *event.sequence.first().ok_or("missing event sequence")?;
    for record in cache.records() {
        let (cut, record) = record?;
        if record.hits.iter().any(|hit| hit.pc == entry) {
            let actual = record
                .hits
                .iter()
                .map(|hit| hit.pc)
                .filter(|pc| event.watch.contains(pc));
            if !actual.eq(event.sequence.iter().copied())
                || record.nmi().map(|nmi| nmi.kind) != Some(NmiKind::Requested)
            {
                return Err(format!(
                    "cut {}: first upright response is outside the selected soft landing",
                    cut.0
                )
                .into());
            }
            return Ok(Landing {
                cut,
                x: SAMUS_X_POS.read(&record.wram)?,
            });
        }
    }
    Err("upright response absent".into())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let recipe: Recipe = toml::from_str(&std::fs::read_to_string(
        args.next().ok_or("missing recipe")?,
    )?)?;
    let lock = Lock::read(Path::new(&args.next().ok_or("missing lock")?))?;
    let root = args.next().ok_or("missing cache")?;
    let root = Path::new(&root);
    let control = landing(root, &lock, &recipe.control_row, &recipe.event)?;
    let candidate = landing(root, &lock, &recipe.candidate_row, &recipe.event)?;
    for (id, observed, expected) in [
        (&recipe.control_row, control.cut.0, recipe.event.control_cut),
        (
            &recipe.candidate_row,
            candidate.cut.0,
            recipe.event.candidate_cut,
        ),
    ] {
        if observed != expected {
            return Err(format!("{id} first_upright_soft_touchdown: expected cut {expected}, observed cut {observed}").into());
        }
    }
    if candidate.x == control.x {
        return Err("landing whole-pixel X is equal".into());
    }
    let mut receipt = io::stdout().lock();
    writeln!(receipt, "control_cut = {}", control.cut.0)?;
    writeln!(receipt, "candidate_cut = {}", candidate.cut.0)?;
    writeln!(receipt, "landing_x_differs = true")?;
    Ok(())
}
