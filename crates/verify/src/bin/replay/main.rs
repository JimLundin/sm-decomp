use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use verify::replay::{
    self, Sources,
    baseline::{BaselineFault, ValidatedBaseline},
    index::{Borrowed, Case, CaseId, CaseKind, Operations},
    played::{Report, Stop, lag_schedule},
    result::CaseResult,
};

mod catalog;

const USAGE: &str = "replay catalog INDEX BASELINE\n       replay list INDEX [--rule RULE] [--scope scoped|integrated]\n       replay run INDEX [--all | --case ID ... | --rule RULE] [SOURCES] [--write RECEIPT]\n       replay check INDEX --baseline BASELINE [--all | --case ID ... | --rule RULE] [SOURCES] [--shard I/N] [--write RECEIPT]\n       replay merge INDEX --baseline BASELINE [--all | --case ID ... | --rule RULE] --receipt SHARD ... [--write RECEIPT]\n       replay benchmark INDEX [--all | --case ID ... | --rule RULE] [SOURCES]\n       replay played ROW START END --cache CACHE --rom ROM --lock LOCK [--native NATIVE] [--write RECEIPT] [--lag-schedule TOML | --write-lag-schedule TOML] (END may pass ROW into its continuation rows)\n       replay camera-reference LOCK CACHE CONTROL CANDIDATE CUT\n       replay camera-reference --window LOCK CACHE CANDIDATE FIRST LAST\n       replay touchdown-reference LOCK CACHE ROW CUT --write PRIVATE_TOML\n       SOURCES: --cache CACHE --rom ROM --native NATIVE [--bundle BUNDLE]";

enum Selection {
    Filtered(CaseFilters),
    EntireIndex,
}

#[derive(Default)]
struct CaseFilters {
    ids: Vec<CaseId>,
    rule: Option<String>,
    kind: Option<CaseKind>,
}

#[derive(Clone, Copy)]
struct Shard {
    part: usize,
    count: usize,
}

struct Options {
    sources: Sources,
    write: Option<PathBuf>,
    baseline: Option<PathBuf>,
    shard: Option<Shard>,
    receipts: Vec<PathBuf>,
}

struct IndexOptions {
    selection: Selection,
    options: Options,
}

fn options(args: &[String]) -> Result<IndexOptions, String> {
    let mut options = Options {
        sources: Sources::default(),
        write: None,
        baseline: None,
        shard: None,
        receipts: Vec::new(),
    };
    let mut filters = CaseFilters::default();
    let mut entire_index = None;
    let mut rest = args;
    while let [flag, tail @ ..] = rest {
        rest = match (flag.as_str(), &entire_index, tail) {
            ("--all", Some(_), _) => Err("duplicate --all".to_owned()),
            ("--all", None, _) => {
                entire_index = Some(Selection::EntireIndex);
                Ok(tail)
            }
            (_, _, [value, after @ ..]) => {
                parse_flag(&mut filters, &mut options, flag, value).map(|()| after)
            }
            (_, _, []) => Err(USAGE.to_owned()),
        }?;
    }
    let selection = match entire_index {
        Some(selection) => {
            if filters.ids.is_empty() && filters.rule.is_none() && filters.kind.is_none() {
                Ok(selection)
            } else {
                Err("--all conflicts with filters".to_owned())
            }
        }
        None => Ok(Selection::Filtered(filters)),
    }?;
    Ok(IndexOptions { selection, options })
}

fn parse_flag(
    filters: &mut CaseFilters,
    options: &mut Options,
    flag: &str,
    value: &str,
) -> Result<(), String> {
    match flag {
        "--case" => filters.ids.push(CaseId(value.to_owned())),
        "--rule" => {
            let _ = vacant_flag(&mut filters.rule)?.insert(value.to_owned());
        }
        "--scope" => {
            let _ = vacant_flag(&mut filters.kind)?.insert(scope(value)?);
        }
        "--receipt" => options.receipts.push(PathBuf::from(value)),
        "--write" => {
            let _ = vacant_flag(&mut options.write)?.insert(PathBuf::from(value));
        }
        "--baseline" => {
            let _ = vacant_flag(&mut options.baseline)?.insert(PathBuf::from(value));
        }
        "--shard" => {
            let _ = vacant_flag(&mut options.shard)?.insert(shard(value)?);
        }
        _ => {
            set_source(
                &mut options.sources,
                flag,
                SourceArgument::Indexed(PathBuf::from(value)),
            )?;
        }
    }
    Ok(())
}

fn vacant_flag<T>(destination: &mut Option<T>) -> Result<&mut Option<T>, String> {
    match destination {
        None => Ok(destination),
        Some(_) => Err(USAGE.to_owned()),
    }
}

enum SourceArgument {
    Indexed(PathBuf),
    Played(PathBuf),
}

fn set_source(sources: &mut Sources, flag: &str, argument: SourceArgument) -> Result<(), String> {
    let destination = match (flag, &argument) {
        ("--cache", _) => Ok(&mut sources.cache),
        ("--bundle", SourceArgument::Indexed(_)) => Ok(&mut sources.bundle),
        ("--rom", _) => Ok(&mut sources.rom),
        ("--native", _) => Ok(&mut sources.native),
        ("--lock", SourceArgument::Played(_)) => Ok(&mut sources.lock),
        _ => Err(USAGE.to_owned()),
    }?;
    let replacement = match argument {
        SourceArgument::Indexed(value) => {
            if destination.as_os_str().is_empty() {
                Ok(value)
            } else {
                Err(USAGE.to_owned())
            }
        }
        SourceArgument::Played(path) => Ok(path),
    }?;
    *destination = replacement;
    Ok(())
}

fn scope(value: &str) -> Result<CaseKind, String> {
    match value {
        "scoped" => Ok(CaseKind::Scoped),
        "integrated" => Ok(CaseKind::Integrated),
        _ => Err("unknown scope".to_owned()),
    }
}

fn shard(value: &str) -> Result<Shard, String> {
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
        Ok(Shard {
            part: parsed_index,
            count: parsed_count,
        })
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
    let [command, rest @ ..] = args else {
        return Err(USAGE.to_owned());
    };
    match command.as_str() {
        "catalog" => {
            let [index, baseline] = rest else {
                return Err(USAGE.to_owned());
            };
            catalog::read(Path::new(index), Path::new(baseline))
        }
        "played" => played(rest),
        "camera-reference" => camera_reference(rest),
        "touchdown-reference" => touchdown_reference(rest),
        name => run_index(name, rest),
    }
}

impl Operation {
    fn parse(command: &str) -> Result<Self, String> {
        match command {
            "list" => Ok(Self::List),
            "run" => Ok(Self::Run),
            "check" => Ok(Self::Check),
            "merge" => Ok(Self::Merge),
            "benchmark" => Ok(Self::Benchmark),
            _ => Err(USAGE.to_owned()),
        }
    }
}

fn run_index(command: &str, args: &[String]) -> Result<String, String> {
    let [index_path, arguments @ ..] = args else {
        return Err(USAGE.to_owned());
    };
    let action = Operation::parse(command)?;
    let IndexOptions {
        mut options,
        selection,
    } = options(arguments)?;
    require_selection(action, &selection)?;
    let snapshot = replay::read_index(Path::new(index_path))
        .map_err(|fault| format!("case index: {fault:?}"))?;
    let baseline = options
        .baseline
        .as_ref()
        .filter(|_| action != Operation::List)
        .map(PathBuf::as_path)
        .map(read_baseline)
        .transpose()?;
    require_flags(action, &options, baseline.as_ref())?;
    let validated_baseline = baseline
        .as_ref()
        .map(|loaded| loaded.validated(&snapshot))
        .transpose()
        .map_err(|fault| format!("replay baseline: {fault:?}"))?;
    let index = snapshot.index();
    options.sources.lock.clone_from(&index.lock);
    let selected = match &selection {
        Selection::EntireIndex => index.select(&[], None, None),
        Selection::Filtered(filters) => {
            index.select(&filters.ids, filters.rule.as_deref(), filters.kind)
        }
    }
    .map_err(|fault| format!("case selection: {fault:?}"))?;
    let sharded = Selected {
        cases: in_shard(selected, options.shard)?,
        operations: &index.operations,
    };
    perform(action, &sharded, options, validated_baseline.as_ref())
}

struct Selected<'index> {
    cases: Vec<&'index Case<Borrowed>>,
    operations: &'index Operations,
}

fn perform(
    action: Operation,
    selected: &Selected<'_>,
    options: Options,
    baseline: Option<&ValidatedBaseline>,
) -> Result<String, String> {
    let cases = selected.cases.as_slice();
    let measured = match action {
        Operation::List => None,
        Operation::Merge => Some(Measurement::encode(
            merge(cases, &options.receipts)?,
            Vec::new(),
        )?),
        Operation::Run | Operation::Check | Operation::Benchmark => {
            Some(measure(action, selected, &options.sources)?)
        }
    };
    match measured {
        None => Ok(list(cases)),
        Some(measurement) => report(
            Finish {
                action,
                write: options.write,
                measurement,
            },
            cases,
            baseline,
        ),
    }
}

fn require_flags(
    action: Operation,
    options: &Options,
    baseline: Option<&replay::baseline::Baseline>,
) -> Result<(), String> {
    if matches!(action, Operation::Check | Operation::Merge) && baseline.is_none() {
        Err("check requires --baseline".to_owned())
    } else {
        Ok(())
    }?;
    if (action == Operation::Merge) == options.receipts.is_empty()
        || (action == Operation::Merge && options.shard.is_some())
    {
        Err(USAGE.to_owned())
    } else {
        Ok(())
    }
}

fn in_shard(
    selected: Vec<&Case<Borrowed>>,
    shard: Option<Shard>,
) -> Result<Vec<&Case<Borrowed>>, String> {
    let cases: Vec<&Case<Borrowed>> = selected
        .into_iter()
        .enumerate()
        .filter(|&(ordinal, _)| is_in_shard(ordinal, shard))
        .map(|(_, case)| case)
        .collect();
    if cases.is_empty() {
        Err("shard selects zero cases".to_owned())
    } else {
        Ok(cases)
    }
}

struct Finish {
    action: Operation,
    write: Option<PathBuf>,
    measurement: Measurement,
}

fn report(
    finish: Finish,
    cases: &[&Case<Borrowed>],
    baseline: Option<&ValidatedBaseline>,
) -> Result<String, String> {
    let Finish {
        action,
        write,
        measurement,
    } = finish;
    let Measurement {
        results,
        elapsed,
        mut output,
    } = measurement;
    if let Some(path) = &write {
        std::fs::write(path, &output).map_err(|_| "receipt write failed".to_owned())?;
    }
    if !matches!(action, Operation::Check | Operation::Merge)
        && results.iter().any(|result| !result.has_passed())
    {
        Err(output)
    } else {
        if let Some(reviewed) = baseline {
            output.push_str(&baseline_summary(reviewed, cases, &results, &output)?);
        }
        if action == Operation::Benchmark {
            benchmark(&mut output, elapsed)?;
        }
        if let Some(path) = write {
            std::fs::write(path, &output).map_err(|_| "receipt write failed".to_owned())?;
        }
        Ok(output)
    }
}

fn baseline_summary(
    reviewed: &ValidatedBaseline,
    cases: &[&Case<Borrowed>],
    results: &[CaseResult],
    output: &str,
) -> Result<String, String> {
    let ids: Vec<CaseId> = cases.iter().map(|case| case.id.clone()).collect();
    let summary = reviewed
        .check_selected(&ids, results)
        .map_err(|fault| baseline_failure(output, &fault))?;
    Ok(format!(
        "\n[baseline]\n{}",
        toml::to_string(&summary).map_err(|_| "baseline summary encoding".to_owned())?
    ))
}

fn require_selection(command: Operation, selection: &Selection) -> Result<(), String> {
    if command != Operation::List
        && matches!(selection, Selection::Filtered(filters) if filters.ids.is_empty() && filters.rule.is_none())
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
    let commands: String = ids.into_iter().map(reproduce).collect();
    format!("{output}\nreplay baseline: {fault:?}{commands}")
}

fn reproduce(id: &CaseId) -> String {
    let quoted = id.as_str().replace('\'', "'\\''");
    format!("\nReproduce with uv run --locked --project tools run case '{quoted}'")
}

fn is_in_shard(ordinal: usize, shard: Option<Shard>) -> bool {
    !matches!(shard, Some(Shard { part, count }) if ordinal.checked_rem(count) != Some(part))
}

fn read_baseline(path: &Path) -> Result<replay::baseline::Baseline, String> {
    replay::baseline::Baseline::read(path).map_err(|fault| format!("replay baseline: {fault:?}"))
}

fn merge(selected: &[&Case<Borrowed>], paths: &[PathBuf]) -> Result<Vec<CaseResult>, String> {
    let shards = paths
        .iter()
        .map(|path| shard_cases(path))
        .collect::<Result<Vec<Vec<CaseResult>>, String>>()?;
    Ok(in_selection_order(selected, shards.concat()))
}

#[derive(serde::Deserialize, serde::Serialize)]
struct CasesReceipt {
    format: u16,
    cases: Vec<CaseResult>,
}

fn shard_cases(path: &Path) -> Result<Vec<CaseResult>, String> {
    let text = std::fs::read_to_string(path).map_err(|_| "shard receipt read failed")?;
    let shard: CasesReceipt =
        toml::from_str(&text).map_err(|_| "shard receipt decoding failed".to_owned())?;
    if shard.format == 1 {
        Ok(shard.cases)
    } else {
        Err("shard receipt format".to_owned())
    }
}

fn in_selection_order(
    selected: &[&Case<Borrowed>],
    mut results: Vec<CaseResult>,
) -> Vec<CaseResult> {
    results.sort_by_key(|result| selection_position(selected, result));
    results
}

fn selection_position(selected: &[&Case<Borrowed>], result: &CaseResult) -> usize {
    selected
        .iter()
        .position(|case| case.id == result.id)
        .unwrap_or(usize::MAX)
}

fn list(cases: &[&Case<Borrowed>]) -> String {
    cases.iter().copied().map(listed).collect()
}

fn listed(case: &Case<Borrowed>) -> String {
    format!(
        "{} {:?} {} {}\t{}\n",
        case.id.as_str(),
        case.kind,
        case.row,
        case.rules.join(","),
        case.description
    )
}

struct Measurement {
    results: Vec<CaseResult>,
    elapsed: Vec<u128>,
    output: String,
}

impl Measurement {
    fn encode(results: Vec<CaseResult>, elapsed: Vec<u128>) -> Result<Self, String> {
        let output = receipt(&results)?;
        Ok(Self {
            results,
            elapsed,
            output,
        })
    }
}

fn run_cases(selected: &Selected<'_>, sources: &Sources) -> Vec<CaseResult> {
    selected
        .cases
        .iter()
        .map(|case| replay::run(case, selected.operations, sources))
        .collect()
}

fn measure(
    command: Operation,
    selected: &Selected<'_>,
    sources: &Sources,
) -> Result<Measurement, String> {
    if command == Operation::Benchmark {
        let warmup = run_cases(selected, sources);
        let warmup_receipt = receipt(&warmup)?;
        let output = if warmup.iter().any(|result| !result.has_passed()) {
            Err(warmup_receipt)
        } else {
            Ok(warmup_receipt)
        }?;
        let repetitions = (0..5)
            .map(|_| verify::timing::measured(|| run_cases(selected, sources)))
            .map(|measured| Repetition::checked(measured.result, measured.duration, &output))
            .collect::<Result<Vec<Repetition>, String>>()?;
        Ok(Measurement {
            elapsed: repetitions
                .iter()
                .map(|repetition| repetition.micros)
                .collect(),
            results: repetitions
                .into_iter()
                .map(|repetition| repetition.results)
                .next_back()
                .unwrap_or_default(),
            output,
        })
    } else {
        let verify::timing::Measured {
            result: results,
            duration,
        } = verify::timing::measured(|| run_cases(selected, sources));
        Measurement::encode(results, Vec::from([duration.as_micros()]))
    }
}

struct Repetition {
    results: Vec<CaseResult>,
    micros: u128,
}

impl Repetition {
    fn checked(
        results: Vec<CaseResult>,
        duration: std::time::Duration,
        output: &str,
    ) -> Result<Self, String> {
        if receipt(&results)? == output {
            Ok(Self {
                results,
                micros: duration.as_micros(),
            })
        } else {
            Err("benchmark exact receipt changed".to_owned())
        }
    }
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
    toml::to_string(&CasesReceipt {
        format: 1,
        cases: results.to_vec(),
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
    if flag == "--write" {
        Ok(())
    } else {
        Err(USAGE.to_owned())
    }?;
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

enum PlayedAction {
    Play {
        receipt: Option<PathBuf>,
    },
    Scheduled {
        path: PathBuf,
        receipt: Option<PathBuf>,
    },
    Census(PathBuf),
}

struct PlayedOptions {
    sources: Sources,
    action: PlayedAction,
}

fn played_options(rest: &[String], row: &str, cuts: [u64; 2]) -> Result<PlayedOptions, String> {
    let mut sources = played_sources();
    let mut schedule = None;
    let mut census_path = None;
    let mut receipt = None;
    let (pairs, remainder) = rest.as_chunks::<2>();
    for [flag, value] in pairs {
        let path = PathBuf::from(value);
        match flag.as_str() {
            "--lag-schedule" => {
                let _ = vacant_flag(&mut schedule)?.insert(path);
            }
            "--write-lag-schedule" => {
                let _ = vacant_flag(&mut census_path)?.insert(path);
            }
            "--write" => {
                let _ = vacant_flag(&mut receipt)?.insert(path);
            }
            _ => {
                set_source(&mut sources, flag, SourceArgument::Played(path))?;
            }
        }
    }
    if is_incomplete(remainder, &sources)
        || is_misscheduled(schedule.as_ref(), census_path.as_ref(), row, cuts)
    {
        Err(USAGE.to_owned())
    } else {
        let action = played_action(census_path, schedule, receipt)?;
        Ok(PlayedOptions { sources, action })
    }
}

fn played_sources() -> Sources {
    Sources {
        native: std::env::var_os("SM_AUDIO_NATIVE")
            .map(PathBuf::from)
            .unwrap_or_default(),
        ..Sources::default()
    }
}

fn is_misscheduled(
    schedule: Option<&PathBuf>,
    census_path: Option<&PathBuf>,
    row: &str,
    cuts: [u64; 2],
) -> bool {
    match (schedule, census_path) {
        (None, None) => false,
        (Some(_), Some(_)) => true,
        (Some(_), None) | (None, Some(_)) => {
            row != lag_schedule::ROW || cuts != [0, lag_schedule::LAST]
        }
    }
}

fn is_incomplete(remainder: &[String], sources: &Sources) -> bool {
    !remainder.is_empty()
        || [&sources.cache, &sources.rom, &sources.lock]
            .iter()
            .any(|path| path.as_os_str().is_empty())
}

fn played_action(
    census_path: Option<PathBuf>,
    schedule: Option<PathBuf>,
    receipt: Option<PathBuf>,
) -> Result<PlayedAction, String> {
    match (census_path, schedule, receipt) {
        (Some(path), _, None) => Ok(PlayedAction::Census(path)),
        (Some(_), _, Some(_)) => Err("--write requires playing the window".to_owned()),
        (None, Some(path), destination) => Ok(PlayedAction::Scheduled {
            path,
            receipt: destination,
        }),
        (None, None, destination) => Ok(PlayedAction::Play {
            receipt: destination,
        }),
    }
}

fn played(args: &[String]) -> Result<String, String> {
    let [row, start, end, rest @ ..] = args else {
        return Err(USAGE.to_owned());
    };
    let cut = |text: &String| text.parse::<u64>().map_err(|_| USAGE.to_owned());
    let first_cut = cut(start)?;
    let last_cut = cut(end)?;
    let PlayedOptions { sources, action } = played_options(rest, row, [first_cut, last_cut])?;
    match action {
        PlayedAction::Census(path) => {
            let census = lag_schedule::census(&sources)
                .map_err(|outcome| format!("lag census: {outcome:?}"))?;
            let text = census.to_toml().map_err(|outcome| format!("{outcome:?}"))?;
            std::fs::write(path, &text).map_err(|_| "lag schedule write failed".to_owned())?;
            wait_receipt(&census, &text)
        }
        PlayedAction::Scheduled { path, receipt } => {
            play_scheduled(&sources, path, last_cut, receipt.as_deref())
        }
        PlayedAction::Play { receipt } => {
            let report = replay::played::play(&sources, row, first_cut, last_cut)
                .map_err(|outcome| format!("played: {outcome:?}"))?;
            write_played_receipt(receipt.as_deref(), last_cut, &report)?;
            Ok(played_receipt(&report))
        }
    }
}

fn play_scheduled(
    sources: &Sources,
    path: PathBuf,
    last_cut: u64,
    receipt: Option<&Path>,
) -> Result<String, String> {
    let text = std::fs::read_to_string(path).map_err(|_| "lag schedule read failed".to_owned())?;
    let parsed_schedule =
        lag_schedule::Schedule::parse(&text).map_err(|outcome| format!("{outcome:?}"))?;
    let report = replay::played::play_scheduled(sources, &parsed_schedule)
        .map_err(|outcome| format!("played: {outcome:?}"))?;
    write_played_receipt(receipt, last_cut, &report)?;
    let output = played_receipt(&report);
    if report.stop != Stop::End || report.held != lag_schedule::LAST {
        Err(output)
    } else {
        Ok(format!(
            "{output}{}",
            wait_receipt(&parsed_schedule, &text)?
        ))
    }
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
    struct Receipt {
        format: u16,
        end: u64,
        report: Report,
    }
    let Some(destination) = path else {
        return Ok(());
    };
    let text = toml::to_string(&Receipt {
        format: 1,
        end,
        report: report.clone(),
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
