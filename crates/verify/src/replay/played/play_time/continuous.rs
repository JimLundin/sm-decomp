#![cfg(test)]

use super::super::{Sources, Stop, open_rows, power_on, read_lock, tests};
use crate::cache::Cache;
use crate::lock::{Lock, RowId, Sha256};
use core::cmp::Ordering;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Fixture {
    indexed_case: String,
    consumer: String,
    fields: [String; 4],
    row: Vec<PinnedRow>,
    case: Vec<Case>,
}

#[derive(Deserialize)]
struct PinnedRow {
    id: String,
    seed_record: String,
    pads: String,
    cuts: [u64; 2],
}

#[derive(Deserialize)]
struct Case {
    id: String,
    spans: Vec<Span>,
}

#[derive(Deserialize)]
struct Span {
    row: String,
    cuts: [u64; 2],
}

const BOOT: &str = "any-power-on";
const FINAL_ROOM_CUT: u64 = 13_311;

#[derive(Clone, Copy)]
enum End {
    FinalRoomWork,
    FirstCarry,
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ceres_clock_prefix() {
    check(End::FinalRoomWork);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ceres_clock_first_carry() {
    check(End::FirstCarry);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RowBounds {
    first: u64,
    last: u64,
}

fn bind_rows(
    pinned_rows: &[PinnedRow],
    sources: &Sources,
    lock: &Lock,
) -> BTreeMap<String, RowBounds> {
    let root = sources.lock.ancestors().nth(3).unwrap();
    let mut rows = open_rows(sources, lock, BOOT).unwrap();
    let mut seeds = crate::replay::seeds::Seeds::new(root);
    let mut contiguity = Contiguity { previous_end: None };
    let bounds = pinned_rows.iter().fold(BTreeMap::new(), |bounds, pinned| {
        with_row(
            bounds,
            pinned,
            contiguity.follow(pinned_bounds(pinned, sources, lock, &mut seeds)),
        )
    });
    check_row_places(&mut rows, pinned_rows, &bounds);
    bounds
}

struct Contiguity {
    previous_end: Option<u64>,
}

impl Contiguity {
    fn follow(&mut self, bounds: RowBounds) -> RowBounds {
        if let Some(last_end) = self.previous_end {
            assert_eq!(bounds.first, last_end.checked_add(1).unwrap());
        }
        self.previous_end = Some(bounds.last);
        bounds
    }
}

fn with_row(
    mut bounds: BTreeMap<String, RowBounds>,
    pinned: &PinnedRow,
    row: RowBounds,
) -> BTreeMap<String, RowBounds> {
    assert_eq!(bounds.insert(pinned.id.clone(), row), None);
    bounds
}

fn pinned_bounds(
    pinned: &PinnedRow,
    sources: &Sources,
    lock: &Lock,
    seeds: &mut crate::replay::seeds::Seeds,
) -> RowBounds {
    let row = lock.row(&RowId(pinned.id.clone())).unwrap();
    assert_eq!(
        row.seed_record,
        Some(Sha256::try_from(pinned.seed_record.as_str()).unwrap())
    );
    assert_eq!(row.pads, Sha256::try_from(pinned.pads.as_str()).unwrap());
    let [start, end] = pinned.cuts;
    assert_eq!(start, 0);
    assert_eq!(end.cmp(&row.frames.0), Ordering::Less);
    let _ = Cache::open(&sources.cache, row).unwrap();
    let first = seeds.first_frame(row).unwrap();
    let last = first.checked_add(end).unwrap();
    RowBounds { first, last }
}

fn check_row_places(
    rows: &mut crate::replay::played::rows::Rows,
    pinned_rows: &[PinnedRow],
    bounds: &BTreeMap<String, RowBounds>,
) {
    for pinned in pinned_rows {
        let RowBounds { first, last } = bounds
            .get(pinned.id.as_str())
            .copied()
            .expect("bounds of a pinned row");
        let [start, end] = pinned.cuts;
        assert_eq!(
            rows.place(first).unwrap(),
            crate::replay::played::rows::RowLocation::new(pinned.id.clone(), start)
        );
        assert_eq!(
            rows.place(last).unwrap(),
            crate::replay::played::rows::RowLocation::new(pinned.id.clone(), end)
        );
    }
}

fn ceres_fixture() -> Fixture {
    const CERES_CLOCK_TEXT: &str = include_str!(
        "../../../../../../docs/behaviours/research/game/play-time-ceres.sources.toml"
    );
    let fixture: Fixture = toml::from_str(CERES_CLOCK_TEXT).unwrap();
    assert_eq!(fixture.indexed_case, "play-time/ceres-continuous-clock");
    assert_eq!(fixture.consumer, "played::play_time");
    assert_eq!(fixture.fields, ["hours", "minutes", "seconds", "frames"]);
    fixture
}

fn check(end: End) {
    let fixture = ceres_fixture();
    let sources = tests::sources();
    let lock = read_lock(&sources).unwrap();
    let bounds = bind_rows(&fixture.row, &sources, &lock);
    let first = first_cut(&fixture.row, &bounds);
    let carry = fixture
        .case
        .iter()
        .find(|case| case.id == "R-ceres-first-carry")
        .unwrap();
    check_case_spans(&fixture.case, &bounds);
    let carry_cut = carry_cut(carry, &bounds);

    let last = match end {
        End::FinalRoomWork => FINAL_ROOM_CUT,
        End::FirstCarry => carry_cut,
    };
    let mut rows = open_rows(&sources, &lock, BOOT).unwrap();
    let report = power_on::play(&mut rows, &sources.rom, BOOT, 0..=last).unwrap();
    assert_eq!(
        rows.place(FINAL_ROOM_CUT).unwrap(),
        crate::replay::played::rows::RowLocation::new("chain-any-0011-DF45".into(), 239)
    );
    let compared = rows.clock_cuts.as_slice();
    report_prefix(&fixture.indexed_case, &report, compared);
    assert_eq!(report.stop, Stop::End);
    assert_eq!(report.held, last);
    assert_eq!(compared, (first..=last).collect::<Vec<u64>>().as_slice());
    match end {
        End::FinalRoomWork => assert_eq!(compared.len(), 4_997),
        End::FirstCarry => assert_eq!(compared.len(), 253),
    }
    for case in &fixture.case {
        for span in &case.spans {
            report_span(&case.id, span, &bounds, last);
        }
    }
}

fn report_prefix(indexed_case: &str, report: &crate::replay::played::Report, compared: &[u64]) {
    tests::diagnostic(&format!(
        "{} prefix held={} clock_comparisons={} first={:?} last={:?} stop={:?}",
        indexed_case,
        report.held,
        compared.len(),
        compared.first(),
        compared.last(),
        report.stop
    ));
}

fn first_cut(pinned_rows: &[PinnedRow], bounds: &BTreeMap<String, RowBounds>) -> u64 {
    pinned_rows
        .first()
        .and_then(|row| bounds.get(row.id.as_str()))
        .expect("bounds of the first pinned row")
        .first
}

fn check_case_spans(cases: &[Case], bounds: &BTreeMap<String, RowBounds>) {
    for case in cases {
        assert_ne!(case.spans.len(), 0, "{}", case.id);
        for span in &case.spans {
            let RowBounds {
                first: first_cut,
                last,
            } = bounds
                .get(span.row.as_str())
                .copied()
                .expect("bounds of a case row");
            let [low, high] = span.cuts;
            assert_ne!(low.cmp(&high), Ordering::Greater, "{}", case.id);
            assert_ne!(
                high.cmp(&last.checked_sub(first_cut).unwrap()),
                Ordering::Greater,
                "{}",
                case.id
            );
        }
    }
}

fn carry_cut(carry: &Case, bounds: &BTreeMap<String, RowBounds>) -> u64 {
    let held_span = carry.spans.first().expect("first carry span");
    let [_, carry_last_cut] = held_span.cuts;
    bounds
        .get(held_span.row.as_str())
        .expect("bounds of the carry row")
        .first
        .checked_add(carry_last_cut)
        .unwrap()
}

fn report_span(id: &str, span: &Span, bounds: &BTreeMap<String, RowBounds>, last: u64) {
    let row_start = bounds
        .get(span.row.as_str())
        .expect("bounds of a span row")
        .first;
    let [authored_start, authored_end] = span.cuts;
    let first_cut = row_start.checked_add(authored_start).unwrap();
    if first_cut <= last {
        let last_cut = last.checked_sub(row_start).unwrap();
        let held_end = authored_end.min(last_cut);
        let label = if held_end == authored_end {
            ""
        } else {
            " (partial)"
        };
        tests::diagnostic(&format!(
            "{} {} cuts {}..={}{}",
            id, span.row, authored_start, held_end, label,
        ));
    }
}
