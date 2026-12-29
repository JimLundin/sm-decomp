use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use oracle::lsnes::{executable, executable_sha256};

use oracle_record::cache::Cache;
use oracle_record::lock::{Lock, Row, RowId, Sha256, Start};

const USAGE: &str = "cache-check LOCK [BUNDLE CACHE ROW [[--carry-watches] WATCH_PCS]]";

fn require_pin(path: &Path, expected: Sha256) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if Sha256::of(&bytes) == expected {
        Ok(())
    } else {
        Err(format!("{}: does not match the lock", path.display()))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WatchReport {
    Frames,
    Addresses,
}

impl WatchReport {
    fn requested(options: &[String]) -> Result<Self, String> {
        match options {
            [] | [_] => Ok(Self::Frames),
            [option, _] if option == "--carry-watches" => Ok(Self::Addresses),
            _ => Err(USAGE.to_owned()),
        }
    }
}

fn require_watches(
    captured: Vec<u32>,
    requested: &str,
    report: WatchReport,
    id: &str,
) -> Result<Vec<u32>, String> {
    match requested {
        "" => Ok(captured),
        listed => listed
            .split(',')
            .try_fold(captured, |held, at| require_watch(held, at, report, id)),
    }
}

fn require_watch(
    captured: Vec<u32>,
    address: &str,
    report: WatchReport,
    id: &str,
) -> Result<Vec<u32>, String> {
    let pc = oracle::cli::watch_pc(address)
        .ok_or_else(|| format!("invalid watch address: {address}"))?;
    if captured.contains(&pc) {
        Ok(captured)
    } else {
        add_watch(captured, pc, report, id)
    }
}

fn add_watch(
    mut captured: Vec<u32>,
    pc: u32,
    report: WatchReport,
    id: &str,
) -> Result<Vec<u32>, String> {
    match report {
        WatchReport::Frames => Err(format!("{id}: cache did not watch {pc:06x}")),
        WatchReport::Addresses => {
            captured.push(pc);
            Ok(captured)
        }
    }
}

fn require_absent(words: &Path) -> Result<(), String> {
    if words.exists() {
        Err(format!("{}: missing seed_words pin", words.display()))
    } else {
        Ok(())
    }
}

fn run(args: &[String]) -> Result<String, String> {
    match args {
        [lock_path] => {
            Lock::read(Path::new(lock_path)).map(|lock| format!("{}\n", lock.rows.len()))
        }
        [lock_path, bundle_path, cache_root, id, options @ ..] => {
            check([lock_path, bundle_path, cache_root], id, options)
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn require_seed_pins(bundle: &Path, row: &Row, id: &str) -> Result<(), String> {
    if let Start::Seed { capture, index } = &row.start {
        let state = bundle
            .join("seeds")
            .join(capture)
            .join(format!("{index:04}.lss"));
        let record = row
            .seed_record
            .ok_or_else(|| format!("{id}: seeded start has no seed_record pin"))?;
        require_pin(&state, record)?;
        let words = state.with_extension("words");
        match row.seed_words {
            Some(pin) => require_pin(&words, pin),
            None => require_absent(&words),
        }?;
    }
    Ok(())
}

fn require_recorder(cache: &Cache, lock: &Lock, id: &str) -> Result<(), String> {
    let lsnes =
        executable_sha256().map_err(|error| format!("{}: {error}", executable().display()))?;
    if cache.recorder().lsnes == lsnes {
        Ok(())
    } else {
        Err(format!("{id}: recorded by another lsnes"))
    }?;
    if cache.recorder().server == lock.header.oracle.server {
        Ok(())
    } else {
        Err(format!("{id}: recorded by another server"))
    }
}

fn require_indexed(cache: &Cache, id: &str) -> Result<(), String> {
    let end = match cache.entries().last() {
        Some(entry) => entry.offset.saturating_add(entry.length),
        None => 0,
    };
    if end <= cache.bytes() {
        Ok(())
    } else {
        Err(format!("{id}: incomplete lean cache"))
    }?;
    if end == cache.bytes() {
        Ok(())
    } else {
        Err(format!("{id}: unindexed cache bytes"))
    }
}

fn check(paths: [&String; 3], id: &String, options: &[String]) -> Result<String, String> {
    let [lock_path, bundle_path, cache_root] = paths;
    let report = WatchReport::requested(options)?;
    let requested = options.last().map(String::as_str).unwrap_or_default();
    let lock = Lock::read(Path::new(lock_path))?;
    let row = lock
        .row(&RowId(id.clone()))
        .ok_or_else(|| format!("{id}: not in the lock"))?;
    let bundle = Path::new(bundle_path);
    require_pin(&bundle.join("pads").join(format!("{id}.pads")), row.pads)?;
    require_seed_pins(bundle, row, id)?;

    let root = Path::new(cache_root);
    if root.join(id).join("lean.txt").is_file() {
        Ok(())
    } else {
        Err(format!("{id}: no lean cache index"))
    }?;
    let invalid = |error| format!("{id}: {error}");
    let mut cache = Cache::open(root, row).map_err(invalid)?;
    require_recorder(&cache, &lock, id)?;
    let captured = require_watches(cache.watched().to_vec(), requested, report, id)?;
    require_indexed(&cache, id)?;
    for record in cache.records() {
        let _ = record.map_err(invalid)?;
    }
    match report {
        WatchReport::Addresses => {
            let addresses: Vec<String> = captured.iter().map(|pc| format!("{pc:06x}")).collect();
            Ok(format!("{}\n", addresses.join(",")))
        }
        WatchReport::Frames => Ok(format!("{}\n", row.frames.count())),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(report) => match std::io::stdout().lock().write_all(report.as_bytes()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        },
        Err(message) => {
            let _ = writeln!(std::io::stderr().lock(), "cache-check: {message}");
            ExitCode::FAILURE
        }
    }
}
