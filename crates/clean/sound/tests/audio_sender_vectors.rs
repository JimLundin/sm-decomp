#![cfg(test)]

mod offer_bank;

use enum_map::EnumMap;
use serde::Deserialize;
use sound::frame::{AudioPlayback, EffectCadence, FrameCadence, TurnCount};
use sound::{
    Admission, Content, CueAllowance, CueId, CueQueue, DemoPlayback, EchoWrites, EffectBank,
    EffectBankError, EffectBankRow, EffectDisposition, EffectOccasion, EffectOffer,
    EffectOfferResult, EffectRefusal, EffectSender, EffectService, EffectWork,
    ExplosionSuppression, GroupState, Loudness, OfferCurrent, OfferPermission, OfferRule, Playback,
    ReleaseMemory, Request, ResidentMusicReply, SenderCheckpoint, SenderProgress, SenderState,
    SenderWork, SongMix, SongState, SoundGroup, Sounds, SoundsWaiting,
};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use types::program::Frames;
use vector_file::NonEmpty;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    entries: NonEmpty<String>,
    bank: String,
    run: Run,
    rules: Option<Rules>,
}

#[derive(Deserialize)]
enum Run {
    Work(Work),
    Delivery(Delivery),
    RejectBank(NonEmpty<BadContent>),
    RejectSave(NonEmpty<BadSave>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Work {
    #[serde(default)]
    before: BTreeMap<SoundGroup, GroupSeed>,
    before_permission: Option<OfferPermission>,
    #[serde(default)]
    driver_staged: BTreeMap<SoundGroup, Request>,
    steps: NonEmpty<Step>,
    expect: WorkExpectation,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkExpectation {
    #[serde(default)]
    after: BTreeMap<SoundGroup, GroupSeed>,
    after_permission: Option<OfferPermission>,
    reports: Vec<ReportRow>,
    #[serde(default)]
    delivered: Vec<(SoundGroup, CueId)>,
    refusal: Option<EffectRefusal>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    rows: NonEmpty<EffectBankRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BadContent {
    duplicate: EffectBankRow,
    refusal: EffectBankError,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BadSave {
    sender: BTreeMap<SoundGroup, GroupSeed>,
    refusal: EffectRefusal,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delivery {
    sender: BTreeMap<SoundGroup, GroupSeed>,
    service: NonEmpty<ServiceStep>,
}

#[derive(Deserialize)]
enum Hold {
    Hold,
}

#[derive(Deserialize)]
enum Release {
    Release,
}

#[derive(Deserialize)]
enum Restore {
    Restore,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    cue: Option<CueId>,
    occasion: Option<EffectOccasion>,
    permission: Option<OfferPermission>,
    hold: Option<Hold>,
    release: Option<Release>,
    demo: Option<DemoPlayback>,
    explosion: Option<ExplosionSuppression>,
    service: Option<SoundGroup>,
    reply: Option<Request>,
    restore: Option<Restore>,
    producer: Option<Producer>,
}

impl Step {
    fn composed_offers(&self) -> Vec<EffectOffer> {
        self.producer
            .iter()
            .flat_map(Producer::offers)
            .copied()
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
enum Producer {
    BoostAtLapEnd {
        #[serde(rename = "input")]
        _input: BoostInput,
        #[serde(rename = "after")]
        _after: BoostOutput,
        offers: NonEmpty<EffectOffer>,
    },
    RestartFigure {
        #[serde(rename = "input")]
        _input: RestartInput,
        offers: NonEmpty<EffectOffer>,
    },
}

impl Producer {
    const fn offers(&self) -> &NonEmpty<EffectOffer> {
        match self {
            Self::BoostAtLapEnd { offers, .. } | Self::RestartFigure { offers, .. } => offers,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoostClip {
    #[serde(rename = "holds")]
    _holds: NonEmpty<Frames>,
    #[serde(rename = "again")]
    _again: types::program::StepIndex,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoostInput {
    #[serde(rename = "stage")]
    _stage: u8,
    #[serde(rename = "laps_left")]
    _laps_left: u8,
    #[serde(rename = "step")]
    _step: Option<u8>,
    #[serde(rename = "hold")]
    _hold: Option<Frames>,
    #[serde(rename = "contact_step")]
    _contact_step: Option<u8>,
    #[serde(rename = "clip")]
    _clip: Option<BoostClip>,
    #[serde(rename = "contacts")]
    _contacts: Option<Vec<u8>>,
    #[serde(rename = "first_holds")]
    _first_holds: [Frames; 5],
    #[serde(rename = "laps")]
    _laps: [u8; 5],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoostOutput {
    #[serde(rename = "stage")]
    _stage: u8,
    #[serde(rename = "first_hold")]
    _first_hold: Frames,
    #[serde(rename = "laps_left")]
    _laps_left: u8,
}

#[derive(Deserialize)]
enum RestartAction {
    WallJumping,
}

#[derive(Deserialize)]
enum RestartSprite {
    Plain,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestartInput {
    #[serde(rename = "action")]
    _action: RestartAction,
    #[serde(rename = "sprite")]
    _sprite: RestartSprite,
    #[serde(rename = "step")]
    _step: u8,
    #[serde(rename = "equipped")]
    _equipped: types::Item,
    #[serde(rename = "sections")]
    _sections: [u8; 3],
}

#[derive(Deserialize)]
struct ReportRow(
    CueId,
    EffectOccasion,
    SoundGroup,
    CueAllowance,
    SoundsWaiting,
    OfferPermission,
    EffectDisposition,
);

impl ReportRow {
    fn report(&self) -> EffectOfferResult {
        let &Self(cue, occasion, queue, allowance, waiting, permission, result) = self;
        EffectOfferResult {
            cue,
            occasion,
            queue,
            allowance,
            waiting,
            permission,
            result,
        }
    }
}

const fn current(permission: OfferPermission) -> OfferCurrent {
    match permission {
        OfferPermission::Enabled => OfferCurrent::ENABLED,
        OfferPermission::Disabled => OfferCurrent {
            sounds: Sounds::Disabled,
            ..OfferCurrent::ENABLED
        },
        OfferPermission::Demo => OfferCurrent {
            demo: DemoPlayback::Active,
            ..OfferCurrent::ENABLED
        },
        OfferPermission::Explosion => OfferCurrent {
            power_bomb: ExplosionSuppression::Active,
            ..OfferCurrent::ENABLED
        },
    }
}

fn checkpoint(seed: &BTreeMap<SoundGroup, GroupSeed>, current: OfferCurrent) -> SenderCheckpoint {
    let fresh = SenderCheckpoint::new(current);
    SenderCheckpoint {
        senders: fresh
            .senders
            .map(|group, sender| seeded_sender(seed.get(&group), sender)),
        request_lines: fresh
            .request_lines
            .map(|group, line| seeded_line(seed.get(&group), line)),
        current: fresh.current,
    }
}

fn seeded_sender(snapshot: Option<&GroupSeed>, sender: SenderState) -> SenderState {
    match snapshot {
        Some(seed) => SenderState {
            queue: seed.queue.clone(),
            progress: match &seed.progress {
                Some(progress) => progress.clone(),
                None => sender.progress,
            },
        },
        None => sender,
    }
}

fn seeded_line(snapshot: Option<&GroupSeed>, line: Request) -> Request {
    match snapshot {
        Some(seed) => seed.line.unwrap_or(Request::Absent),
        None => line,
    }
}

fn bank_for(row: &Vector, fixtures: &BTreeMap<String, Vec<EffectBankRow>>) -> EffectBank {
    let rows = fixtures.get(&row.bank).expect("known bank");
    let replacements = Vec::from_iter(row.rules.iter().flat_map(|rules| &rules.rows).copied());
    for &replacement in &replacements {
        assert_ne!(
            rows.iter()
                .position(|&entry| is_same_offer(entry, replacement)),
            None,
            "replacement names an existing row"
        );
    }
    let replaced = rows.iter().map(|&entry| replaced_row(entry, &replacements));
    EffectBank::new(Vec::from_iter(replaced)).expect("admitted bank")
}

fn is_same_offer(entry: EffectBankRow, replacement: EffectBankRow) -> bool {
    entry.cue == replacement.cue && entry.occasion == replacement.occasion
}

fn replaced_row(entry: EffectBankRow, replacements: &[EffectBankRow]) -> EffectBankRow {
    match replacements
        .iter()
        .rev()
        .find(|&&replacement| is_same_offer(entry, replacement))
    {
        Some(&replacement) => replacement,
        None => entry,
    }
}

fn check_bad_contents(id: &str, rows: &[EffectBankRow], bad: &NonEmpty<BadContent>) {
    for invalid in bad {
        let malformed = rows.iter().copied().chain([invalid.duplicate]);
        assert_eq!(EffectBank::new(malformed), Err(invalid.refusal), "{id}");
    }
}

#[test]
fn a_cues_occasions_share_one_checked_queue() {
    let usual = EffectBankRow::new(
        CueId::Land,
        SoundGroup::Action,
        EffectOccasion::Usual,
        CueAllowance::One,
    );
    let touchdown = EffectBankRow::new(
        CueId::Land,
        SoundGroup::Action,
        EffectOccasion::Touchdown,
        CueAllowance::Three,
    );
    let conflicting = EffectBankRow {
        queue: Some(SoundGroup::Ambient),
        ..touchdown
    };
    for (rows, error) in [
        ([usual, conflicting], EffectBankError::ConflictingQueue),
        ([conflicting, usual], EffectBankError::ConflictingQueue),
        ([usual, usual], EffectBankError::DuplicateOccasion),
    ] {
        assert_eq!(EffectBank::new(rows), Err(error));
        let saved = toml::to_string(&SavedBank { bank: rows }).unwrap();
        assert_ne!(
            toml::from_str::<SavedBank<EffectBank>>(&saved).err(),
            None,
            "invalid effect bank"
        );
    }
    check_land_bank(usual, touchdown);
}

#[derive(serde::Serialize, Deserialize)]
struct SavedBank<Bank> {
    bank: Bank,
}

fn check_land_bank(usual: EffectBankRow, touchdown: EffectBankRow) {
    let bank = EffectBank::new([touchdown, usual]).unwrap();
    assert_eq!(EffectBank::new([usual, touchdown]), Ok(bank.clone()));
    let saved = toml::to_string(&SavedBank { bank: bank.clone() }).unwrap();
    let decoded: SavedBank<EffectBank> = toml::from_str(&saved).unwrap();
    let restored = &decoded.bank;
    assert_eq!(restored, &bank);
    assert_eq!(
        restored.resolve(EffectOffer::usual(CueId::Land)),
        Ok(OfferRule {
            group: SoundGroup::Action,
            allowance: CueAllowance::One,
        }),
    );
    assert_eq!(
        restored.resolve(EffectOffer::new(CueId::Land, EffectOccasion::Touchdown)),
        Ok(OfferRule {
            group: SoundGroup::Action,
            allowance: CueAllowance::Three,
        }),
    );
}

fn check_bad_saves(id: &str, bank: &EffectBank, saves: &NonEmpty<BadSave>) {
    for bad in saves {
        check_bad_save(id, bank, &bad.sender, bad.refusal);
    }
}

fn check_bad_save(
    id: &str,
    bank: &EffectBank,
    seed: &BTreeMap<SoundGroup, GroupSeed>,
    refusal: EffectRefusal,
) {
    let saved = checkpoint(seed, OfferCurrent::ENABLED);
    assert_eq!(saved.check(bank), Err(refusal), "{id}");
    assert_eq!(
        EffectSender::restore(bank, saved).unwrap_err(),
        refusal,
        "{id}"
    );
}

const fn offer_work(offer: EffectOffer, permission: Option<OfferPermission>) -> EffectWork {
    let Some(allowed) = permission else {
        return EffectWork::Offer(offer);
    };
    EffectWork::SampledOffer {
        offer,
        current: current(allowed),
    }
}

fn work_step(step: &Step, work: &mut Vec<SenderWork>) {
    if matches!(step.hold, Some(Hold::Hold)) {
        work.push(EffectWork::Hold.into());
    }
    if let Some(demo) = step.demo {
        work.push(EffectWork::Demo(demo).into());
    }
    if let Some(explosion) = step.explosion {
        work.push(EffectWork::Explosion(explosion).into());
    }
    match step.cue {
        Some(cue) => {
            let offer = EffectOffer::new(cue, step.occasion.unwrap_or(EffectOccasion::Usual));
            let effect = offer_work(offer, step.permission);
            work.push(effect.into());
        }
        None => {
            assert_eq!(
                step.permission, None,
                "a permission snapshot applies to an offer"
            );
        }
    }
    work.extend(
        step.composed_offers()
            .into_iter()
            .map(EffectWork::Offer)
            .map(SenderWork::from),
    );
    if matches!(step.release, Some(Release::Release)) {
        work.push(EffectWork::Release.into());
    }
    if let Some(group) = step.service {
        work.push(SenderWork::Service {
            group,
            reply: step.reply.unwrap_or(Request::Absent),
        });
    }
}

fn restored(bank: &EffectBank, sender: &EffectSender) -> EffectSender {
    let text = toml::to_string(sender.state()).expect("save complete sender");
    let checkpoint: SenderCheckpoint = toml::from_str(&text).expect("load complete sender");
    assert_eq!(&checkpoint, sender.state());
    EffectSender::restore(bank, checkpoint).expect("admitted saved sender")
}

#[derive(Debug, PartialEq, Eq)]
struct SenderRun {
    checkpoint: SenderCheckpoint,
    reports: Vec<EffectOfferResult>,
}

const fn requested_cue(line: Request) -> Option<CueId> {
    match line {
        Request::Cue(cue) => Some(cue),
        Request::Absent => None,
    }
}

struct SenderPlay {
    sender: EffectSender,
    pending: Vec<SenderWork>,
    reports: Vec<EffectOfferResult>,
    delivered: Vec<Delivered>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Delivered {
    group: SoundGroup,
    cue: CueId,
}

impl SenderPlay {
    fn flush(&mut self, message: &str) {
        self.reports
            .extend(self.sender.apply(&self.pending).expect(message));
        self.pending.clear();
    }

    fn step(&mut self, step: &Step, row: &Work, bank: &EffectBank) {
        if matches!(step.restore, Some(Restore::Restore)) {
            self.flush("work before restore");
            self.sender = restored(bank, &self.sender);
        }
        work_step(step, &mut self.pending);
        if let Some(group) = step.service.filter(|_| row.expect.refusal.is_none()) {
            self.flush("work before service");
            let line = self.sender.state().request_lines[group];
            self.delivered
                .extend(requested_cue(line).map(|cue| Delivered { group, cue }));
        }
    }
}

fn play_sender(id: &str, row: &Work, bank: &EffectBank, before: &SenderCheckpoint) -> SenderRun {
    let mut play = SenderPlay {
        sender: EffectSender::restore(bank, before.clone()).unwrap(),
        pending: Vec::new(),
        reports: Vec::new(),
        delivered: Vec::new(),
    };
    for step in &row.steps {
        play.step(step, row, bank);
    }
    match play.sender.apply(&play.pending) {
        Ok(new) => {
            assert_eq!(row.expect.refusal, None, "{id}");
            play.reports.extend(new);
        }
        Err(refusal) => {
            assert_eq!(Some(refusal), row.expect.refusal, "{id}");
            assert_eq!(play.sender.state(), before, "{id}: rolled back sender");
            assert_eq!(play.reports, [], "{id}: unpublished reports");
        }
    }
    let expected = Vec::from_iter(
        row.expect
            .delivered
            .iter()
            .map(|&(group, cue)| Delivered { group, cue }),
    );
    assert_eq!(play.delivered, expected, "{id}: delivered");
    SenderRun {
        checkpoint: play.sender.into_state(),
        reports: play.reports,
    }
}

const fn empty_song() -> SongState {
    SongState {
        tracks: Vec::new(),
        mix: SongMix {
            master: Loudness(0),
            percussion: 0,
            echo_voices: BTreeSet::new(),
            echo_left: 0,
            echo_right: 0,
            echo_delay: 2,
            feedback: 0,
            filter: 0,
            echo_enabled: EchoWrites::Disabled,
        },
    }
}

fn staged_groups(row: &Work) -> EnumMap<SoundGroup, GroupState> {
    EnumMap::from_array(SoundGroup::IN_TURN_ORDER.map(|group| staged_group(row, group)))
}

fn staged_group(row: &Work, group: SoundGroup) -> GroupState {
    GroupState {
        history: std::iter::repeat_n(
            ReleaseMemory::Inactive,
            if group == SoundGroup::Contact { 2 } else { 1 },
        )
        .collect(),

        handled: Request::Absent,
        staged: row
            .driver_staged
            .get(&group)
            .copied()
            .unwrap_or(Request::Absent),
        reply: Request::Absent,
        playback: Playback::Empty,
    }
}

fn invented_state(
    before: SenderCheckpoint,
    groups: EnumMap<SoundGroup, GroupState>,
) -> sound::State {
    let resident = ResidentMusicReply {
        identity: "invented".into(),
        original_byte: 0,
    };
    sound::State {
        sender: before,
        groups,
        song: empty_song(),
        music_reply: resident.clone(),
        resident_music_reply: resident,
        reservations: BTreeSet::new(),
    }
}

fn play_with_staged(
    id: &str,
    row: &Work,
    bank: &EffectBank,
    before: SenderCheckpoint,
) -> SenderRun {
    let groups = staged_groups(row);
    let state = invented_state(before, groups.clone());
    let content = Content {
        effect_bank: bank.clone(),
        effects: BTreeMap::new(),
        tracks: Vec::new(),
    };
    let admission = Admission {
        timbres: 0,
        echo_delay: 2,
    };
    let mut audio = AudioPlayback::restore(&content, admission, state, None).unwrap();
    let work: Vec<EffectWork> = row
        .steps
        .iter()
        .flat_map(Step::composed_offers)
        .map(EffectWork::Offer)
        .collect();
    let reports = audio
        .play(
            &work,
            FrameCadence {
                effects: EffectCadence::WithoutService(TurnCount::ZERO),
                music: TurnCount::ZERO,
            },
        )
        .unwrap();
    let after = audio.into_state();
    assert_eq!(after.groups, groups, "{id}: audio driver is unchanged");
    SenderRun {
        checkpoint: after.sender,
        reports: reports.offers,
    }
}

fn check_step_shapes(id: &str, row: &Work) {
    for step in &row.steps {
        assert_eq!(step.cue.filter(|_| step.producer.is_some()), None, "{id}");
        assert_eq!(step.occasion.filter(|_| step.cue.is_none()), None, "{id}");
        assert_eq!(step.reply.filter(|_| step.service.is_none()), None, "{id}");
    }
}

fn check_after(id: &str, row: &Work, after: &SenderCheckpoint) {
    let expected_checkpoint = checkpoint(
        &row.expect.after,
        current(
            row.expect
                .after_permission
                .or(row.before_permission)
                .unwrap_or(OfferPermission::Enabled),
        ),
    );
    assert_eq!(
        after.senders, expected_checkpoint.senders,
        "{id}: queues and progress"
    );
    assert_eq!(
        after.request_lines, expected_checkpoint.request_lines,
        "{id}: lines"
    );
    assert_eq!(
        after.current, expected_checkpoint.current,
        "{id}: carried permission"
    );
}

fn check_work(id: &str, row: &Work, bank: &EffectBank) {
    check_step_shapes(id, row);
    let before = checkpoint(
        &row.before,
        current(row.before_permission.unwrap_or(OfferPermission::Enabled)),
    );
    let run = play_sender(id, row, bank, &before);
    if !row.driver_staged.is_empty() {
        assert_eq!(
            play_with_staged(id, row, bank, before),
            run,
            "{id}: staged sender"
        );
    }
    let SenderRun {
        checkpoint: after,
        reports,
    } = run;
    let expected: Vec<EffectOfferResult> =
        row.expect.reports.iter().map(ReportRow::report).collect();
    assert_eq!(reports, expected, "{id}: offer reports");
    check_after(id, row, &after);
    if matches!(id, "C-permissions" | "C-waiting-count") {
        let mut sender = EffectSender::restore(bank, after).unwrap();
        let following = sender.offer(EffectOffer::usual(CueId::Door)).unwrap();
        assert_eq!(following.permission, OfferPermission::Enabled);
        assert_eq!(following.result, EffectDisposition::Joined);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupSeed {
    progress: Option<SenderProgress>,
    #[serde(default)]
    queue: CueQueue,
    line: Option<Request>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ServiceStep {
    opportunity: EffectService,
    #[serde(default)]
    held_replies: BTreeMap<SoundGroup, Request>,
    restore: Option<Restore>,
    after: BTreeMap<SoundGroup, GroupSeed>,
    writes: BTreeMap<SoundGroup, Request>,
}

fn check_services(id: &str, row: &Delivery, bank: &EffectBank) {
    let saved = checkpoint(&row.sender, OfferCurrent::ENABLED);
    assert_eq!(saved.check(bank), Ok(()), "{id}");
    let first = EffectSender::restore(bank, saved).unwrap();
    let run = ServiceRun {
        id: id.to_owned(),
        bank: bank.clone(),
    };
    let _ = row
        .service
        .iter()
        .enumerate()
        .fold(first, |sender, (cut, step)| run.served(sender, cut, step));
}

struct ServiceRun {
    id: String,
    bank: EffectBank,
}

impl ServiceRun {
    fn served(&self, before: EffectSender, cut: usize, step: &ServiceStep) -> EffectSender {
        let id = &self.id;
        let mut sender = if matches!(step.restore, Some(Restore::Restore)) {
            restored(&self.bank, &before)
        } else {
            before
        };
        assert_eq!(
            step.held_replies
                .first_key_value()
                .filter(|_| step.opportunity != EffectService::Held),
            None,
            "{id} cut {cut}: replies ignored by a hold"
        );
        let writes = sender.service(step.opportunity).unwrap();
        assert_eq!(
            writes,
            EnumMap::from_fn(|group| step.writes.get(&group).copied()),
            "{id} cut {cut}: writes"
        );
        assert_eq!(
            sender.state(),
            &checkpoint(&step.after, OfferCurrent::ENABLED),
            "{id} cut {cut}: retained state"
        );
        sender
    }
}

#[test]
fn every_vector_runs_through_the_selected_sound_work() {
    let raw = vector_file::read("audio-sender").unwrap();
    let offer_bank::BankVectors { banks, vectors } = offer_bank::banks::<Vector>(&raw);
    let seen = BTreeSet::from_iter(vectors.iter().map(|row| &row.id));
    assert_eq!(
        seen.len(),
        vectors.iter().count(),
        "duplicate sound vector id"
    );
    for row in &vectors {
        assert_eq!(row.source, "constructed");
        assert_eq!(
            row.entries.iter().find(|entry| entry.is_empty()),
            None,
            "every entry is named"
        );
        let bank = bank_for(row, &banks);
        match &row.run {
            Run::Work(work) => check_work(&row.id, work, &bank),
            Run::Delivery(delivery) => check_services(&row.id, delivery, &bank),
            Run::RejectBank(contents) => {
                check_bad_contents(&row.id, banks.get(&row.bank).expect("known bank"), contents);
            }
            Run::RejectSave(saves) => check_bad_saves(&row.id, &bank, saves),
        }
    }
    assert_eq!(seen.len(), 35);
    let kinds: HashSet<std::mem::Discriminant<Run>> = vectors
        .iter()
        .map(|row| std::mem::discriminant(&row.run))
        .collect();
    assert_eq!(
        kinds.len(),
        4,
        "work, delivery, bank refusal and save refusal"
    );
}

#[test]
fn unknown_sound_vector_keys_are_rejected() {
    let raw = vector_file::read("audio-sender").unwrap();
    for altered in [
        format!("unexpected = true\n{raw}"),
        raw.replacen(
            "name = \"opening\"",
            "name = \"opening\"\nunexpected = true",
            1,
        ),
        raw.replacen(
            "id = \"C-resolve\"",
            "id = \"C-resolve\"\nunexpected = true",
            1,
        ),
        raw.replacen("cue = \"Beam\" }", "cue = \"Beam\", unexpected = true }", 1),
        raw.replacen("contact_step = 4", "contact_step = 4, unexpected = true", 1),
        raw.replacen(
            "equipped = \"SpaceJump\"",
            "equipped = \"SpaceJump\", unexpected = true",
            1,
        ),
    ] {
        let error = offer_bank::decode::<Vector>(&altered)
            .err()
            .expect("unknown key");
        assert_ne!(
            error.to_string().find("unknown field `unexpected`"),
            None,
            "{error}"
        );
    }
}

const SINGLE_SERVICE: &str = r#"
sender = {}
[[service]]
opportunity = "Withheld"
after = {}
writes = {}
"#;

#[test]
fn decodes_and_runs_one_service_with_no_writes() {
    let row = toml::from_str(SINGLE_SERVICE).unwrap();
    check_services("single service", &row, &offer_bank::opening_bank());
}

#[test]
#[should_panic(expected = "single service cut 0: writes")]
fn wrong_service_expectation_fails_at_its_cut() {
    let raw = SINGLE_SERVICE.replace("writes = {}", r#"writes = { Action = "Absent" }"#);
    let row = toml::from_str(&raw).unwrap();
    check_services("single service", &row, &offer_bank::opening_bank());
}

#[test]
fn service_fixture_requires_a_paired_step_and_typed_values() {
    let (start, _) = SINGLE_SERVICE.split_once("[[service]]").unwrap();
    let (without_writes, _) = SINGLE_SERVICE.split_once("writes =").unwrap();
    for (raw, expected_error) in [
        (
            format!("{start}service = []"),
            "expected at least one entry",
        ),
        (without_writes.to_owned(), "missing field `writes`"),
        (
            SINGLE_SERVICE.replace("opportunity = \"Withheld\"\n", ""),
            "missing field `opportunity`",
        ),
        (
            SINGLE_SERVICE.replace(
                "sender = {}",
                "sender = { Action = { progress = { ResetDelay = 0 } } }",
            ),
            "a nonzero u8",
        ),
        (
            SINGLE_SERVICE.replace(
                "sender = {}",
                r#"sender = { Action = { queue = ["PlainSpin*5"] } }"#,
            ),
            "unknown variant",
        ),
    ] {
        let error = toml::from_str::<Delivery>(&raw).err().unwrap();
        assert_ne!(error.to_string().find(expected_error), None, "{error}");
    }
}

#[test]
fn work_fixture_requires_a_transaction_and_expected_reports() {
    for (raw, expected_error) in [
        (
            "steps = []\nexpect = { reports = [] }",
            "expected at least one entry",
        ),
        ("steps = [{ hold = \"Hold\" }]", "missing field `expect`"),
        (
            "steps = [{ hold = \"Hold\" }]\nexpect = {}",
            "missing field `reports`",
        ),
    ] {
        let error = toml::from_str::<Work>(raw).err().unwrap();
        assert_ne!(error.to_string().find(expected_error), None, "{error}");
    }
}
