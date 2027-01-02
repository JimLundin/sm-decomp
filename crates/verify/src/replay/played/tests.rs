use crate::replay::played::ReplayStop;
use core::cmp::Ordering;
use flow::modes::OpeningMusicState;
use game::production::RoomSnapshot;
use std::ops::BitXorAssign;
mod samus_look;
pub(super) use samus_look::check_receivers;

pub(super) fn one_hit_flashback() -> scenes::flashback::Rules {
    use scenes::flashback::{self, ContactRules, HitThreshold};
    let reference = flashback::Rules::REFERENCE;
    flashback::Rules {
        contact: ContactRules {
            hits: HitThreshold::new(1).unwrap(),
            ..reference.contact
        },
        ..reference
    }
}

pub(super) fn one_hit_opening() -> game::production::Rules {
    game::production::Rules {
        front_end: Some(game::production::played::front_end::Rules::REFERENCE),
        flashback: one_hit_flashback(),
        ..game::production::Rules::default()
    }
}

pub(super) fn check_active_rules(
    live: &game::production::Production,
    rules: game::production::Rules,
) {
    let saved = live.save().unwrap();
    let restored = game::production::Production::restore(&saved, live.checkpoint_content(), rules)
        .expect("the new scene no longer needs opening encounter rules");
    assert!(restored.eq(live), "restored scene after the opening");
}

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

    pub(super) fn handoff(&self, cut: u64) -> &Handoff {
        self.samples
            .get(&cut)
            .and_then(Option::as_ref)
            .expect("a handoff sampled at the cut")
    }
}
mod door_contacts;
mod station_slots;

pub(super) fn flip_word(vram: &mut game::state::video::Vram, at: usize, bits: u16) {
    vram.as_mut_slice()
        .get_mut(at)
        .expect("the flipped word is in VRAM")
        .bitxor_assign(bits);
}

pub(crate) fn flipped_words(words: &[u16], at: usize, bits: u16) -> Vec<u16> {
    let (before, rest) = words.split_at_checked(at).expect("flipped word");
    let (&word, after) = rest.split_first().expect("flipped word");
    before
        .iter()
        .copied()
        .chain([word ^ bits])
        .chain(after.iter().copied())
        .collect()
}

pub(crate) fn flipped_vram(
    vram: &game::state::video::Vram,
    at: usize,
    bits: u16,
) -> game::state::video::Vram {
    game::state::video::Vram::try_from(flipped_words(vram.as_slice(), at, bits))
        .expect("flipped VRAM")
}

pub(crate) fn flipped_colour<const COLOURS: usize>(
    cgram: &[game::state::video::CgramWord; COLOURS],
    at: usize,
    bits: u16,
) -> [game::state::video::CgramWord; COLOURS] {
    let words: Vec<u16> = cgram
        .iter()
        .map(|&game::state::video::CgramWord(word)| word)
        .collect();
    let colours: Vec<game::state::video::CgramWord> = flipped_words(&words, at, bits)
        .into_iter()
        .map(game::state::video::CgramWord)
        .collect();
    colours.try_into().expect("flipped colours")
}

pub(super) fn write_words(vram: &mut game::state::video::Vram, at: usize, words: &[u16]) {
    vram.as_mut_slice()
        .get_mut(at..at.strict_add(words.len()))
        .expect("the written words are in VRAM")
        .copy_from_slice(words);
}

use crate::replay::played::rows::{Playback, Replay};

#[test]
fn a_refused_write_cannot_restore_as_a_valid_empty_checkpoint() {
    use crate::replay::result::Outcome;

    #[derive(Debug, PartialEq, serde::Deserialize)]
    struct Saved;

    impl serde::Serialize for Saved {
        fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
            Err(serde::ser::Error::custom("the write is refused"))
        }
    }

    let empty = canonical::try_to_bytes(&[0_u8; 0]).unwrap();
    let refused = Saved;
    assert_eq!(canonical::from_bytes::<()>(&empty), Ok(()));
    assert_eq!(
        canonical::from_bytes::<Saved>(&empty),
        Err(canonical::DecodeError::NonCanonical {
            type_name: std::any::type_name::<Saved>(),
        })
    );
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
    let loaded = data::cache::decode(
        content_cache::CARTRIDGE,
        &data::cache::encode(content_cache::CARTRIDGE, &assets).unwrap(),
    )
    .unwrap();
    let restored = admit(&loaded);
    assert!(
        restored.content() == imported.content(),
        "decoded room content differs from the initial admission"
    );
    assert_eq!(restored.rules(), imported.rules());
}

pub(super) fn play_span(
    run: &mut super::Run,
    rows: &mut super::rows::Rows,
    previous: oracle_record::FrameRecord,
    cuts: std::ops::RangeInclusive<u64>,
) -> Result<(), super::Outcome> {
    let controller = super::seed_controller(&previous)?;
    let &first = cuts.start();
    let &last = cuts.end();
    assert_eq!(
        run.through(rows, Playback::new(previous, controller, cuts))?,
        ReplayStop::expected_end(last.saturating_add(1).saturating_sub(first))
    );
    Ok(())
}

pub(super) const fn nmi_kind(
    record: &oracle_record::FrameRecord,
) -> Option<oracle_record::NmiKind> {
    match record.cut {
        oracle_record::Cut::NmiReturn(nmi) => Some(nmi.kind),
        oracle_record::Cut::VblankWithoutNmi | oracle_record::Cut::NmiStillRunning { .. } => None,
    }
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
    assert_eq!(
        super::play(&missing, "chain-any-0006-E0B5", 992, 994).err(),
        Some(crate::replay::result::Outcome::DataFailure {
            cut: None,
            source: "ceres-health-tail-v1/expected.toml fixture file".into(),
        })
    );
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
    play_span(&mut run, &mut rows, coast, 1157..=1157).unwrap();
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
    run.edit_room(|RoomSnapshot { room: state, .. }| state.place_station(station));
    assert_eq!(run.view().unwrap().state.station, carried.station);
    play_span(&mut run, &mut rows, stopped, 1158..=1261).unwrap();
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

const fn begun_countdown(countdown: ::hud::Countdown) -> Option<::hud::BegunCountdown> {
    match countdown {
        ::hud::Countdown::Begun(timer) => Some(timer),
        ::hud::Countdown::Dormant => None,
    }
}

fn check_escape_clock(
    countdown: ::hud::Countdown,
    cut: u64,
    row: &str,
    before_passage: Option<::hud::BegunCountdown>,
) -> Option<::hud::BegunCountdown> {
    let begun = begun_countdown(countdown);
    assert_ne!(begun, None, "{row} cut {cut} countdown dormant");
    let timer = begun.expect("a begun countdown");
    match (cut, row) {
        (COUNTDOWN_START_CUT, _) => {
            assert_eq!(timer.time_left.hundredths(), 6000);
            assert_eq!(timer.age, ::hud::CountdownAge::BEGUN);
            before_passage
        }
        (1587, _) => {
            assert_eq!(timer.age.frames(), 1);
            before_passage
        }
        (1610, _) => Some(timer),
        (1611 | 1612, MAIN_ESCAPE_ROUTE) => {
            assert_eq!(timer.time_left.hundredths(), 5987);
            assert_eq!(Some(timer), before_passage);
            before_passage
        }
        (1611, _) => {
            assert_eq!(
                timer
                    .time_left
                    .hundredths()
                    .cmp(&before_passage.unwrap().time_left.hundredths()),
                Ordering::Less
            );
            before_passage
        }
        _ => before_passage,
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn warning_defeat_is_carried_by_production() {
    let fixture = RoomFixture::load().unwrap();
    for (row, end) in [(MAIN_ESCAPE_ROUTE, 1612), ("samus-ceres-push", 1611)] {
        carry_warning_defeat(&fixture, row, end);
    }
}

fn carry_warning_defeat(fixture: &RoomFixture, row: &str, end: u64) {
    let ready_cut = COUNTDOWN_START_CUT - 1;
    let (mut run, mut rows, origin) = fixture.start(row, 1270).unwrap();
    play_span(&mut run, &mut rows, origin, 1271..=ready_cut).unwrap();
    let ready = rows.record(ready_cut).unwrap();
    let active = rows.record(COUNTDOWN_START_CUT).unwrap();
    let next = rows.record(COUNTDOWN_START_CUT + 1).unwrap();
    let expected = defeat_after_warning(run.view().unwrap().progress.clone(), &ready, &active);
    check_dormant_countdown(&run, &ready, &active, &next);
    let ready_controller = super::seed_controller(&ready).unwrap();
    let watch = EscapeWatch {
        row,
        expected,
        before_passage: None,
    };
    let result = run
        .witness_through(
            &mut rows,
            super::Witness {
                playback: Playback::new(ready, ready_controller, COUNTDOWN_START_CUT..=end),
                value: watch,
            },
            EscapeWatch::carried,
        )
        .unwrap();
    let restored_turns = end.strict_sub(ready_cut);
    assert_eq!(
        result.replay,
        ReplayStop::expected_end(restored_turns),
        "{row}"
    );
    held_native_defeat(row, &active, &next);
    diagnostic(&format!(
        "COUNTDOWN row={row} start={COUNTDOWN_START_CUT} restored_turns={restored_turns}"
    ));
}

struct EscapeWatch<'row> {
    row: &'row str,
    expected: session::progress::Progress,
    before_passage: Option<::hud::BegunCountdown>,
}

impl EscapeWatch<'_> {
    fn carried(
        self,
        played: &super::Run<'_>,
        super::WitnessedCut { cut, .. }: super::WitnessedCut,
    ) -> Result<Self, super::Outcome> {
        let row = self.row;
        assert_eq!(
            played.view()?.progress,
            &self.expected,
            "{row} {cut} carried MainBoss"
        );
        let before_passage = check_escape_clock(
            played.view()?.state.hud.countdown,
            cut,
            row,
            self.before_passage,
        );
        Ok(Self {
            before_passage,
            ..self
        })
    }
}

fn held_native_defeat(
    row: &str,
    active: &oracle_record::FrameRecord,
    next: &oracle_record::FrameRecord,
) {
    assert!(
        crate::replay::progress::decode(&next.wram)
            .unwrap()
            .defeated
            == crate::replay::progress::decode(&active.wram)
                .unwrap()
                .defeated,
        "{row} 1587 native defeat held"
    );
}

fn defeat_after_warning(
    before: session::progress::Progress,
    ready: &oracle_record::FrameRecord,
    active: &oracle_record::FrameRecord,
) -> session::progress::Progress {
    use types::{Area, BossKind};

    let native_before = crate::replay::progress::decode(&ready.wram).unwrap();
    let native_after = crate::replay::progress::decode(&active.wram).unwrap();
    let main_boss = Some(BossKind::MainBoss);
    assert_eq!(
        main_boss.filter(|&boss| native_before.defeated[Area::Ceres].contains(boss)),
        None
    );
    assert_eq!(
        main_boss.filter(|&boss| native_after.defeated[Area::Ceres].contains(boss)),
        main_boss
    );
    assert_eq!(
        main_boss.filter(|&boss| before.defeated[Area::Ceres].contains(boss)),
        None
    );
    let mut expected = before;
    expected.defeated[Area::Ceres].insert(BossKind::MainBoss);
    expected
}

fn check_dormant_countdown(
    run: &super::Run,
    ready: &oracle_record::FrameRecord,
    active: &oracle_record::FrameRecord,
    next: &oracle_record::FrameRecord,
) {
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
    use super::declarations::Admits;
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
    let boundary = boundary_verdict(run, report);
    let borrowed_labels = borrowed.map(labels);
    let masked_labels = masked.map(labels);
    let verdict = owned_verdict(boundary, run, &unowned, seed_held);
    let observed_outcome = observed_outcome(played);
    ReviewedRun {
        row: run.row.clone(),
        start: run.start,
        end: run.end,
        reviewed_held: run.held,
        reviewed_outcome: run.outcome.clone(),
        observed_held,
        first_deviation: deviation(boundary, run, observed_held, &observed_outcome),
        observed_outcome,
        unowned,
        seed_held: labels(seed_held),
        borrowed: borrowed_labels,
        masked: masked_labels,
        verdict,
    }
}

fn boundary_verdict(run: &super::declarations::Listing, report: Option<&super::Report>) -> Verdict {
    use super::{Outcome, Stop};
    let expected = if run.outcome == Outcome::Pass {
        Stop::End
    } else {
        Stop::At(run.outcome.clone())
    };
    match report {
        Some(observed) if observed.held == run.held && observed.stop == expected => Verdict::Held,
        Some(_) | None => Verdict::Deviated,
    }
}

fn owned_verdict(
    boundary: Verdict,
    run: &super::declarations::Listing,
    unowned: &[String],
    seed_held: &[&str],
) -> Verdict {
    use super::declarations::Origin;
    if unowned.is_empty() && (run.origin != Origin::PowerOn || seed_held.is_empty()) {
        boundary
    } else {
        Verdict::Deviated
    }
}

fn deviation(
    boundary: Verdict,
    run: &super::declarations::Listing,
    held: Option<u64>,
    outcome: &super::Outcome,
) -> Option<u64> {
    match boundary {
        Verdict::Held => None,
        Verdict::Deviated => first_deviation(run, held, outcome),
    }
}

fn labels(items: &[&str]) -> Vec<String> {
    items.iter().copied().map(str::to_owned).collect()
}

fn observed_outcome(played: Result<super::Report, super::Outcome>) -> super::Outcome {
    use super::{Outcome, Stop};
    match played {
        Ok(super::Report {
            stop: Stop::End, ..
        }) => Outcome::Pass,
        Ok(super::Report {
            stop: Stop::At(outcome),
            ..
        })
        | Err(outcome) => outcome,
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
    use super::declarations::Listed;
    use super::{Outcome, Report, Stop};
    let listed = Listed::test_run(test_listing(2, Outcome::Pass), reported_admissions());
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

fn reported_admissions() -> Vec<super::declarations::Admitted> {
    use super::declarations::{Admits, Admitted};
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
    ])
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

    let repository = super::test_repository_root();
    let root = repository.as_path();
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
    reject_non_unicode()
}

#[cfg(unix)]
fn reject_non_unicode() -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    expect_selector_rejection(
        std::ffi::OsStr::from_bytes(b"\xff"),
        "SM_PLAYED is not Unicode",
    )
}

#[cfg(not(unix))]
const fn reject_non_unicode() -> Result<(), String> {
    Ok(())
}

struct TimedReview {
    name: String,
    observed: ReviewedRun,
    duration: std::time::Duration,
}

fn review_pool() -> rayon::ThreadPool {
    let workers = std::env::var("NEXTEST_TEST_THREADS")
        .ok()
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or_default()
        .min(4);
    rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .unwrap()
}

fn report_review(name: &str, observed: &ReviewedRun, elapsed: std::time::Duration) {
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
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn reviewed_runs_hold() -> Result<(), String> {
    use super::declarations::{Listed, PATH};
    use rayon::prelude::{IntoParallelIterator, ParallelIterator};

    let repository = super::test_repository_root();
    let root = repository.as_path();
    let listed = Listed::read(root)?;
    let selected = if listed.run.is_empty() {
        Err(format!("{PATH} lists no run"))
    } else {
        selected_runs(&listed)
    }?;
    let sources = sources();
    let pool = review_pool();
    let reviewed: Vec<TimedReview> = pool.install(|| {
        selected
            .into_par_iter()
            .map(|run| timed_review(&listed, &sources, run))
            .collect()
    });
    let Tally { receipt, wrong } = tally(reviewed);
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

fn timed_review(
    listed: &super::declarations::Listed,
    sources: &super::Sources,
    run: &super::declarations::Listing,
) -> TimedReview {
    let crate::timing::Measured {
        result: observed,
        duration,
    } = crate::timing::measured(|| {
        let played = super::play(sources, &run.row, run.start, run.end);
        review_run(listed, run, played)
    });
    TimedReview {
        name: run.name(),
        observed,
        duration,
    }
}

struct Tally {
    receipt: Receipt,
    wrong: Vec<String>,
}

fn tally(reviewed: Vec<TimedReview>) -> Tally {
    let reported: Vec<TimedReview> = reviewed.into_iter().inspect(TimedReview::report).collect();
    let wrong = reported
        .iter()
        .filter(|review| review.observed.verdict == Verdict::Deviated)
        .map(|review| review.name.clone())
        .collect();
    let receipt = Receipt {
        format: 1,
        run: reported.into_iter().map(|review| review.observed).collect(),
    };
    Tally { receipt, wrong }
}

impl TimedReview {
    fn report(&self) {
        report_review(&self.name, &self.observed, self.duration);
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
    world: game::State<OpeningMusicState>,
    content: game::production::Content,
    rules: game::production::Rules,
}

fn room_with_queue(run: &super::Run) -> QueuedRoom {
    use game::production::Rules;
    let QueuedAudio { world, content } =
        queued_audio(run.outgoing.as_ref().unwrap_or(&run.production));
    let rules = Rules {
        played: Some(run.played.rules().clone()),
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
    pub(super) world: game::State<OpeningMusicState>,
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
    let starting_world = seed_world(room);
    let world = game::State {
        audio: Some(Box::new(audio)),
        ..starting_world
    };
    let starting_content = room.checkpoint_content();
    let bank = sound::EffectBank::new(&[sound::EffectBankRow::new(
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
    run: &super::Run,
    departure: &game::production::played::departure::Content,
    cut: u64,
) -> game::production::Production {
    use game::production::{Production, System};

    let QueuedRoom {
        world,
        content,
        rules,
    } = room_with_queue(run);
    let admit = |selection| {
        Production::admit_world(world.clone(), selection, content.clone(), rules.clone()).unwrap()
    };
    refuse_audio_scope(
        admit(types::set_of([System::Scene, System::Audio])),
        departure,
    );
    let carried = enter_restorable_shaft(admit(types::set_of([System::Scene])), departure);
    assert!(
        carried.transport() == world.audio.as_deref(),
        "shaft lost audio at cut {cut}"
    );
    assert_eq!(
        started_controls(&carried),
        started_controls(&run.production),
        "shaft controls at cut {cut}"
    );

    let found = carried.escape_content();
    assert_ne!(found, None, "missing shaft context at cut {cut}");
    let assets = found.expect("a shaft context");
    assert_eq!(&assets.departure, departure);
    let resumed = restore_escape(&carried, assets, content, rules);
    assert!(carried == resumed, "saved shaft changed at cut {cut}");
    resumed
}

fn refuse_audio_scope(
    mut selected_audio: game::production::Production,
    departure: &game::production::played::departure::Content,
) {
    let before = selected_audio.save().unwrap();
    assert_eq!(
        selected_audio.enter_shaft(departure),
        Err(game::production::ShaftAdmissionFault::Scope)
    );
    assert!(
        selected_audio.save().unwrap() == before,
        "refused shaft entry keeps the save"
    );
}

fn enter_restorable_shaft(
    mut carried: game::production::Production,
    departure: &game::production::played::departure::Content,
) -> game::production::Production {
    let mut restored = carried.restore_from(&carried.save().unwrap()).unwrap();
    carried.enter_shaft(departure).unwrap();
    restored.enter_shaft(departure).unwrap();
    assert!(
        carried == restored,
        "a restored room must enter the same shaft"
    );
    carried
}

fn started_controls(
    production: &game::production::Production,
) -> types::save_files::ControlBindings {
    production
        .cartridge()
        .and_then(game::production::played::front_end::Cartridge::started)
        .unwrap()
        .profile
        .controls
}

fn restore_escape(
    carried: &game::production::Production,
    assets: &game::production::escape_departure::Content,
    content: game::production::Content,
    rules: game::production::Rules,
) -> game::production::Production {
    use game::production::SceneContent;
    let escape_content = game::production::Content {
        scene: Some(SceneContent::Escape(Box::new(assets.clone()))),
        ..content
    };
    let escape_rules = game::production::Rules {
        played: None,
        ..rules
    };
    game::production::Production::restore(&carried.save().unwrap(), escape_content, escape_rules)
        .expect("shaft lost the expected audio content or camera rule")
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

    let repository = super::test_repository_root();
    let root = repository.as_path();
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
    assert_eq!(
        listed.unowned(Admits::Masked, &masked),
        Vec::<String>::new()
    );
}

fn at_station<'a>(
    fixture: &'a RoomFixture,
    row: &str,
    cuts: std::ops::RangeInclusive<u64>,
) -> super::indexed::RoomPlayback<'a> {
    let (run, rows, origin) = fixture.start(row, cuts.start().saturating_sub(1)).unwrap();
    let controller = super::seed_controller(&origin).unwrap();
    super::indexed::RoomPlayback {
        run,
        rows,
        playback: Playback::new(origin, controller, cuts),
    }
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
    let fixture = RoomFixture::load().unwrap();
    let super::indexed::RoomPlayback {
        mut run,
        mut rows,
        playback,
    } = at_station(&fixture, ROW, 1..=103);
    let mut replay = Replay::new(playback);
    let spin = replay
        .cuts()
        .try_fold(None, |previous, cut| {
            later_spin(previous, &mut run, replay.turn_at(&mut rows, cut)?)
        })
        .unwrap()
        .expect("the first spin must occur");
    assert_eq!(spin, 103);
    assert_eq!(shaft.seed_frame + spin, 8641);
}

fn later_spin(
    previous: Option<u64>,
    run: &mut super::Run,
    turn: &super::rows::Turn,
) -> Result<Option<u64>, super::Outcome> {
    assert_eq!(previous, None, "spin began before the last cut");
    first_spin(run, turn)
}

fn first_spin(
    run: &mut super::Run,
    turn: &super::rows::Turn,
) -> Result<Option<u64>, super::Outcome> {
    use player::pose::{Action, Sprite, Turn};
    let mut restored = run.restore_room(turn.cut.saturating_sub(1))?;
    let state = run.view()?.state;
    let before = state.samus;
    let energy = state.health.energy.whole;
    let inputs = run.room_inputs(turn, &state.passage.doors)?;
    let direct = turn.advance(run)?;
    turn.check_continuation(&mut restored, run, &direct)?;
    let after = run.view()?.state.samus.figure;
    let outputs = &direct.outputs;
    if after.pose.action.is_spin() {
        assert_eq!(before.figure.pose.action, Action::Turning(Turn::Ground));
        assert_eq!(after.pose.action, Action::Spinning);
        assert_eq!(after.sprite, Sprite::Plain);
        plain_spin_offers(&outputs.sound_offers);
        let movement = outputs.movement.as_ref().unwrap();
        let frame = game::production::played::samus::frame_inputs(&inputs, None, energy);
        let waiting = crate::replay::appearance::sounds_waiting(&turn.previous.wram)?;
        let change = SpinChange {
            before,
            after,
            waiting,
        };
        assert_eq!(
            spin_cues(run, &change, movement, &frame),
            outputs.sound_offers,
            "spin cue at movie cut 8641"
        );
        screw_attack_cue(run, &change, movement, frame);
        Ok(Some(turn.cut))
    } else {
        no_spin_offer(&outputs.sound_offers);
        Ok(None)
    }
}

fn no_spin_offer(offers: &player::PlayerSoundOffers) {
    use sound::CueId;
    assert_eq!(
        offers.offers().position(|cue| matches!(
            cue.cue,
            CueId::PlainSpin | CueId::SpaceJump | CueId::ScrewAttack
        )),
        None
    );
}

fn plain_spin_offers(offers: &player::PlayerSoundOffers) {
    let plain = sound::EffectOffer::usual(sound::CueId::PlainSpin);
    assert_eq!(offers.selected_figure, Some(plain));
    assert_eq!(
        offers.offers().collect::<Vec<sound::EffectOffer>>(),
        [plain]
    );
}

struct SpinChange {
    before: player::State,
    after: player::appearance::Figure,
    waiting: sound::SoundsWaiting,
}

fn spin_cues(
    run: &super::Run,
    change: &SpinChange,
    movement: &player::movement::Outcome,
    sample: &player::PlayerFrame,
) -> player::PlayerSoundOffers {
    let observed = player::appearance_inputs(change.before.figure, change.after, movement, sample);
    let turn_frame = player::appearance::AppearanceFrame::of_play(observed, Some(sample.hurt));
    let updated = player::appearance::update(
        change.before.appearance,
        &turn_frame,
        player::appearance::BoostSound::Observed(change.waiting),
        &player::appearance::AppearanceModel {
            content: run.played.content().appearance.content(),
            rules: &run.played.rules().appearance,
        },
    )
    .unwrap();
    updated.outputs.sounds
}

fn screw_attack_cue(
    run: &super::Run,
    change: &SpinChange,
    movement: &player::movement::Outcome,
    frame: player::PlayerFrame,
) {
    let &(mut changed) = frame.items.switched_on();
    changed.insert(types::Item::ScrewAttack);
    let screw_attack_frame = player::PlayerFrame {
        items: changed.into(),
        ..frame
    };
    assert_eq!(
        spin_cues(run, change, movement, &screw_attack_frame),
        player::PlayerSoundOffers {
            selected_figure: Some(sound::EffectOffer::usual(sound::CueId::ScrewAttack)),
            ..player::PlayerSoundOffers::NONE
        },
        "spin cue at movie cut 8641"
    );
}

struct ContactSteps {
    contact: player::appearance::GraphicalContact,
    holds: usize,
    advances: usize,
    wraps: Vec<u64>,
}
impl ContactSteps {
    const fn starting(contact: player::appearance::GraphicalContact) -> Self {
        Self {
            contact,
            holds: 0,
            advances: 0,
            wraps: Vec::new(),
        }
    }

    fn after(self, contact: player::appearance::GraphicalContact, cut: u64) -> Self {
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

fn current_contact(run: &super::Run) -> player::appearance::GraphicalContact {
    player::appearance::GraphicalContact {
        figure: run.view().unwrap().state.samus.figure,
        progress: run
            .view()
            .unwrap()
            .state
            .samus
            .appearance
            .animation
            .progress,
    }
}

fn contact_step(
    run: &mut super::Run,
    queue: &sound::State,
    steps: ContactSteps,
    turn: &super::rows::Turn,
) -> Result<ContactSteps, super::Outcome> {
    let output = turn.advance_checked(run)?;
    assert!(
        run.production.transport() == Some(queue),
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
    Ok(steps.after(current_contact(run), turn.cut))
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ordinary_running_carries_contact_and_first_wrap() {
    use game::production::{Production, System};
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
    let start = ContactSteps::starting(current_contact(&run));
    let mut replay = Replay::new(Playback::new(seed, controller, 7..=15));
    let steps = replay
        .cuts()
        .try_fold(start, |steps, cut| {
            contact_step(&mut run, &queue, steps, replay.turn_at(&mut rows, cut)?)
        })
        .unwrap();
    assert_eq!(steps.holds, 5);
    assert_eq!(steps.advances, 4);
    assert_eq!(steps.wraps, [14]);
    resume_ordinary(&run.production, queued_content, rules);
}

fn resume_ordinary(
    production: &game::production::Production,
    content: game::production::Content,
    rules: game::production::Rules,
) {
    let resumed =
        game::production::Production::restore(&production.save().unwrap(), content, rules)
            .expect("ordinary play changed audio content or camera rules");
    assert!(&resumed == production, "resumed production");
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

fn ceres_door_turns(turn: &super::rows::Turn) -> Result<usize, super::Outcome> {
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
    state: &game::production::played::State,
    clock: game::production::played::frame::State,
    turn: &super::rows::Turn,
) -> Result<(), super::Outcome> {
    let expected_fade = native_fade(turn)?;
    let actual_fade = played_fade(&state.passage.doors);
    assert_eq!(
        actual_fade, expected_fade,
        "{} cut {}: shade",
        turn.place.row, turn.cut
    );
    let expected_clock = super::frame::seed(&turn.current.wram)?;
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

fn native_fade(turn: &super::rows::Turn) -> Result<Option<rooms::doors::Phase>, super::Outcome> {
    use rooms::doors::{FadeTime, Phase};
    let read = |at| super::shaft_native::word(&turn.current, at);
    Ok(if read(0x0998)? == 11 {
        match read(0x099c)? {
            0xe2db => Some(Phase::Darkening(FadeTime(read(0xc400)?))),
            0xe737 => Some(Phase::Brightening(FadeTime(read(0xc400)?))),
            _ => None,
        }
    } else {
        None
    })
}

fn played_fade(doors: &rooms::doors::Doors) -> Option<rooms::doors::Phase> {
    use rooms::doors::{Doors, Passage, Phase};
    match doors {
        &Doors::Passing(Passage {
            phase: phase @ (Phase::Darkening(_) | Phase::Brightening(_)),
            ..
        }) => Some(phase),
        Doors::Passing(_) | Doors::Play => None,
    }
}

fn check_passage_turn(
    run: &mut super::Run,
    turn: &super::rows::Turn,
    windows: &[std::ops::RangeInclusive<u64>],
) -> Result<(), super::Outcome> {
    let output = turn.advance(run)?.outputs;
    if windows.iter().any(|window| window.contains(&turn.cut)) {
        assert_eq!(
            output.station.ceres_doors.len(),
            ceres_door_turns(turn)?,
            "{} cut {}: Ceres door turns",
            turn.place.row,
            turn.cut
        );
        compare_passage_fade(run.view().unwrap().state, run.view().unwrap().clock, turn)
    } else {
        Ok(())
    }
}

struct PassageRecording {
    row: String,
    windows: Vec<std::ops::RangeInclusive<u64>>,
}

fn replay_passage_turns(cases: &[PassageRecording]) {
    let sources = sources();
    let lock = super::read_lock(&sources).unwrap();
    let content = super::ordinary::Content::load(&sources.rom).unwrap();
    for PassageRecording { row, windows } in cases {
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
        let mut replay = Replay::new(Playback::new(seed, controller, 1..=end));
        for cut in replay.cuts() {
            let turn = replay.turn_at(&mut rows, cut).unwrap();
            check_passage_turn(&mut run, turn, windows).unwrap();
        }
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn brightening_steps_doors_on_work_start() {
    replay_passage_turns(&[
        PassageRecording {
            row: "chain-any-0003-DFD7".to_owned(),
            windows: Vec::from([305..=309, 343..=344]),
        },
        PassageRecording {
            row: "chain-any-0005-E06B".to_owned(),
            windows: Vec::from([281..=285, 319..=320]),
        },
        PassageRecording {
            row: "chain-any-0010-DF8D".to_owned(),
            windows: Vec::from([239..=243, 277..=278]),
        },
    ]);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn darkening_applies_only_reported_actor_turns() {
    replay_passage_turns(&[
        PassageRecording {
            row: "chain-any-0003-DFD7".to_owned(),
            windows: Vec::from([185..=189, 223..=224]),
        },
        PassageRecording {
            row: "chain-any-0006-E0B5".to_owned(),
            windows: Vec::from(std::slice::from_ref(&(1615..=1634))),
        },
    ]);
}

fn joined(
    cue: sound::CueId,
    queue: sound::SoundGroup,
    allowance: sound::CueAllowance,
    waiting: u8,
) -> sound::EffectOfferResult {
    sound::EffectOfferResult {
        cue,
        occasion: sound::EffectOccasion::Usual,
        queue,
        allowance,
        waiting: sound::SoundsWaiting::new(waiting).unwrap(),
        permission: sound::OfferPermission::Enabled,
        result: sound::EffectDisposition::Joined,
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn room_offers_keep_actor_landing_warning_and_drawing_order() {
    use sound::{CueAllowance, CueId, SoundGroup};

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

fn offered_sender(
    offers: &[sound::EffectOfferResult; 2],
    group: sound::SoundGroup,
    sender: sound::SenderState,
) -> sound::SenderState {
    use sound::SoundGroup;
    use std::collections::VecDeque;

    match group {
        SoundGroup::Contact | SoundGroup::Action => sound::SenderState {
            queue: offers
                .iter()
                .filter(|offer| offer.queue == group)
                .map(|offer| offer.cue)
                .collect::<VecDeque<sound::CueId>>()
                .try_into()
                .unwrap(),
            ..sender
        },
        SoundGroup::Ambient => sender,
    }
}

fn check_room_offers(row: &str, cut: u64, offers: [sound::EffectOfferResult; 2]) {
    use sound::SenderCheckpoint;

    let fixture = RoomFixture::load().unwrap();
    let super::indexed::RoomPlayback {
        mut run,
        mut rows,
        playback,
    } = at_station(&fixture, row, cut..=cut);
    let ready = SenderCheckpoint::new(sound::OfferCurrent::ENABLED);
    let expected = SenderCheckpoint {
        senders: ready
            .senders
            .map(|group, sender| offered_sender(&offers, group, sender)),
        ..ready
    };
    let mut replay = Replay::new(playback);
    for played in replay.cuts() {
        let turn = replay.turn_at(&mut rows, played).unwrap();
        let out = turn.advance_checked(&mut run).unwrap();
        assert_eq!(out.effects, offers, "{row} at {cut}");
        assert_eq!(run.view().unwrap().state.sender, expected, "{row} at {cut}");
    }
}

fn escape_seed(run: &game::production::Production) -> Option<game::ModeState<OpeningMusicState>> {
    use game::production::escape_departure::State;
    let escape = match (run.escape_shaft(), run.departure(), run.zebes()) {
        (Some(shaft), _, _) => State::Shaft(Box::new(shaft.clone())),
        (_, Some(departure), _) if run.escape_content().is_some() => {
            State::Cinematics(Box::new(departure.clone()))
        }
        (_, Some(departure), _) => State::Departure(Box::new(departure.clone())),
        (_, _, Some(zebes)) => State::Zebes(Box::new(zebes.clone())),
        (None, None, None) => State::LandingSite(Box::new(run.landing_site()?.clone())),
    };
    Some(game::ModeState::Escape(Box::new(escape)))
}

fn seed_mode(run: &game::production::Production) -> Option<game::ModeState<OpeningMusicState>> {
    run.room_snapshot()
        .map(|snapshot| game::ModeState::Played(Box::new(snapshot.room.clone())))
        .or_else(|| {
            run.front_end().map(|state| {
                game::ModeState::FrontEnd(Box::new(
                    game::production::played::front_end::Continuation {
                        state: state.clone(),
                    },
                ))
            })
        })
        .or_else(|| {
            run.flight()
                .map(|flight| game::ModeState::CeresFlight(Box::new(flight.clone())))
        })
        .or_else(|| {
            run.scoped_blackout()
                .map(|state| game::ModeState::Blackout(Box::new(state.clone())))
        })
        .or_else(|| escape_seed(run))
        .or_else(|| {
            run.intro_missiles()
                .map(|state| game::ModeState::Intro(game::IntroState::Missiles(Box::new(*state))))
        })
        .or_else(|| run.mode().cloned())
}

pub(crate) fn seed_world(run: &game::production::Production) -> game::State<OpeningMusicState> {
    game::State {
        movement: run.movement().copied(),
        figure: run.figure(),
        mode: seed_mode(run),
        appearance: run.appearance().copied(),
        camera: run.camera().copied(),
        progress: run.progress().cloned(),
        projectiles: run.projectiles().cloned().map(Box::new),
        audio: run.transport().cloned().map(Box::new),
        video: run
            .room_snapshot()
            .map(|snapshot| game::VideoState::Room(snapshot.video.clone()))
            .or_else(|| run.video_state().cloned())
            .or_else(|| {
                run.video()
                    .cloned()
                    .map(Box::new)
                    .map(game::VideoState::Platform)
            }),
        cartridge: run.cartridge().cloned().map(Box::new),
        frame_clock: run.frame_clock(),
    }
}
