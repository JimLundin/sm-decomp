use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use verify::replay::{
    self, Sources,
    baseline::BaselineFault,
    index::{Case, CaseId, CaseKind},
    played::{Report, Stop, lag_schedule},
    result::CaseResult,
};

mod catalog;

const USAGE: &str = "replay catalog INDEX BASELINE\n       replay list INDEX [--rule RULE] [--scope scoped|integrated]\n       replay run INDEX [--all | --case ID ... | --rule RULE] [SOURCES] [--write RECEIPT]\n       replay check INDEX --baseline BASELINE [--all | --case ID ... | --rule RULE] [SOURCES] [--shard I/N] [--write RECEIPT]\n       replay merge INDEX --baseline BASELINE [--all | --case ID ... | --rule RULE] --receipt SHARD ... [--write RECEIPT]\n       replay benchmark INDEX [--all | --case ID ... | --rule RULE] [SOURCES]\n       replay played ROW START END --cache CACHE --rom ROM --lock LOCK [--native NATIVE] [--write RECEIPT] [--lag-schedule TOML | --write-lag-schedule TOML] (END may pass ROW into its continuation rows)\n       replay camera-reference LOCK CACHE CONTROL CANDIDATE CUT\n       replay camera-reference --window LOCK CACHE CANDIDATE FIRST LAST\n       replay touchdown-reference LOCK CACHE ROW CUT --write PRIVATE_TOML\n       SOURCES: --cache CACHE --rom ROM --native NATIVE [--bundle BUNDLE]";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Selection {
    Filtered,
    EntireIndex,
}

struct Options {
    ids: Vec<CaseId>,
    rule: Option<String>,
    kind: Option<CaseKind>,
    selection: Selection,
    sources: Sources,
    write: Option<PathBuf>,
    baseline: Option<PathBuf>,
    shard: Option<(usize, usize)>,
    receipts: Vec<PathBuf>,
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        ids: Vec::new(),
        rule: None,
        kind: None,
        selection: Selection::Filtered,
        sources: Sources::default(),
        write: None,
        baseline: None,
        shard: None,
        receipts: Vec::new(),
    };
    let mut remaining = args;
    while let Some((flag, tail)) = remaining.split_first() {
        if flag == "--all" {
            select_all(&mut options)?;
            remaining = tail;
            continue;
        }
        let Some((value, rest)) = tail.split_first() else {
            return Err(USAGE.to_owned());
        };
        parse_flag(&mut options, flag, value)?;
        remaining = rest;
    }
    if options.selection == Selection::EntireIndex
        && (!options.ids.is_empty() || options.rule.is_some() || options.kind.is_some())
    {
        Err("--all conflicts with filters".to_owned())
    } else {
        Ok(options)
    }
}

fn select_all(options: &mut Options) -> Result<(), String> {
    if options.selection == Selection::EntireIndex {
        return Err("duplicate --all".to_owned());
    }
    options.selection = Selection::EntireIndex;
    Ok(())
}

fn parse_flag(options: &mut Options, flag: &str, value: &str) -> Result<(), String> {
    match flag {
        "--case" => options.ids.push(CaseId(value.to_owned())),
        "--rule" if options.rule.is_none() => options.rule = Some(value.to_owned()),
        "--scope" if options.kind.is_none() => options.kind = Some(scope(value)?),
        "--cache" if options.sources.cache.as_os_str().is_empty() => {
            options.sources.cache = PathBuf::from(value);
        }
        "--bundle" if options.sources.bundle.as_os_str().is_empty() => {
            options.sources.bundle = PathBuf::from(value);
        }
        "--rom" if options.sources.rom.as_os_str().is_empty() => {
            options.sources.rom = PathBuf::from(value);
        }
        "--native" if options.sources.native.as_os_str().is_empty() => {
            options.sources.native = PathBuf::from(value);
        }
        "--receipt" => options.receipts.push(PathBuf::from(value)),
        "--write" if options.write.is_none() => options.write = Some(PathBuf::from(value)),
        "--baseline" if options.baseline.is_none() => {
            options.baseline = Some(PathBuf::from(value));
        }
        "--shard" if options.shard.is_none() => options.shard = Some(shard(value)?),
        _ => return Err(USAGE.to_owned()),
    }
    Ok(())
}

fn scope(value: &str) -> Result<CaseKind, String> {
    match value {
        "scoped" => Ok(CaseKind::Scoped),
        "integrated" => Ok(CaseKind::Integrated),
        _ => Err("unknown scope".to_owned()),
    }
}

fn shard(value: &str) -> Result<(usize, usize), String> {
    let Some((index, count)) = value.split_once('/') else {
        return Err("shard requires I/N".to_owned());
    };
    let parsed_index = index
        .parse::<usize>()
        .map_err(|_| "shard index".to_owned())?;
    let parsed_count = count
        .parse::<usize>()
        .map_err(|_| "shard count".to_owned())?;
    if parsed_count == 0 || parsed_index >= parsed_count {
        Err("shard outside partition".to_owned())
    } else {
        Ok((parsed_index, parsed_count))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    List,
    Run,
    Check,
    Merge,
    Benchmark,
}

fn run(args: &[String]) -> Result<String, String> {
    match args {
        [command, index, baseline] if command == "catalog" => {
            return catalog::read(Path::new(index), Path::new(baseline));
        }
        [command, rest @ ..] if command == "played" => return played(rest),
        [command, camera_args @ ..] if command == "camera-reference" => {
            return camera_reference(camera_args);
        }
        [command, touchdown_args @ ..] if command == "touchdown-reference" => {
            return touchdown_reference(touchdown_args);
        }
        _ => {}
    }
    let [command, index_path, rest @ ..] = args else {
        return Err(USAGE.to_owned());
    };
    let action = match command.as_str() {
        "list" => Operation::List,
        "run" => Operation::Run,
        "check" => Operation::Check,
        "merge" => Operation::Merge,
        "benchmark" => Operation::Benchmark,
        _ => return Err(USAGE.to_owned()),
    };
    let mut options = options(rest)?;
    require_selection(action, &options)?;
    let snapshot = replay::read_index(Path::new(index_path))
        .map_err(|fault| format!("case index: {fault:?}"))?;
    let baseline = options
        .baseline
        .as_ref()
        .filter(|_| action != Operation::List)
        .map(|path| {
            replay::baseline::Baseline::read(path)
                .map_err(|fault| format!("replay baseline: {fault:?}"))
        })
        .transpose()?;
    if matches!(action, Operation::Check | Operation::Merge) && baseline.is_none() {
        return Err("check requires --baseline".to_owned());
    }
    if (action == Operation::Merge) == options.receipts.is_empty()
        || (action == Operation::Merge && options.shard.is_some())
    {
        return Err(USAGE.to_owned());
    }
    let validated_baseline = baseline
        .as_ref()
        .map(|loaded| loaded.validated(&snapshot))
        .transpose()
        .map_err(|fault| format!("replay baseline: {fault:?}"))?;
    let index = snapshot.index();
    options.sources.lock.clone_from(&index.lock);
    let selected = index
        .select(&options.ids, options.rule.as_deref(), options.kind)
        .map_err(|fault| format!("case selection: {fault:?}"))?;
    let cases: Vec<&Case> = selected
        .into_iter()
        .enumerate()
        .filter(|(ordinal, _)| in_shard(*ordinal, options.shard))
        .map(|(_, case)| case)
        .collect();
    if cases.is_empty() {
        return Err("shard selects zero cases".to_owned());
    }
    if action == Operation::List {
        return Ok(list(&cases));
    }
    let (results, elapsed) = if action == Operation::Merge {
        (merge(&cases, &options.receipts)?, Vec::new())
    } else {
        measure(action, &cases, &options.sources)?
    };
    let mut output = receipt(&results)?;
    if let Some(path) = &options.write {
        std::fs::write(path, &output).map_err(|_| "receipt write failed".to_owned())?;
    }
    if !matches!(action, Operation::Check | Operation::Merge)
        && results.iter().any(|result| !result.passed())
    {
        return Err(output);
    }
    if let Some(reviewed) = &validated_baseline {
        let ids: Vec<CaseId> = cases.iter().map(|case| case.id.clone()).collect();
        let summary = reviewed
            .check_selected(&ids, &results)
            .map_err(|fault| baseline_failure(&output, &fault))?;
        output.push_str("\n[baseline]\n");
        output.push_str(
            &toml::to_string(&summary).map_err(|_| "baseline summary encoding".to_owned())?,
        );
    }
    if action == Operation::Benchmark {
        benchmark(&mut output, elapsed)?;
    }
    if let Some(path) = options.write {
        std::fs::write(path, &output).map_err(|_| "receipt write failed".to_owned())?;
    }
    Ok(output)
}

fn require_selection(command: Operation, options: &Options) -> Result<(), String> {
    if command != Operation::List
        && options.selection == Selection::Filtered
        && options.ids.is_empty()
        && options.rule.is_none()
    {
        Err("select --all, --case or --rule explicitly".to_owned())
    } else {
        Ok(())
    }
}

fn baseline_failure(output: &str, fault: &BaselineFault) -> String {
    let ids = match fault {
        BaselineFault::MissingCase(id)
        | BaselineFault::DuplicateCase(id)
        | BaselineFault::InvalidClaim(id)
        | BaselineFault::Metadata(id)
        | BaselineFault::Result(id)
        | BaselineFault::Counts(id) => ::std::vec::Vec::from([id]),
        BaselineFault::Digest(changed) => changed.iter().map(|item| &item.id).collect(),
        BaselineFault::Missing
        | BaselineFault::Syntax
        | BaselineFault::IndexPin
        | BaselineFault::Empty => Vec::new(),
    };
    let mut report = format!("{output}\nreplay baseline: {fault:?}");
    for id in ids {
        let quoted = id.as_str().replace('\'', "'\\''");
        let _ = write!(
            report,
            "\nReproduce with uv run --locked --project tools run case '{quoted}'"
        );
    }
    report
}

fn in_shard(ordinal: usize, shard: Option<(usize, usize)>) -> bool {
    !matches!(shard, Some((part, count)) if ordinal.checked_rem(count) != Some(part))
}

fn merge(selected: &[&Case], paths: &[PathBuf]) -> Result<Vec<CaseResult>, String> {
    #[derive(serde::Deserialize)]
    struct ShardReceipt {
        format: u16,
        cases: Vec<CaseResult>,
    }
    let mut results = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(path).map_err(|_| "shard receipt read failed")?;
        let shard: ShardReceipt =
            toml::from_str(&text).map_err(|_| "shard receipt decoding failed".to_owned())?;
        if shard.format != 1 {
            return Err("shard receipt format".to_owned());
        }
        results.extend(shard.cases);
    }
    results.sort_by_key(|result| {
        selected
            .iter()
            .position(|case| case.id == result.id)
            .unwrap_or(usize::MAX)
    });
    Ok(results)
}

fn list(cases: &[&Case]) -> String {
    let mut output = String::new();
    for case in cases {
        let _ = writeln!(
            output,
            "{} {:?} {} {}\t{}",
            case.id.as_str(),
            case.kind,
            case.row,
            case.rules.join(","),
            case.description
        );
    }
    output
}

fn measure(
    command: Operation,
    cases: &[&Case],
    sources: &Sources,
) -> Result<(Vec<CaseResult>, Vec<u128>), String> {
    let run = || {
        cases
            .iter()
            .map(|case| replay::run(case, sources))
            .collect::<Vec<CaseResult>>()
    };
    let mut frozen = if command == Operation::Benchmark {
        let warmup = run();
        if warmup.iter().any(|result| !result.passed()) {
            return Err(receipt(&warmup)?);
        }
        Some(receipt(&warmup)?)
    } else {
        None
    };
    let repetitions = if command == Operation::Benchmark {
        5
    } else {
        1
    };
    let mut elapsed = Vec::new();
    let mut results = Vec::new();
    for _ in 0..repetitions {
        let (observed, duration) = verify::timing::measured(run);
        results = observed;
        elapsed.push(duration.as_micros());
        let measured = receipt(&results)?;
        if matches!(frozen.as_ref(), Some(previous) if previous != &measured) {
            return Err("benchmark exact receipt changed".to_owned());
        }
        frozen = Some(measured);
    }
    Ok((results, elapsed))
}

fn benchmark(output: &mut String, mut elapsed: Vec<u128>) -> Result<(), String> {
    elapsed.sort_unstable();
    let [minimum, _, median, _, maximum] = elapsed.as_slice() else {
        return Err("benchmark repetition count".to_owned());
    };
    let _ = write!(
        output,
        "\n[benchmark]\nwarmups = 1\nrepetitions = 5\nmedian_microseconds = {median}\nminimum_microseconds = {minimum}\nmaximum_microseconds = {maximum}\n"
    );
    Ok(())
}

fn receipt(results: &[CaseResult]) -> Result<String, String> {
    #[derive(serde::Serialize)]
    struct Receipt<'a> {
        format: u16,
        cases: &'a [CaseResult],
    }
    toml::to_string(&Receipt {
        format: 1,
        cases: results,
    })
    .map_err(|_| "receipt encoding failed".to_owned())
}

fn camera_reference(args: &[String]) -> Result<String, String> {
    let cut = |value: &str| {
        value
            .parse::<u64>()
            .map_err(|_| "invalid camera cut".to_owned())
    };
    match args {
        [option, lock, cache, candidate, first, last] if option == "--window" => {
            let sources = Sources {
                lock: lock.into(),
                cache: cache.into(),
                ..Sources::default()
            };
            let reference =
                replay::camera_reference::window(&sources, candidate, cut(first)?, cut(last)?)?;
            toml::to_string(&reference).map_err(|_| "camera reference encoding".to_owned())
        }
        [lock, cache, control, candidate, at] => {
            let sources = Sources {
                lock: lock.into(),
                cache: cache.into(),
                ..Sources::default()
            };
            let reference =
                replay::camera_reference::compare(&sources, control, candidate, cut(at)?)?;
            toml::to_string(&reference).map_err(|_| "camera reference encoding".to_owned())
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn touchdown_reference(args: &[String]) -> Result<String, String> {
    let [lock, cache, row, cut, flag, output] = args else {
        return Err(USAGE.to_owned());
    };
    if flag != "--write" {
        return Err(USAGE.to_owned());
    }
    let frame = cut
        .parse()
        .map_err(|_| "invalid touchdown cut".to_owned())?;
    let sources = Sources {
        lock: lock.into(),
        cache: cache.into(),
        ..Sources::default()
    };
    replay::touchdown_reference::write(&sources, row, frame, Path::new(output))?;
    Ok(String::new())
}

fn played(args: &[String]) -> Result<String, String> {
    let [row, start, end, rest @ ..] = args else {
        return Err(USAGE.to_owned());
    };
    let cut = |text: &String| text.parse::<u64>().map_err(|_| USAGE.to_owned());
    let (first_cut, last_cut) = (cut(start)?, cut(end)?);
    let mut sources = Sources {
        native: std::env::var_os("SM_AUDIO_NATIVE")
            .map(PathBuf::from)
            .unwrap_or_default(),
        ..Sources::default()
    };
    let mut schedule = None;
    let mut census_path = None;
    let mut receipt = None;
    let mut remaining = rest;
    while let [flag, value, tail @ ..] = remaining {
        let path = PathBuf::from(value);
        match flag.as_str() {
            "--cache" => sources.cache = path,
            "--rom" => sources.rom = path,
            "--lock" => sources.lock = path,
            "--lag-schedule" if schedule.is_none() => schedule = Some(path),
            "--write-lag-schedule" if census_path.is_none() => census_path = Some(path),
            "--native" => sources.native = path,
            "--write" if receipt.is_none() => receipt = Some(path),
            _ => return Err(USAGE.to_owned()),
        }
        remaining = tail;
    }
    if !remaining.is_empty()
        || [&sources.cache, &sources.rom, &sources.lock]
            .iter()
            .any(|path| path.as_os_str().is_empty())
    {
        return Err(USAGE.to_owned());
    }
    if (schedule.is_some() || census_path.is_some())
        && (row != lag_schedule::ROW
            || first_cut != 0
            || last_cut != lag_schedule::LAST
            || (schedule.is_some() && census_path.is_some()))
    {
        return Err(USAGE.to_owned());
    }
    if let Some(path) = census_path {
        if receipt.is_some() {
            return Err("--write requires playing the window".to_owned());
        }
        let census =
            lag_schedule::census(&sources).map_err(|outcome| format!("lag census: {outcome:?}"))?;
        let text = census.to_toml().map_err(|outcome| format!("{outcome:?}"))?;
        std::fs::write(path, &text).map_err(|_| "lag schedule write failed".to_owned())?;
        return wait_receipt(&census, &text);
    }
    if let Some(path) = schedule {
        let text =
            std::fs::read_to_string(path).map_err(|_| "lag schedule read failed".to_owned())?;
        let parsed_schedule =
            lag_schedule::Schedule::parse(&text).map_err(|outcome| format!("{outcome:?}"))?;
        let report = replay::played::play_scheduled(&sources, &parsed_schedule)
            .map_err(|outcome| format!("played: {outcome:?}"))?;
        write_played_receipt(receipt.as_deref(), last_cut, &report)?;
        let output = played_receipt(&report);
        if report.stop != Stop::End || report.held != lag_schedule::LAST {
            return Err(output);
        }
        return Ok(format!(
            "{output}{}",
            wait_receipt(&parsed_schedule, &text)?
        ));
    }
    let report = replay::played::play(&sources, row, first_cut, last_cut)
        .map_err(|outcome| format!("played: {outcome:?}"))?;
    write_played_receipt(receipt.as_deref(), last_cut, &report)?;
    Ok(played_receipt(&report))
}

fn wait_receipt(schedule: &lag_schedule::Schedule, text: &str) -> Result<String, String> {
    let sha256 = verify::lock::Sha256::of(text.as_bytes());
    let counts = toml::to_string(&schedule.counts())
        .map_err(|_| "lag schedule receipt encoding failed".to_owned())?;
    Ok(format!(
        "[declared_recorded_waits]\nschedule_sha256 = \"{sha256}\"\n{counts}"
    ))
}

fn write_played_receipt(path: Option<&Path>, end: u64, report: &Report) -> Result<(), String> {
    #[derive(serde::Serialize)]
    struct Receipt<'a> {
        format: u16,
        end: u64,
        #[serde(flatten)]
        report: &'a Report,
    }
    let Some(destination) = path else {
        return Ok(());
    };
    let text = toml::to_string(&Receipt {
        format: 1,
        end,
        report,
    })
    .map_err(|_| "played receipt encoding failed".to_owned())?;
    std::fs::write(destination, text).map_err(|_| "played receipt write failed".to_owned())
}

fn played_receipt(report: &Report) -> String {
    format!(
        "PLAYED_ALONE row={} start={} held={} stop={:?} seed_held={:?} borrowed={:?} masked={:?}\n",
        report.row,
        report.start,
        report.held,
        report.stop,
        report.seed_held,
        report.borrowed,
        report.masked,
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(report) => match std::io::stdout().lock().write_all(report.as_bytes()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        },
        Err(message) => {
            let _ = writeln!(std::io::stderr().lock(), "replay: {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
