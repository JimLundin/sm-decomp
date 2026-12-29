use crate::replay::played::ReplayStop;
use game::production::RoomSnapshot;
mod samus_look;
pub(super) use samus_look::check_receivers;

pub(super) struct Handoff {
    pub saved: game::production::SavedProduction,
    pub outgoing: Option<game::production::Production>,
}

impl super::rows::Rows<'_> {
    pub(super) fn sample(
        &mut self,
        cut: u64,
        live: &game::production::Production,
        outgoing: Option<&game::production::Production>,
    ) {
        if let Some(requested) = self.samples.get_mut(&cut) {
            *requested = Some(Handoff {
                saved: live.save().unwrap(),
                outgoing: outgoing.cloned(),
            });
        }
    }
}
mod station_slots;

use crate::replay::played::rows::Playback;

#[test]
fn a_refused_write_cannot_restore_as_a_valid_empty_checkpoint() {
    use crate::replay::result::Outcome;

    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct Saved {
        #[serde(skip_serializing_if = "Option::is_none", skip_deserializing)]
        skipped: Option<u8>,
    }

    let empty = canonical::try_to_bytes(&()).unwrap();
    let refused = Saved { skipped: None };
    assert_eq!(canonical::from_bytes::<Saved>(&empty).unwrap(), refused);
    assert_eq!(
        super::flight::restored(&refused, 17, "test checkpoint", Ok),
        Err(Outcome::CheckpointFailure { cut: 17 })
    );
}

#[test]
#[ignore = "player ROM"]
fn decoded_cartridge_and_import_admit_the_same_production_inputs() {
    use game::content::RoomIntake;
    use game::production::RoomAdmission;

    let path = std::env::var_os("SM_ROM").unwrap();
    let rom = crate::replay::cartridge::open(std::path::Path::new(&path)).unwrap();
    let assets = import::content(&rom).unwrap().content;
    let admit = |content| RoomAdmission::from_cartridge(content, RoomIntake::STATION).unwrap();
    let imported = admit(&assets);
    let loaded = data::cache::decode(&data::cache::encode(&assets).unwrap()).unwrap();
    let restored = admit(&loaded);
    assert!(
        restored.content() == imported.content(),
        "decoded room content differs from the initial admission"
    );
    assert_eq!(restored.rules(), imported.rules());
}

pub(crate) fn diagnostic(text: &str) {
    use std::io::Write;
    writeln!(std::io::stdout().lock(), "{text}").unwrap();
}

pub(crate) fn sources() -> super::Sources {
    let path = |name| std::env::var_os(name).unwrap().into();
    super::Sources {
        cache: path("SM_CACHE"),
        native: std::env::var_os("SM_AUDIO_NATIVE")
            .map(std::path::PathBuf::from)
            .unwrap_or_default(),
        rom: path("SM_ROM"),
        lock: path("SM_LOCK"),
        ..Default::default()
    }
}

pub(super) struct RoomFixture {
    sources: super::Sources,
    lock: crate::lock::Lock,
    pub(super) content: super::ordinary::Content,
    witnesses: super::witnesses::Witnesses,
}

impl RoomFixture {
    pub(super) fn load() -> Result<Self, super::Outcome> {
        let sources = sources();
        Ok(Self {
            lock: super::read_lock(&sources)?,
            content: super::ordinary::Content::load(&sources.rom)?,
            witnesses: super::witnesses::indexed()?,
            sources,
        })
    }

    pub(super) fn start(
        &self,
        row: &str,
        cut: u64,
    ) -> Result<
        (
            super::Run<'_>,
            super::rows::Rows<'_>,
            oracle_record::FrameRecord,
        ),
        super::Outcome,
    > {
        let mut rows = super::open_rows(&self.sources, &self.lock, row)?;
        let seed = rows.record(cut)?;
        let run = super::Run::from_record(&seed, &self.content, &self.witnesses)?;
        Ok((run, rows, seed))
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ceres_rows_played_back_to_back() {
    let sources = sources();
    for row in [
        "chain-any-0002-DF8D",
        "chain-any-0003-DFD7",
        "chain-any-0004-E021",
        "chain-any-0005-E06B",
    ] {
        let report = super::play(&sources, row, 0, 3000).unwrap();
        diagnostic(&format!(
            "PLAYED_ALONE row={} start={} held={} stop={:?}",
            report.row, report.start, report.held, report.stop
        ));
    }
}

fn arrival_ends() -> Vec<u64> {
    let Some(end) = std::env::var("SM_PLAYED_END")
        .ok()
        .and_then(|end| end.parse().ok())
    else {
        return Vec::from([222, 3223]);
    };
    Vec::from([end])
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ceres_arrival_played_alone_and_on() {
    let sources = sources();
    let ends = arrival_ends();
    for end in ends {
        let report = super::play(&sources, "any-ceres-arrival", 0, end).unwrap();
        diagnostic(&format!(
            "PLAYED_ALONE row={} start={} end={end} held={} stop={:?}",
            report.row, report.start, report.held, report.stop
        ));
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ceres_room_one_played_alone_and_on() {
    let sources = sources();
    for end in [411, 3000] {
        let report = super::play(&sources, "chain-any-0001-DF45", 0, end).unwrap();
        diagnostic(&format!(
            "PLAYED_ALONE row={} start={} end={end} held={} stop={:?}",
            report.row, report.start, report.held, report.stop
        ));
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ceres_ridleys_room_played_alone() {
    let sources = sources();
    let report = super::play(&sources, "chain-any-0006-E0B5", 0, 1785).unwrap();
    diagnostic(&format!(
        "PLAYED_ALONE row={} start={} held={} stop={:?}",
        report.row, report.start, report.held, report.stop
    ));
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn recorded_tail_gauge_compares_after_a_carried_hit() {
    let sources = sources();
    for start in [0, 992, 993] {
        let report = super::play(&sources, "chain-any-0006-E0B5", start, 994).unwrap();
        assert_eq!(report.stop, super::Stop::End);
        assert_eq!(report.held, 994_u64.saturating_sub(start));
    }
    let missing = super::Sources {
        native: std::path::PathBuf::new(),
        ..sources
    };
    assert!(matches!(
        super::play(&missing, "chain-any-0006-E0B5", 992, 994),
        Err(crate::replay::result::Outcome::DataFailure { .. })
    ));
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn alternate_room_from_seed_plays_through_both_airborne_tail_hits() {
    let report = super::play(&sources(), "samus-ceres-push", 0, 993).unwrap();
    assert_eq!(report.stop, super::Stop::End);
    assert_eq!(report.held, 993);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn airborne_tail_continues_from_observed_checkpoints() {
    let sources = sources();
    for row in ["chain-any-0006-E0B5", "samus-ceres-push"] {
        for start in [930, 940, 992] {
            let report = super::play(&sources, row, start, 993).unwrap();
            assert_eq!(report.held, 993_u64.saturating_sub(start));
            assert_eq!(report.stop, super::Stop::End);
        }
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn retreat_continues_from_observed_checkpoints() {
    use super::Stop;
    let sources = sources();
    for row in ["chain-any-0006-E0B5", "samus-ceres-push"] {
        let continuous = super::play(&sources, row, 0, 1271).unwrap();
        assert_eq!(continuous.held, 1271);
        assert_eq!(continuous.stop, Stop::End);
        for start in [926, 993, 1004, 1093, 1115, 1156, 1158, 1170, 1261] {
            let report = super::play(&sources, row, start, 1271).unwrap();
            diagnostic(&format!(
                "RETREAT row={row} origin={start} held={} stop={:?}",
                report.held, report.stop
            ));
            assert_eq!(report.held, 1271_u64.saturating_sub(start));
            assert_eq!(report.stop, Stop::End);
        }
        restore_stopped_station(&sources, row);
    }
}

fn restore_stopped_station(sources: &super::Sources, row: &str) {
    use super::{Run, ceres_doors, movement, ordinary, station};

    let lock = super::read_lock(sources).unwrap();
    let mut rows = super::open_rows(sources, &lock, row).unwrap();
    let coast = rows.record(1156).unwrap();
    let stopped = rows.record(1157).unwrap();
    let content = ordinary::Content::load(&sources.rom).unwrap();
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut run = Run::from_record(&coast, &content, &witnesses).unwrap();
    let controller = super::seed_controller(&coast).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(coast, controller, 1157..=1157))
            .unwrap(),
        ReplayStop::expected_end(1)
    );
    let carried = run.view().unwrap().state.clone();
    let boxes = movement::enemy_roster(&stopped.wram).unwrap();
    let doors = ceres_doors::seed_with_roster(&stopped.wram, &boxes, None, &run.played)
        .unwrap()
        .doors;
    let station = station::seed(
        &stopped.wram,
        doors,
        carried.station.stage,
        run.played.content(),
    )
    .unwrap();
    run.edit_room(|RoomSnapshot { room: state, .. }| state.station = station);
    assert_eq!(run.view().unwrap().state.station, carried.station);
    let stopped_controller = super::seed_controller(&stopped).unwrap();
    assert_eq!(
        run.through(
            &mut rows,
            Playback::new(stopped, stopped_controller, 1158..=1261)
        )
        .unwrap(),
        ReplayStop::expected_end(104)
    );
    let flying = rows.record(1261).unwrap();
    let flying_controller = super::seed_controller(&flying).unwrap();
    let ReplayStop { held, stop } = run
        .through(
            &mut rows,
            Playback::new(flying, flying_controller, 1262..=1270),
        )
        .unwrap();
    assert_eq!(ReplayStop { held, stop }, ReplayStop::expected_end(9));
    diagnostic(&format!(
        "RETREAT row={row} restored station at 1157 through its handoff"
    ));
}

const MAIN_ESCAPE_ROUTE: &str = "chain-any-0006-E0B5";
const COUNTDOWN_START_CUT: u64 = 1586;

fn check_escape_clock(
    countdown: ::hud::Countdown,
    cut: u64,
    row: &str,
    before_passage: &mut Option<::hud::BegunCountdown>,
) {
    let ::hud::Countdown::Begun(timer) = countdown else {
        panic!("{row} cut {cut} countdown dormant");
    };
    match cut {
        COUNTDOWN_START_CUT => {
            assert_eq!(timer.time_left.hundredths(), 6000);
            assert_eq!(timer.age, ::hud::CountdownAge::BEGUN);
        }
        1587 => assert_eq!(timer.age.frames(), 1),
        1610 => *before_passage = Some(timer),
        1611 | 1612 if row == MAIN_ESCAPE_ROUTE => {
            assert_eq!(timer.time_left.hundredths(), 5987);
            assert_eq!(&Some(timer), before_passage);
        }
        1611 => {
            assert!(timer.time_left.hundredths() < before_passage.unwrap().time_left.hundredths());
        }
        _ => {}
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn warning_defeat_is_carried_by_production() {
    use super::{Run, ordinary};
    use types::{Area, BossKind};

    let sources = sources();
    let lock = super::read_lock(&sources).unwrap();
    let content = ordinary::Content::load(&sources.rom).unwrap();
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    for (row, end) in [(MAIN_ESCAPE_ROUTE, 1612), ("samus-ceres-push", 1611)] {
        let ready_cut = COUNTDOWN_START_CUT - 1;
        let mut rows = super::open_rows(&sources, &lock, row).unwrap();
        let origin = rows.record(1270).unwrap();
        let mut run = Run::from_record(&origin, &content, &witnesses).unwrap();
        let controller = super::seed_controller(&origin).unwrap();
        assert_eq!(
            run.through(
                &mut rows,
                Playback::new(origin, controller, 1271..=ready_cut)
            )
            .unwrap(),
            ReplayStop::expected_end(ready_cut - 1270),
        );
        let ready = rows.record(ready_cut).unwrap();
        let active = rows.record(COUNTDOWN_START_CUT).unwrap();
        let next = rows.record(COUNTDOWN_START_CUT + 1).unwrap();
        let before = run.view().unwrap().progress.clone();
        let native_before = crate::replay::progress::decode(&ready.wram).unwrap();
        let native_after = crate::replay::progress::decode(&active.wram).unwrap();
        assert!(!native_before.defeated[Area::Ceres].contains(BossKind::MainBoss));
        assert!(native_after.defeated[Area::Ceres].contains(BossKind::MainBoss));
        assert!(!before.defeated[Area::Ceres].contains(BossKind::MainBoss));
        let mut expected = before;
        expected.defeated[Area::Ceres].insert(BossKind::MainBoss);

        assert_eq!(
            run.view().unwrap().state.hud.countdown,
            ::hud::Countdown::Dormant
        );
        assert_eq!(
            crate::replay::hud::expected_countdown_start(&ready.wram, &active.wram).unwrap(),
            ::hud::StartTime::new(1, 0),
        );
        assert_eq!(
            crate::replay::hud::expected_countdown_start(&active.wram, &next.wram).unwrap(),
            None,
        );
        let ready_controller = super::seed_controller(&ready).unwrap();
        let mut before_passage = None;
        let result = run
            .witness_through(
                &mut rows,
                Playback::new(ready, ready_controller, COUNTDOWN_START_CUT..=end),
                |played, cut, _| {
                    assert!(
                        played.view()?.progress == &expected,
                        "{row} {cut} carried MainBoss"
                    );
                    check_escape_clock(
                        played.view()?.state.hud.countdown,
                        cut,
                        row,
                        &mut before_passage,
                    );
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(result, ReplayStop::expected_end(end - ready_cut), "{row}");
        assert!(
            crate::replay::progress::decode(&next.wram)
                .unwrap()
                .defeated
                == native_after.defeated,
            "{row} 1587 native defeat held"
        );
        diagnostic(&format!(
            "COUNTDOWN row={row} start={COUNTDOWN_START_CUT} restored_turns={}",
            end - ready_cut,
        ));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum Verdict {
    Held,
    Deviated,
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct ReviewedRun {
    row: String,
    start: u64,
    end: u64,
    reviewed_held: u64,
    reviewed_outcome: super::Outcome,
    observed_held: Option<u64>,
    observed_outcome: super::Outcome,
    first_deviation: Option<u64>,
    unowned: Vec<String>,
    seed_held: Vec<String>,
    borrowed: Option<Vec<String>>,
    masked: Option<Vec<String>>,
    verdict: Verdict,
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    format: u16,
    run: Vec<ReviewedRun>,
}

fn first_deviation(
    run: &super::declarations::Listing,
    held: Option<u64>,
    outcome: &super::Outcome,
) -> Option<u64> {
    use super::Outcome;
    let reported = match outcome {
        &Outcome::Difference { cut, .. } | &Outcome::CheckpointFailure { cut } => Some(cut),
        &Outcome::DataFailure { cut, .. } | &Outcome::Unsupported { cut, .. } => cut,
        Outcome::Pass => None,
    };
    let boundary = held
        .and_then(|count| run.start.checked_add(run.held.min(count)))
        .and_then(|last| last.checked_add(1))
        .filter(|&cut| cut <= run.end);
    reported.into_iter().chain(boundary).min()
}

fn review_run(
    listed: &super::declarations::Listed,
    run: &super::declarations::Listing,
    played: Result<super::Report, super::Outcome>,
) -> ReviewedRun {
    use super::declarations::{Admits, Origin};
    use super::{Outcome, Stop};
    let report = played.as_ref().ok();
    let observed_held = report.map(|summary| summary.held);
    let borrowed = report.map(|summary| summary.borrowed.as_slice());
    let masked = report.map(|summary| summary.masked.as_slice());
    let seed_held = report.map(|summary| summary.seed_held).unwrap_or_default();
    let unowned = [
        listed.unowned(Admits::Borrowed, borrowed.unwrap_or_default()),
        listed.unowned(Admits::SeedHeld, seed_held),
        listed.unowned(Admits::Masked, masked.unwrap_or_default()),
    ]
    .concat();
    let expected = if run.outcome == Outcome::Pass {
        Stop::End
    } else {
        Stop::At(run.outcome.clone())
    };
    let boundary = match report {
        Some(observed) if observed.held == run.held && observed.stop == expected => Verdict::Held,
        Some(_) | None => Verdict::Deviated,
    };
    let labels = |items: &[&str]| {
        items
            .iter()
            .copied()
            .map(str::to_owned)
            .collect::<Vec<String>>()
    };
    let borrowed_labels = borrowed.map(labels);
    let masked_labels = masked.map(labels);
    let observed_outcome = match played {
        Ok(super::Report {
            stop: Stop::End, ..
        }) => Outcome::Pass,
        Ok(super::Report {
            stop: Stop::At(outcome),
            ..
        })
        | Err(outcome) => outcome,
    };
    let verdict = if unowned.is_empty() && (run.origin != Origin::PowerOn || seed_held.is_empty()) {
        boundary
    } else {
        Verdict::Deviated
    };
    ReviewedRun {
        row: run.row.clone(),
        start: run.start,
        end: run.end,
        reviewed_held: run.held,
        reviewed_outcome: run.outcome.clone(),
        observed_held,
        first_deviation: match boundary {
            Verdict::Held => None,
            Verdict::Deviated => first_deviation(run, observed_held, &observed_outcome),
        },
        observed_outcome,
        unowned: labels(&unowned),
        seed_held: labels(seed_held),
        borrowed: borrowed_labels,
        masked: masked_labels,
        verdict,
    }
}

fn serialized_run(reviewed: ReviewedRun) -> ReviewedRun {
    let receipt = Receipt {
        format: 1,
        run: Vec::from([reviewed]),
    };
    let text = toml::to_string(&receipt).unwrap();
    let decoded: Receipt = toml::from_str(&text).unwrap();
    assert_eq!(decoded.run.len(), 1);
    decoded.run.into_iter().next().unwrap()
}

fn test_listing(held: u64, outcome: super::Outcome) -> super::declarations::Listing {
    use super::declarations::{Listing, Origin};

    Listing {
        row: "test-run".to_owned(),
        start: 7,
        end: 9,
        held,
        outcome,
        seed_frame: 7,
        frames: Some([8, 9]),
        origin: Origin::Seeded,
    }
}

#[test]
fn playback_errors_keep_their_coordinate_without_claiming_a_held_count() {
    use super::{Outcome, declarations::Listed};
    let listed = Listed::test_run(test_listing(2, Outcome::Pass), Vec::new());
    let run = listed.run.first().unwrap();
    for cut in [Some(0), Some(8), None] {
        let error = Outcome::DataFailure {
            cut,
            source: "missing record".into(),
        };
        let reviewed = review_run(&listed, run, Err(error.clone()));
        assert_eq!(reviewed.verdict, Verdict::Deviated);
        let wire = serialized_run(reviewed);
        assert_eq!(wire.observed_outcome, error);
        assert_eq!(wire.first_deviation, cut);
        assert_eq!(wire.observed_held, None);
        assert_eq!(wire.borrowed, None);
        assert_eq!(wire.masked, None);
    }
}

#[test]
fn a_stop_at_the_seed_precedes_the_first_unplayed_cut() {
    use super::{Outcome, Report, Stop, declarations::Listed};
    let listed = Listed::test_run(test_listing(2, Outcome::Pass), Vec::new());
    let run = listed.run.first().unwrap();
    let played = Report {
        row: run.row.clone(),
        start: 7,
        held: 0,
        stop: Stop::At(Outcome::Unsupported {
            cut: Some(7),
            dependency: "a power-on run from a later cut".into(),
        }),
        seed_held: &[],
        borrowed: Vec::new(),
        masked: Vec::new(),
    };
    let reviewed = review_run(&listed, run, Ok(played));
    let wire = serialized_run(reviewed);
    assert_eq!(wire.observed_held, Some(0));
    assert_eq!(wire.first_deviation, Some(7));
    assert_eq!(wire.borrowed, Some(Vec::new()));
    assert_eq!(wire.masked, Some(Vec::new()));
}

#[test]
fn the_first_changed_boundary_precedes_a_later_stop() {
    use super::{Outcome, Report, Stop, declarations::Listed};
    let stop = Outcome::Unsupported {
        cut: Some(8),
        dependency: "wait".into(),
    };
    let listed = Listed::test_run(test_listing(0, stop), Vec::new());
    let run = listed.run.first().unwrap();
    let played = Report {
        row: run.row.clone(),
        start: 7,
        held: run.held,
        stop: Stop::At(run.outcome.clone()),
        seed_held: &[],
        borrowed: Vec::new(),
        masked: Vec::new(),
    };
    let same = review_run(&listed, run, Ok(played.clone()));
    assert_eq!(same.verdict, Verdict::Held);
    assert_eq!(same.first_deviation, None);
    let stopped_later = Report {
        held: 1,
        stop: Stop::At(Outcome::Unsupported {
            cut: Some(9),
            dependency: "wait".into(),
        }),
        ..played
    };
    let later = review_run(&listed, run, Ok(stopped_later.clone()));
    assert_eq!(later.verdict, Verdict::Deviated);
    assert_eq!(later.first_deviation, Some(8));
    let reached_end = Report {
        held: 2,
        stop: Stop::End,
        ..stopped_later
    };
    let passed = review_run(&listed, run, Ok(reached_end));
    assert_eq!(passed.verdict, Verdict::Deviated);
    assert_eq!(passed.first_deviation, Some(8));
}

#[test]
fn the_receipt_names_only_the_inputs_reported_by_this_run() {
    use super::declarations::{Admits, Admitted, Listed};
    use super::{Outcome, Report, Stop};
    let listed = Listed::test_run(
        test_listing(2, Outcome::Pass),
        Vec::from([
            Admitted {
                kind: Admits::Borrowed,
                item: "finish".to_owned(),
                issues: Vec::from([1049]),
                tags: Vec::new(),
            },
            Admitted {
                kind: Admits::Borrowed,
                item: "reply".to_owned(),
                issues: Vec::from([1050]),
                tags: Vec::new(),
            },
            Admitted {
                kind: Admits::Masked,
                item: "palette".to_owned(),
                issues: Vec::new(),
                tags: Vec::from(["E1".to_owned()]),
            },
        ]),
    );
    let run = listed.run.first().unwrap();
    let played = Report {
        row: run.row.clone(),
        start: run.start,
        held: run.held,
        stop: Stop::End,
        seed_held: &[],
        borrowed: Vec::from(["reply"]),
        masked: Vec::from(["palette"]),
    };
    let admitted = review_run(&listed, run, Ok(played.clone()));
    assert_eq!(admitted.verdict, Verdict::Held);
    let wire = serialized_run(admitted);
    assert_eq!(wire.borrowed.unwrap(), ["reply"]);
    assert_eq!(wire.masked.unwrap(), ["palette"]);
    let unrelated = Report {
        borrowed: Vec::from(["unknown"]),
        ..played
    };
    let other = review_run(&listed, run, Ok(unrelated));
    assert_eq!(other.verdict, Verdict::Deviated);
    assert_eq!(other.unowned, ["unknown"]);
    assert_eq!(other.first_deviation, None);
}

#[test]
fn a_stop_with_no_error_is_still_different_from_reaching_the_end() {
    use super::{Outcome, Report, Stop, declarations::Listed};
    let listed = Listed::test_run(test_listing(2, Outcome::Pass), Vec::new());
    let run = listed.run.first().unwrap();
    let played = Report {
        row: run.row.clone(),
        start: run.start,
        held: run.held,
        stop: Stop::At(Outcome::Pass),
        seed_held: &[],
        borrowed: Vec::new(),
        masked: Vec::new(),
    };
    let observed = review_run(&listed, run, Ok(played));
    assert_eq!(observed.verdict, Verdict::Deviated);
    assert_eq!(observed.first_deviation, None);
}

fn is_selected(selector: &str, run: &super::declarations::Listing) -> bool {
    selector == run.row || selector == run.name()
}

fn is_run_chosen(selectors: &[&str], run: &super::declarations::Listing) -> bool {
    selectors.is_empty() || selectors.iter().any(|selector| is_selected(selector, run))
}

fn selected_runs(
    listed: &super::declarations::Listed,
) -> Result<Vec<&super::declarations::Listing>, String> {
    use super::declarations::PATH;
    use std::env::VarError::{NotPresent, NotUnicode};

    let asked = match std::env::var("SM_PLAYED") {
        Ok(asked) => Ok(asked),
        Err(NotPresent) => Ok(String::new()),
        Err(NotUnicode(_)) => Err("SM_PLAYED is not Unicode"),
    }?;
    let selectors: Vec<&str> = asked.split_whitespace().collect();
    let unknown = Vec::from_iter(
        selectors
            .iter()
            .filter(|selector| !listed.run.iter().any(|run| is_selected(selector, run))),
    );
    if !asked.is_empty() && selectors.is_empty() {
        Err("SM_PLAYED contains no selectors".into())
    } else if !unknown.is_empty() {
        Err(format!("SM_PLAYED names no run of {PATH}: {unknown:?}"))
    } else {
        Ok(listed
            .run
            .iter()
            .filter(|run| is_run_chosen(&selectors, run))
            .collect())
    }
}

const SELECTOR_TEST_CHILD: &str = "SM_PLAYED_SELECTOR_TEST_CHILD";

fn selector_child(selector: Option<&std::ffi::OsStr>) -> std::process::Output {
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    let configured = command.env(SELECTOR_TEST_CHILD, "1").args([
        "--exact",
        "replay::played::tests::sm_played_selects_cases_in_a_child_process",
        "--nocapture",
    ]);
    let invocation = match selector {
        Some(value) => configured.env("SM_PLAYED", value),
        None => configured.env_remove("SM_PLAYED"),
    };
    invocation.output().unwrap()
}

fn selected_names(stdout: Vec<u8>) -> Vec<String> {
    String::from_utf8(stdout)
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("SELECTED ").map(str::to_owned))
        .collect()
}

fn expect_selector_rejection(selector: &std::ffi::OsStr, error: &str) -> Result<(), String> {
    let output = selector_child(Some(selector));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(
        output.status.code(),
        Some(101),
        "SM_PLAYED={selector:?}\n{stderr}"
    );
    let expected = format!("Error: {error:?}");
    if stderr.lines().any(|line| line == expected) {
        assert_eq!(
            selected_names(output.stdout),
            Vec::<String>::new(),
            "{selector:?}"
        );
        Ok(())
    } else {
        Err(format!(
            "SM_PLAYED={selector:?} expected {error:?} in stderr:\n{stderr}"
        ))
    }
}

#[test]
fn sm_played_selects_cases_in_a_child_process() -> Result<(), String> {
    use super::declarations::Listed;

    let root = std::path::Path::new(super::TEST_REPOSITORY_ROOT);
    let listed = Listed::read(root)?;
    match std::env::var_os(SELECTOR_TEST_CHILD) {
        None => check_selector_children(&listed),
        Some(_) => {
            for run in selected_runs(&listed)? {
                diagnostic(&format!("\nSELECTED {}", run.name()));
            }
            Ok(())
        }
    }
}

fn check_selector_children(listed: &super::declarations::Listed) -> Result<(), String> {
    use super::declarations::Listing;
    use std::ffi::OsStr;

    let all_names: Vec<String> = listed.run.iter().map(Listing::name).collect();
    for selector in [None, Some(OsStr::new(""))] {
        let output = selector_child(selector);
        assert_eq!(output.status.code(), Some(0), "{selector:?} {output:?}");
        let selected = selected_names(output.stdout);
        assert_eq!(selected, all_names, "SM_PLAYED={selector:?}");
    }

    let selector = OsStr::new("any-ceres-arrival/0-222 any-fly-to-ceres");
    let output = selector_child(Some(selector));
    assert_eq!(output.status.code(), Some(0), "{selector:?} {output:?}");
    assert_eq!(
        selected_names(output.stdout),
        [
            "any-fly-to-ceres/0-802",
            "any-fly-to-ceres/0-5799",
            "any-ceres-arrival/0-222",
        ],
        "SM_PLAYED={selector:?}"
    );
    expect_selector_rejection(
        OsStr::new("any-ceres-arrival/0-222 unknown-case"),
        &format!(
            "SM_PLAYED names no run of {}: [\"unknown-case\"]",
            super::declarations::PATH
        ),
    )?;
    expect_selector_rejection(OsStr::new(" \t "), "SM_PLAYED contains no selectors")?;
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        expect_selector_rejection(OsStr::from_bytes(b"\xff"), "SM_PLAYED is not Unicode")?;
    }
    Ok(())
}

struct TimedReview {
    name: String,
    observed: ReviewedRun,
    duration: std::time::Duration,
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn reviewed_runs_hold() -> Result<(), String> {
    use super::declarations::{Listed, Listing, PATH};
    use rayon::prelude::{IntoParallelIterator, ParallelIterator};

    let root = std::path::Path::new(super::TEST_REPOSITORY_ROOT);
    let listed = Listed::read(root)?;
    let selected = if listed.run.is_empty() {
        Err(format!("{PATH} lists no run"))
    } else {
        selected_runs(&listed)
    }?;
    let sources = sources();
    let workers = std::env::var("NEXTEST_TEST_THREADS")
        .ok()
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or_default()
        .min(4);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .unwrap();
    let review = |run: &Listing| {
        let crate::timing::Measured {
            result: observed,
            duration,
        } = crate::timing::measured(|| {
            let played = super::play(&sources, &run.row, run.start, run.end);
            review_run(&listed, run, played)
        });
        TimedReview {
            name: run.name(),
            observed,
            duration,
        }
    };
    let reviewed: Vec<TimedReview> =
        pool.install(|| selected.into_par_iter().map(review).collect());
    let mut receipt = Receipt {
        format: 1,
        run: Vec::with_capacity(reviewed.len()),
    };
    let mut wrong = Vec::new();
    for TimedReview {
        name,
        observed,
        duration: elapsed,
    } in reviewed
    {
        diagnostic(&format!(
            "TIMING played case={name} seconds={:.6}",
            elapsed.as_secs_f64()
        ));
        diagnostic(&format!(
            "PLAYED {name} held={:?} outcome={:?} reviewed held={} outcome={:?} first_deviation={:?} {}",
            observed.observed_held,
            observed.observed_outcome,
            observed.reviewed_held,
            observed.reviewed_outcome,
            observed.first_deviation,
            match observed.verdict {
                Verdict::Held => "HOLDS",
                Verdict::Deviated => "DIFFERS",
            }
        ));
        if observed.verdict == Verdict::Deviated {
            wrong.push(name);
        }
        receipt.run.push(observed);
    }
    if let Some(path) = std::env::var_os("SM_PLAYED_RECEIPT") {
        let text = toml::to_string(&receipt).unwrap();
        std::fs::write(path, text).unwrap();
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!("played runs that differ from {PATH}: {wrong:?}"))
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn a_report_only_borrows_inputs_reached_in_its_window() {
    let sources = sources();
    let flight = super::play(&sources, "any-fly-to-ceres", 0, 802).unwrap();
    assert_eq!(flight.stop, super::Stop::End);
    assert_eq!(flight.borrowed, super::flight::BORROWED);
    assert_eq!(
        flight
            .masked
            .iter()
            .position(|&name| name == super::ROOM_SCANLINES),
        None
    );

    for end in [163, 164, 192] {
        let room = super::play(&sources, "any-ceres-arrival", 0, end).unwrap();
        assert_eq!(room.stop, super::Stop::End);
        assert_ne!(
            room.borrowed
                .iter()
                .position(|&name| name == super::PREPARATION),
            None
        );
        assert_eq!(room.borrowed.contains(&super::FINAL_MUSIC), end >= 164);
        assert_eq!(room.borrowed.contains(&super::ROOM_READY), end == 192);
        assert_eq!(
            room.borrowed
                .iter()
                .position(|&name| name == super::PASSAGE_TIMING),
            None
        );
        assert_eq!(
            room.borrowed
                .iter()
                .position(|&name| name == super::AMBIENT),
            None
        );
    }
}

struct QueuedRoom {
    world: game::State,
    content: game::production::Content,
    rules: game::production::Rules,
}

fn room_with_queue(run: &super::Run<'_>) -> QueuedRoom {
    use game::production::Rules;
    let QueuedAudio { world, content } =
        queued_audio(run.outgoing.as_ref().unwrap_or(&run.production));
    let rules = Rules {
        played: Some(std::sync::Arc::new(run.played.rules().clone())),
        ..Rules::default()
    };
    assert_ne!(rules.camera.margin, rules.camera.ahead.left);
    let camera = rules.camera;
    QueuedRoom {
        world,
        content,
        rules: Rules {
            camera: camera::Rules {
                margin: camera.ahead.left,
                ..camera
            },
            ..rules
        },
    }
}

pub(super) struct QueuedAudio {
    pub(super) world: game::State,
    pub(super) content: game::production::Content,
}

pub(super) fn queued_audio(room: &game::production::Production) -> QueuedAudio {
    use sound::{CueId, CueQueue, SenderProgress, SenderState, SoundGroup};

    let queue = CueQueue::try_from(std::collections::VecDeque::from([CueId::Land])).unwrap();
    let audio = crate::replay::sender_offer::silent_transport(
        SoundGroup::Contact,
        SenderState {
            queue,
            progress: SenderProgress::Ready,
        },
    );
    let starting_world = room.state().clone();
    let world = game::State {
        audio: Some(Box::new(audio)),
        ..starting_world
    };
    let starting_content = room.content().clone();
    let bank = sound::EffectBank::new([sound::EffectBankRow::new(
        CueId::Land,
        SoundGroup::Contact,
        sound::EffectOccasion::Usual,
        sound::CueAllowance::Six,
    )])
    .unwrap();
    let content = game::production::Content {
        audio: Some(Box::new(game::production::audio::Content::silent(bank))),
        ..starting_content
    };
    QueuedAudio { world, content }
}

pub(super) fn restored_shaft(
    run: &super::Run<'_>,
    departure: &game::production::played::departure::Content,
    cut: u64,
) -> game::production::Production {
    use game::production::played::front_end::Cartridge;
    use game::production::{Production, SceneContent, ShaftAdmissionFault, System};

    let QueuedRoom {
        world,
        content,
        rules,
    } = room_with_queue(run);
    let admit = |selection| {
        Production::admit_world(world.clone(), selection, content.clone(), rules.clone()).unwrap()
    };
    let enter = |production: &mut Production| production.enter_shaft(departure);
    let mut selected_audio = admit(types::set_of([System::Scene, System::Audio]));
    let before = selected_audio.save().unwrap();
    assert_eq!(enter(&mut selected_audio), Err(ShaftAdmissionFault::Scope));
    assert!(
        selected_audio.save().unwrap() == before,
        "refused shaft entry keeps the save"
    );

    let mut carried = admit(types::set_of([System::Scene]));
    let mut restored = carried.restore_from(&carried.save().unwrap()).unwrap();
    enter(&mut carried).unwrap();
    enter(&mut restored).unwrap();
    assert!(
        carried == restored,
        "a restored room must enter the same shaft"
    );
    assert!(
        carried.transport() == world.audio.as_deref(),
        "shaft lost audio at cut {cut}"
    );
    let controls = |production: &Production| {
        production
            .state()
            .cartridge
            .as_deref()
            .and_then(Cartridge::started)
            .unwrap()
            .profile
            .controls
    };
    assert_eq!(
        controls(&carried),
        controls(&run.production),
        "shaft controls at cut {cut}"
    );

    let Some(SceneContent::Escape(assets)) = &carried.content().scene else {
        panic!("missing shaft context at cut {cut}");
    };
    assert_eq!(&assets.departure, departure);
    let escape_content = game::production::Content {
        scene: Some(SceneContent::Escape(assets.clone())),
        ..content
    };
    let escape_rules = game::production::Rules {
        played: None,
        ..rules
    };
    let resumed = Production::restore(&carried.save().unwrap(), escape_content, escape_rules)
        .expect("shaft lost the expected audio content or camera rule");
    assert!(carried == resumed, "saved shaft changed at cut {cut}");
    resumed
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn m0_room_three_played_alone() {
    let sources = sources();
    for start in [0, 6] {
        let report = super::play(&sources, "chain-any-0003-DFD7", start, 344).unwrap();
        diagnostic(&format!(
            "PLAYED_ALONE row={} start={} held={} stop={:?} seed_held={:?} borrowed={:?}",
            report.row, report.start, report.held, report.stop, report.seed_held, report.borrowed
        ));
    }
}

#[test]
fn every_masked_field_names_its_owner() {
    use super::declarations::{Admits, Listed};

    let root = std::path::Path::new(super::TEST_REPOSITORY_ROOT);
    let listed = Listed::read(root).unwrap();
    let masked = [
        super::power_on::MASKED,
        super::ROOM_MASKED,
        super::START_MASKED,
        super::flight::SEED_MASKED,
        super::flight::MASKED,
        super::zebes::MASKED,
        super::explosion::MASKED,
        super::intro::OPENING_MASKED,
        super::intro::FLASHBACK_MASKED,
        super::intro::MASKED,
    ]
    .concat();
    assert_eq!(listed.unowned(Admits::Masked, &masked), Vec::<&str>::new());
}

fn at_station(
    row: &str,
    cuts: std::ops::RangeInclusive<u64>,
    check: impl FnOnce(super::Run<'_>, super::rows::Rows<'_>, Playback),
) {
    let fixture = RoomFixture::load().unwrap();
    let (run, records, origin) = fixture.start(row, cuts.start().saturating_sub(1)).unwrap();
    let controller = super::seed_controller(&origin).unwrap();
    check(run, records, Playback::new(origin, controller, cuts));
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn first_spin_offers_the_equipped_cue() {
    const ROW: &str = "chain-any-0001-DF45";
    const MOVIE_PROGRESS_TEXT: &str =
        include_str!("../../../../../scenarios/replay/movie-progress.toml");
    let listed = super::declarations::Listed::parse(MOVIE_PROGRESS_TEXT).unwrap();
    let shaft = listed
        .run
        .iter()
        .find(|entry| entry.row == ROW && entry.start == 0 && entry.end == 411)
        .unwrap();
    at_station(ROW, 1..=103, |mut run, mut records, playback| {
        let spin = records
            .replay(playback, None, |previous, turn, _| {
                assert_eq!(previous, None, "spin began before the last cut");
                first_spin(&mut run, turn)
            })
            .unwrap()
            .expect("the first spin must occur");
        assert_eq!(spin, 103);
        assert_eq!(shaft.seed_frame + spin, 8641);
    });
}

fn first_spin(
    run: &mut super::Run<'_>,
    turn: super::rows::Turn<'_>,
) -> Result<Option<u64>, super::Outcome> {
    use player::pose::{Action, Sprite, Turn};
    use sound::CueId as Sound;
    let offer = sound::EffectOffer::usual;
    let mut restored = run.restore_room(turn.cut.saturating_sub(1))?;
    let state = run.view()?.state;
    let before = state.samus.clone();
    let energy = state.health.energy.whole;
    let inputs = run.room_inputs(&turn, &state.passage.doors)?;
    let direct = turn.advance(run)?;
    turn.check_continuation(&mut restored, run, &direct)?;
    let after = run.view()?.state.samus.figure;
    let outputs = &direct.outputs;
    if !after.pose.action.is_spin() {
        assert_eq!(
            outputs.sound_offers.offers().position(|cue| matches!(
                cue.cue,
                Sound::PlainSpin | Sound::SpaceJump | Sound::ScrewAttack
            )),
            None
        );
        return Ok(None);
    }
    assert_eq!(before.figure.pose.action, Action::Turning(Turn::Ground));
    assert_eq!(after.pose.action, Action::Spinning);
    assert_eq!(after.sprite, Sprite::Plain);
    assert_eq!(
        outputs.sound_offers.selected_figure,
        Some(offer(Sound::PlainSpin))
    );
    assert_eq!(
        outputs
            .sound_offers
            .offers()
            .collect::<Vec<sound::EffectOffer>>(),
        [offer(Sound::PlainSpin)]
    );
    let movement = outputs.movement.as_ref().unwrap();
    let frame = game::production::played::samus::frame_inputs(&inputs, None, energy);
    let waiting = crate::replay::appearance::sounds_waiting(&turn.previous.wram)?;
    let cues = |sample: &player::PlayerFrame| {
        let observed = player::appearance_inputs(before.figure, after, movement, sample);
        let turn_frame = player::appearance::AppearanceFrame::of_play(observed, Some(sample.hurt));
        player::appearance::update(
            before.appearance,
            (
                &turn_frame,
                player::appearance::BoostSound::Observed(waiting),
            ),
            &run.played.content().appearance,
            &run.played.rules().appearance,
        )
        .unwrap()
        .1
        .sounds
    };
    assert_eq!(
        cues(&frame),
        outputs.sound_offers,
        "spin cue at movie cut 8641"
    );
    let &(mut changed) = frame.items.switched_on();
    changed.insert(types::Item::ScrewAttack);
    let screw_attack_frame = player::PlayerFrame {
        items: changed.into(),
        ..frame
    };
    assert_eq!(
        cues(&screw_attack_frame),
        player::PlayerSoundOffers {
            selected_figure: Some(offer(Sound::ScrewAttack)),
            ..player::PlayerSoundOffers::NONE
        },
        "spin cue at movie cut 8641"
    );
    Ok(Some(turn.cut))
}

struct ContactSteps {
    contact: player::appearance::GraphicalContact,
    holds: usize,
    advances: usize,
    wraps: Vec<u64>,
}
impl ContactSteps {
    fn after(self, contact: player::appearance::GraphicalContact, cut: u64) -> Self {
        use core::cmp::Ordering;
        let Self {
            contact: last,
            holds,
            advances,
            wraps,
        } = self;
        match contact.progress.step().cmp(&last.progress.step()) {
            Ordering::Equal => Self {
                contact,
                holds: holds.strict_add(1),
                advances,
                wraps,
            },
            Ordering::Greater => Self {
                contact,
                holds,
                advances: advances.strict_add(1),
                wraps,
            },
            Ordering::Less => Self {
                contact,
                holds,
                advances: advances.strict_add(1),
                wraps: wraps.into_iter().chain([cut]).collect(),
            },
        }
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ordinary_running_carries_contact_and_first_wrap() {
    use game::production::{Production, System};
    use player::appearance::GraphicalContact;
    let sources = sources();
    let lock = super::read_lock(&sources).unwrap();
    let mut rows = super::open_rows(&sources, &lock, "chain-any-0003-DFD7").unwrap();
    let seed = rows.record(6).unwrap();
    let content = super::ordinary::Content::load(&sources.rom).unwrap();
    let witnesses = rows.witnesses().unwrap();
    let seeded = super::Run::from_record(&seed, &content, &witnesses).unwrap();
    let QueuedRoom {
        world,
        content: queued_content,
        rules,
    } = room_with_queue(&seeded);
    let queue = world.audio.clone().unwrap();
    let production = Production::admit_world(
        world,
        types::set_of([System::Scene]),
        queued_content.clone(),
        rules.clone(),
    )
    .unwrap();
    let mut run = super::Run {
        production,
        ..seeded
    };
    let controller = super::seed_controller(&seed).unwrap();
    let first = GraphicalContact {
        figure: run.view().unwrap().state.samus.figure,
        progress: run
            .view()
            .unwrap()
            .state
            .samus
            .appearance
            .animation
            .progress,
    };
    let steps = rows
        .replay(
            Playback::new(seed, controller, 7..=15),
            ContactSteps {
                contact: first,
                holds: 0,
                advances: 0,
                wraps: Vec::new(),
            },
            |steps, turn, _| {
                let output = turn.advance_checked(&mut run)?;
                assert!(
                    run.production.transport() == Some(&queue),
                    "lost queued sound at cut {}",
                    turn.cut
                );
                let expected_contact = if turn.cut == 10 {
                    Some(steps.contact)
                } else {
                    None
                };
                assert_eq!(output.contact, expected_contact);
                let expected_sound =
                    expected_contact.map(|_| sound::EffectOffer::usual(sound::CueId::Footstep));
                assert_eq!(
                    output
                        .sound_offers
                        .offers()
                        .collect::<Vec<sound::EffectOffer>>(),
                    Vec::from_iter(expected_sound)
                );
                let next = run
                    .view()
                    .unwrap()
                    .state
                    .samus
                    .appearance
                    .animation
                    .progress;
                let contact = GraphicalContact {
                    figure: run.view().unwrap().state.samus.figure,
                    progress: next,
                };
                Ok(steps.after(contact, turn.cut))
            },
        )
        .unwrap();
    assert_eq!(steps.holds, 5);
    assert_eq!(steps.advances, 4);
    assert_eq!(steps.wraps, [14]);
    let resumed = Production::restore(&run.production.save().unwrap(), queued_content, rules)
        .expect("ordinary play changed audio content or camera rules");
    assert!(resumed == run.production, "resumed production");
}

#[test]
#[ignore = "pinned record cache, native early Map and player ROM"]
fn early_map_reads_after_movement_in_both_consecutive_frames() {
    let sources = sources();
    for start in [0, 78, 79] {
        let report = super::play(&sources, "chain-any-0003-DFD7", start, 80).unwrap();
        assert_eq!(report.stop, super::Stop::End);
        assert_eq!(report.held, 80_u64.saturating_sub(start));
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn every_any_power_on_cut_resumes() {
    const LAST: u64 = 15_196;
    const ROW: &str = "any-power-on";
    let sources = sources();
    let lock = super::read_lock(&sources).unwrap();
    let mut rows = super::open_rows(&sources, &lock, ROW).unwrap();
    rows.prove_checkpoints();
    let report = super::power_on::play(&mut rows, &sources.rom, ROW, 0..=LAST + 1).unwrap();
    assert_eq!(report.held, LAST, "{report:?}");
    assert_eq!(
        report.stop,
        super::Stop::At(super::Outcome::Unsupported {
            cut: Some(LAST + 1),
            dependency: "Landing Site room entry and player placement".into(),
        }),
    );
    assert_eq!(rows.checkpoints_checked(), Some(LAST + 1));
    diagnostic(&format!(
        "{ROW}: restored cuts 0..={LAST} and matched their next progression and outputs"
    ));
}

fn has_door_advanced(previous: &[u8], current: &[u8], index: u16) -> bool {
    use crate::source::{ENEMY_DATA, ENEMY_FRAME_COUNTER, ENEMY_PARAMETER_1};

    let parameter = ENEMY_DATA.word(ENEMY_PARAMETER_1, index).unwrap();
    let counter = ENEMY_DATA.word(ENEMY_FRAME_COUNTER, index).unwrap();
    parameter.read(previous).unwrap() == parameter.read(current).unwrap()
        && counter.read(current).unwrap() == counter.read(previous).unwrap().wrapping_add(1)
}

fn native_ceres_door_turns(turn: &super::rows::Turn<'_>) -> Result<usize, super::Outcome> {
    use crate::replay::ceres;

    let previous = &turn.previous.wram;
    let current = &turn.current.wram;
    let before = ceres::doors(previous)?;
    Ok(ceres::doors(current)?
        .into_iter()
        .map(ceres::Slot::index)
        .filter(|&index| before.iter().any(|door| door.index() == index))
        .filter(|&index| has_door_advanced(previous, current, index))
        .count())
}

fn compare_passage_fade(
    (state, clock): (
        &game::production::played::State,
        game::production::played::frame::State,
    ),
    turn: &super::rows::Turn<'_>,
) -> Result<(), super::Outcome> {
    use rooms::doors::{Doors, FadeTime, Passage, Phase};

    let wram = &turn.current.wram;
    let read = |at| super::shaft_native::word(turn.current, at);
    let expected_fade = if read(0x0998)? == 11 {
        match read(0x099c)? {
            0xe2db => Some(Phase::Darkening(FadeTime(read(0xc400)?))),
            0xe737 => Some(Phase::Brightening(FadeTime(read(0xc400)?))),
            _ => None,
        }
    } else {
        None
    };
    let actual_fade = match &state.passage.doors {
        &Doors::Passing(Passage {
            phase: phase @ (Phase::Darkening(_) | Phase::Brightening(_)),
            ..
        }) => Some(phase),
        Doors::Passing(_) | Doors::Play => None,
    };
    assert_eq!(
        actual_fade, expected_fade,
        "{} cut {}: shade",
        turn.place.row, turn.cut
    );
    let expected_clock = super::frame::seed(wram)?;
    assert_eq!(
        clock.count, expected_clock.count,
        "{} cut {}: HUD frame count",
        turn.place.row, turn.cut
    );
    assert_eq!(
        clock.finished_frames, expected_clock.finished_frames,
        "{} cut {}: finished frames",
        turn.place.row, turn.cut
    );
    Ok(())
}

fn check_passage_turn(
    run: &mut super::Run<'_>,
    turn: &super::rows::Turn<'_>,
    windows: &[std::ops::RangeInclusive<u64>],
) -> Result<(), super::Outcome> {
    let output = turn.advance(run)?.outputs;
    if windows.iter().any(|window| window.contains(&turn.cut)) {
        assert_eq!(
            output.station.ceres_doors.len(),
            native_ceres_door_turns(turn)?,
            "{} cut {}: Ceres door turns",
            turn.place.row,
            turn.cut
        );
        compare_passage_fade((run.view().unwrap().state, run.view().unwrap().clock), turn)
    } else {
        Ok(())
    }
}

struct PassageRecording<'a> {
    row: &'a str,
    windows: &'a [std::ops::RangeInclusive<u64>],
}

fn replay_passage_turns(cases: &[PassageRecording<'_>]) {
    let sources = sources();
    let lock = super::read_lock(&sources).unwrap();
    let content = super::ordinary::Content::load(&sources.rom).unwrap();
    for &PassageRecording { row, windows } in cases {
        let end = windows
            .iter()
            .map(std::ops::RangeInclusive::end)
            .max()
            .copied()
            .unwrap();
        let mut rows = super::open_rows(&sources, &lock, row).unwrap();
        let seed = rows.record(0).unwrap();
        let witnesses = rows.witnesses().unwrap();
        let mut run = super::Run::from_record(&seed, &content, &witnesses).unwrap();
        let controller = super::seed_controller(&seed).unwrap();
        rows.replay(
            Playback::new(seed, controller, 1..=end),
            (),
            |(), turn, _| check_passage_turn(&mut run, &turn, windows),
        )
        .unwrap();
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn brightening_steps_doors_on_work_start() {
    replay_passage_turns(&[
        PassageRecording {
            row: "chain-any-0003-DFD7",
            windows: &[305..=309, 343..=344],
        },
        PassageRecording {
            row: "chain-any-0005-E06B",
            windows: &[281..=285, 319..=320],
        },
        PassageRecording {
            row: "chain-any-0010-DF8D",
            windows: &[239..=243, 277..=278],
        },
    ]);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn darkening_applies_only_reported_actor_turns() {
    replay_passage_turns(&[
        PassageRecording {
            row: "chain-any-0003-DFD7",
            windows: &[185..=189, 223..=224],
        },
        PassageRecording {
            row: "chain-any-0006-E0B5",
            windows: std::slice::from_ref(&(1615..=1634)),
        },
    ]);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn room_offers_keep_actor_landing_warning_and_drawing_order() {
    use sound::{
        CueAllowance, CueId, EffectDisposition, EffectOccasion, EffectOfferResult, OfferPermission,
        SoundGroup, SoundsWaiting,
    };

    let joined = |cue, queue, allowance, waiting| EffectOfferResult {
        cue,
        occasion: EffectOccasion::Usual,
        queue,
        allowance,
        waiting: SoundsWaiting::new(waiting).unwrap(),
        permission: OfferPermission::Enabled,
        result: EffectDisposition::Joined,
    };
    let contact = |cue, waiting| joined(cue, SoundGroup::Contact, CueAllowance::Six, waiting);
    for (row, cut, offers) in [
        (
            "chain-any-0010-DF8D",
            87,
            [contact(CueId::Door, 0), contact(CueId::Land, 1)],
        ),
        (
            "samus-ceres-push",
            993,
            [
                contact(CueId::LowEnergyWarning, 0),
                joined(
                    CueId::SpinEnded,
                    SoundGroup::Action,
                    CueAllowance::Fifteen,
                    0,
                ),
            ],
        ),
    ] {
        check_room_offers(row, cut, offers);
    }
}

fn check_room_offers(row: &str, cut: u64, offers: [sound::EffectOfferResult; 2]) {
    use sound::{SenderCheckpoint, SoundGroup};
    use std::collections::VecDeque;

    at_station(row, cut..=cut, |mut run, mut records, playback| {
        let mut expected = SenderCheckpoint::new(sound::OfferCurrent::ENABLED);
        for group in [SoundGroup::Contact, SoundGroup::Action] {
            expected.senders[group].queue = offers
                .iter()
                .filter(|offer| offer.queue == group)
                .map(|offer| offer.cue)
                .collect::<VecDeque<sound::CueId>>()
                .try_into()
                .unwrap();
        }
        records
            .replay(playback, (), |(), turn, _| {
                let out = turn.advance_checked(&mut run)?;
                assert_eq!(out.effects, offers, "{row} at {cut}");
                assert_eq!(run.view()?.state.sender, expected, "{row} at {cut}");
                Ok(())
            })
            .unwrap();
    });
}
