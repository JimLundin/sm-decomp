#![cfg(test)]

#[expect(
    dead_code,
    reason = "The transport targets also use the opening bank helpers"
)]
mod offer_bank;

use enum_map::EnumMap;
use offer_bank::BankRow;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde::de::value::{Error as NameError, StrDeserializer};
use sound::frame::{AudioPlayback, EffectCadence, FrameCadence, TurnCount};
use sound::{
    Admission, Content, CueAllowance, CueId, DemoPlayback, EchoWrites, EffectBank, EffectBankError,
    EffectBankRow, EffectDisposition, EffectOccasion, EffectOffer, EffectOfferResult,
    EffectRefusal, EffectSender, EffectService, EffectWork, ExplosionSuppression, GroupState,
    Loudness, OfferCurrent, OfferPermission, Playback, ReleaseMemory, Request, ResidentMusicReply,
    SenderCheckpoint, SenderProgress, SenderWork, SongMix, SongState, SoundGroup, Sounds,
    SoundsWaiting,
};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU8;

type Queues = BTreeMap<SoundGroup, Vec<String>>;
type CuesByGroup = BTreeMap<SoundGroup, CueId>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    entries: Vec<String>,
    bank: String,
    #[serde(default)]
    before: Queues,
    #[serde(default)]
    before_progress: CuesByGroup,
    #[serde(default)]
    before_lines: CuesByGroup,
    before_permission: Option<OfferPermission>,
    #[serde(default)]
    after: Queues,
    #[serde(default)]
    after_progress: CuesByGroup,
    #[serde(default)]
    after_lines: CuesByGroup,
    after_permission: Option<OfferPermission>,
    #[serde(default)]
    driver_staged: CuesByGroup,
    #[serde(default)]
    steps: Vec<Step>,
    #[serde(default)]
    reports: Vec<ReportRow>,
    #[serde(default)]
    delivered: Vec<(SoundGroup, CueId)>,
    rules: Option<Rules>,
    refusal: Option<EffectRefusal>,
    #[serde(default)]
    bad_contents: Vec<BadContent>,
    #[serde(default)]
    bad_saves: Vec<BadSave>,
    boost: Option<BoostOutput>,
    #[serde(default)]
    sender: SenderSeed,
    #[serde(default)]
    service: Vec<ServiceStep>,
    restore_refusal: Option<EffectRefusal>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    rows: Vec<BankRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BadContent {
    duplicate: BankRow,
    refusal: EffectBankError,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BadSave {
    #[serde(default)]
    queue: Queues,
    #[serde(default)]
    progress: CuesByGroup,
    #[serde(default)]
    lines: CuesByGroup,
    refusal: EffectRefusal,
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
    reply: Option<CueId>,
    restore: Option<Restore>,
    boost_at_lap_end: Option<BoostInput>,
    restart_figure: Option<RestartInput>,
    offers: Option<Vec<ComposedOffer>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ComposedOffer {
    cue: CueId,
    occasion: EffectOccasion,
}

impl Step {
    fn composed_offers(&self) -> impl Iterator<Item = EffectOffer> + '_ {
        let offers = match (
            self.boost_at_lap_end.is_some(),
            self.restart_figure.is_some(),
            &self.offers,
        ) {
            (true, false, Some(offers)) | (false, true, Some(offers)) => {
                assert_eq!(
                    self.cue, None,
                    "a composed step gives all its cues in offers"
                );
                offers.as_slice()
            }
            (true, false, None) | (false, true, None) => panic!("a composed step requires offers"),
            (false, false, Some(_)) => panic!("only a composed step supplies an offers list"),
            (true, true, _) => panic!("a composed step has one producer opportunity"),
            (false, false, None) => &[],
        };
        offers
            .iter()
            .map(|offer| EffectOffer::new(offer.cue, offer.occasion))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoostInput {
    #[serde(rename = "stage")]
    _stage: IgnoredAny,
    #[serde(rename = "laps_left")]
    _laps_left: IgnoredAny,
    #[serde(rename = "step")]
    _step: Option<IgnoredAny>,
    #[serde(rename = "hold")]
    _hold: Option<IgnoredAny>,
    #[serde(rename = "contact_step")]
    _contact_step: Option<u8>,
    #[serde(rename = "clip")]
    _clip: Option<Vec<IgnoredAny>>,
    #[serde(rename = "contacts")]
    _contacts: Option<Vec<u8>>,
    #[serde(rename = "first_holds")]
    _first_holds: IgnoredAny,
    #[serde(rename = "laps")]
    _laps: IgnoredAny,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoostOutput {
    #[serde(rename = "stage")]
    _stage: IgnoredAny,
    #[serde(rename = "first_hold")]
    _first_hold: IgnoredAny,
    #[serde(rename = "laps_left")]
    _laps_left: IgnoredAny,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestartInput {
    #[serde(rename = "action")]
    _action: IgnoredAny,
    #[serde(rename = "sprite")]
    _sprite: IgnoredAny,
    #[serde(rename = "step")]
    _step: IgnoredAny,
    #[serde(rename = "equipped")]
    _equipped: IgnoredAny,
    #[serde(rename = "sections")]
    _sections: IgnoredAny,
}

#[derive(Deserialize)]
struct ReportRow(
    CueId,
    EffectOccasion,
    SoundGroup,
    u8,
    SoundsWaiting,
    OfferPermission,
    EffectDisposition,
);

impl ReportRow {
    fn report(&self) -> EffectOfferResult {
        let Self(cue, occasion, queue, allowance, waiting, permission, result) = *self;
        EffectOfferResult {
            cue,
            occasion,
            queue,
            allowance: CueAllowance::from_count(allowance).unwrap(),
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

fn queue_cues(row: &[String]) -> impl Iterator<Item = CueId> + '_ {
    row.iter().flat_map(|names| queue_run(names))
}

fn queue_run(names: &str) -> impl Iterator<Item = CueId> {
    let (name, count) = match names.split_once('*') {
        Some((name, count)) => (name, count.parse().expect("cue count")),
        None => (names, 1),
    };
    let cue = CueId::deserialize(StrDeserializer::<NameError>::new(name)).expect(name);
    std::iter::repeat_n(cue, count)
}

const fn request(cue: Option<CueId>) -> Request {
    let Some(cue) = cue else {
        return Request::Absent;
    };
    Request::Cue(cue)
}

fn checkpoint(
    queues: &Queues,
    progress: &CuesByGroup,
    lines: &CuesByGroup,
    current: OfferCurrent,
) -> SenderCheckpoint {
    let mut checkpoint = SenderCheckpoint::new(current);
    for (&group, queue) in queues {
        checkpoint.senders[group].queue = queue_cues(queue)
            .collect::<std::collections::VecDeque<_>>()
            .try_into()
            .unwrap();
    }
    for (&group, &cue) in progress {
        checkpoint.senders[group].progress = SenderProgress::AwaitCue(cue);
    }
    for (&group, &cue) in lines {
        checkpoint.request_lines[group] = Request::Cue(cue);
    }
    checkpoint
}

fn bank_for(row: &Vector, fixtures: &BTreeMap<String, Vec<EffectBankRow>>) -> EffectBank {
    let mut rows = fixtures.get(&row.bank).expect("known bank").clone();
    for bad in &row.bad_contents {
        let malformed = rows
            .iter()
            .copied()
            .chain([EffectBankRow::from(&bad.duplicate)]);
        assert_eq!(EffectBank::new(malformed), Err(bad.refusal), "{}", row.id);
    }
    if let Some(rules) = &row.rules {
        for replacement in rules.rows.iter().map(EffectBankRow::from) {
            let chosen = rows
                .iter_mut()
                .find(|row| row.cue == replacement.cue && row.occasion == replacement.occasion)
                .expect("replacement names an existing row");
            *chosen = replacement;
        }
    }
    EffectBank::new(rows).expect("admitted bank")
}

fn check_bad_saves(row: &Vector, bank: &EffectBank) {
    for bad in &row.bad_saves {
        let saved = checkpoint(&bad.queue, &bad.progress, &bad.lines, OfferCurrent::ENABLED);
        assert_eq!(saved.check(bank), Err(bad.refusal), "{}", row.id);
        assert_eq!(
            EffectSender::restore(bank, saved).unwrap_err(),
            bad.refusal,
            "{}",
            row.id
        );
    }
}

const fn offer_work(offer: EffectOffer, permission: Option<OfferPermission>) -> EffectWork {
    let Some(permission) = permission else {
        return EffectWork::Offer(offer);
    };
    EffectWork::SampledOffer {
        offer,
        current: current(permission),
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
    if let Some(cue) = step.cue {
        let offer = EffectOffer::new(cue, step.occasion.unwrap_or(EffectOccasion::Usual));
        let effect = offer_work(offer, step.permission);
        work.push(effect.into());
    } else {
        assert_eq!(
            step.permission, None,
            "a permission snapshot applies to an offer"
        );
    }
    work.extend(
        step.composed_offers()
            .map(EffectWork::Offer)
            .map(SenderWork::from),
    );
    if matches!(step.release, Some(Release::Release)) {
        work.push(EffectWork::Release.into());
    }
    if let Some(group) = step.service {
        work.push(SenderWork::Service {
            group,
            reply: request(step.reply),
        });
    }
}

fn restored(bank: &EffectBank, sender: &EffectSender) -> EffectSender {
    let text = toml::to_string(sender.state()).expect("save complete sender");
    let checkpoint: SenderCheckpoint = toml::from_str(&text).expect("load complete sender");
    assert_eq!(&checkpoint, sender.state());
    EffectSender::restore(bank, checkpoint).expect("admitted saved sender")
}

fn play_sender(
    row: &Vector,
    bank: &EffectBank,
    before: &SenderCheckpoint,
) -> (SenderCheckpoint, Vec<EffectOfferResult>) {
    let mut sender = EffectSender::restore(bank, before.clone()).unwrap();
    let mut pending = Vec::new();
    let mut reports = Vec::new();
    let mut delivered = Vec::new();
    for step in &row.steps {
        if matches!(step.restore, Some(Restore::Restore)) {
            reports.extend(sender.apply(&pending).expect("work before restore"));
            pending.clear();
            sender = restored(bank, &sender);
        }
        work_step(step, &mut pending);
        if row.refusal.is_some() {
            continue;
        }
        let Some(group) = step.service else {
            continue;
        };
        reports.extend(sender.apply(&pending).expect("work before service"));
        pending.clear();
        if let Request::Cue(cue) = sender.state().request_lines[group] {
            delivered.push((group, cue));
        }
    }
    match sender.apply(&pending) {
        Ok(new) => {
            assert_eq!(row.refusal, None, "{}", row.id);
            reports.extend(new);
        }
        Err(refusal) => {
            assert_eq!(Some(refusal), row.refusal, "{}", row.id);
            assert_eq!(sender.state(), before, "{}: rolled back sender", row.id);
            assert_eq!(reports, [], "{}: unpublished reports", row.id);
        }
    }
    assert_eq!(delivered, row.delivered, "{}: delivered", row.id);
    (sender.into_state(), reports)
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

fn play_with_staged(
    row: &Vector,
    bank: &EffectBank,
    before: SenderCheckpoint,
) -> (SenderCheckpoint, Vec<EffectOfferResult>) {
    let groups = EnumMap::from_fn(|group| GroupState {
        history: vec![ReleaseMemory::Inactive; if group == SoundGroup::Contact { 2 } else { 1 }],
        handled: Request::Absent,
        staged: request(row.driver_staged.get(&group).copied()),
        reply: Request::Absent,
        playback: Playback::Empty,
    });
    let resident = ResidentMusicReply {
        identity: "invented".into(),
        original_byte: 0,
    };
    let state = sound::State {
        sender: before,
        groups: groups.clone(),
        song: empty_song(),
        music_reply: resident.clone(),
        resident_music_reply: resident,
        reservations: BTreeSet::new(),
    };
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
    let work: Vec<_> = row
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
    assert_eq!(
        after.groups, groups,
        "{}: audio driver is unchanged",
        row.id
    );
    (after.sender, reports.offers)
}

fn check_work(row: &Vector, bank: &EffectBank) {
    let before = checkpoint(
        &row.before,
        &row.before_progress,
        &row.before_lines,
        current(row.before_permission.unwrap_or(OfferPermission::Enabled)),
    );
    let (after, reports) = if row.driver_staged.is_empty() {
        play_sender(row, bank, &before)
    } else {
        let (sender, reports) = play_sender(row, bank, &before);
        assert_eq!(
            play_with_staged(row, bank, before),
            (sender.clone(), reports.clone())
        );
        (sender, reports)
    };
    let expected: Vec<_> = row.reports.iter().map(ReportRow::report).collect();
    assert_eq!(reports, expected, "{}: offer reports", row.id);
    check_after(row, &after);
    if matches!(row.id.as_str(), "C-permissions" | "C-waiting-count") {
        let mut sender = EffectSender::restore(bank, after).unwrap();
        let following = sender.offer(EffectOffer::usual(CueId::Door)).unwrap();
        assert_eq!(following.permission, OfferPermission::Enabled);
        assert_eq!(following.result, EffectDisposition::Joined);
    }
}

fn check_after(row: &Vector, actual: &SenderCheckpoint) {
    let expected = checkpoint(
        &row.after,
        &row.after_progress,
        &row.after_lines,
        current(
            row.after_permission
                .or(row.before_permission)
                .unwrap_or(OfferPermission::Enabled),
        ),
    );
    let id = &row.id;
    assert_eq!(
        actual.senders, expected.senders,
        "{id}: queues and progress"
    );
    assert_eq!(actual.request_lines, expected.request_lines, "{id}: lines");
    assert_eq!(actual.current, expected.current, "{id}: carried permission");
}

type SenderSeed = BTreeMap<SoundGroup, GroupSeed>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupSeed {
    phase: Option<Phase>,
    cue: Option<CueId>,
    left: Option<NonZeroU8>,
    #[serde(default)]
    queue: Vec<String>,
    line: Option<CueId>,
}

#[derive(Deserialize)]
enum Phase {
    AwaitCue,
    AwaitInterruptedClear,
    ClearDelay,
    AwaitClear,
    ResetDelay,
}

impl GroupSeed {
    fn progress(&self) -> SenderProgress {
        match (self.phase.as_ref(), self.cue, self.left) {
            (None, None, None) => SenderProgress::Ready,
            (Some(Phase::AwaitCue), Some(cue), None) => SenderProgress::AwaitCue(cue),
            (Some(Phase::AwaitInterruptedClear), None, None) => {
                SenderProgress::AwaitInterruptedClear
            }
            (Some(Phase::ClearDelay), None, Some(left)) => SenderProgress::ClearDelay(left),
            (Some(Phase::AwaitClear), None, None) => SenderProgress::AwaitClear,
            (Some(Phase::ResetDelay), None, Some(left)) => SenderProgress::ResetDelay(left),
            _ => panic!("incompatible progress fields in a service vector"),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ServiceStep {
    opportunity: Opportunity,
    #[serde(default)]
    replies: CuesByGroup,
    restore: Option<Restore>,
    after: SenderSeed,
    writes: [String; 3],
}

#[derive(Clone, Copy, Deserialize)]
enum Opportunity {
    Ordinary,
    Held,
    Withheld,
}

fn service_state(seed: &SenderSeed) -> SenderCheckpoint {
    let mut state = SenderCheckpoint::new(OfferCurrent::ENABLED);
    for (&group, snapshot) in seed {
        state.senders[group].progress = snapshot.progress();
        state.senders[group].queue = queue_cues(&snapshot.queue)
            .collect::<std::collections::VecDeque<_>>()
            .try_into()
            .unwrap();
        state.request_lines[group] = request(snapshot.line);
    }
    state
}

fn written_request(name: &str) -> Option<Request> {
    match name {
        "NoWrite" => None,
        "Absent" => Some(Request::Absent),
        cue => Some(Request::Cue(
            CueId::deserialize(StrDeserializer::<NameError>::new(cue)).expect(cue),
        )),
    }
}

fn check_services(row: &Vector, bank: &EffectBank) {
    let saved = service_state(&row.sender);
    assert_eq!(saved.check(bank).err(), row.restore_refusal, "{}", row.id);
    let admitted = EffectSender::restore(bank, saved);
    if let Some(refusal) = row.restore_refusal {
        assert_eq!(admitted.unwrap_err(), refusal, "{}", row.id);
        return;
    }
    let mut sender = admitted.unwrap();
    for (cut, step) in row.service.iter().enumerate() {
        if matches!(step.restore, Some(Restore::Restore)) {
            sender = restored(bank, &sender);
        }
        let service = match step.opportunity {
            Opportunity::Held => EffectService::Held,
            Opportunity::Withheld => EffectService::Withheld,
            Opportunity::Ordinary => EffectService::Ordinary(EnumMap::from_fn(|group| {
                request(step.replies.get(&group).copied())
            })),
        };
        let writes = sender.service(service).unwrap();
        assert_eq!(
            SoundGroup::IN_TURN_ORDER.map(|group| writes[group]),
            step.writes.each_ref().map(|name| written_request(name)),
            "{} cut {cut}",
            row.id
        );
        assert_eq!(
            sender.state(),
            &service_state(&step.after),
            "{} cut {cut}",
            row.id
        );
    }
}

#[test]
fn every_vector_runs_through_the_selected_sound_work() {
    let raw = vector_file::read("audio-sender").unwrap();
    let (banks, vectors) = offer_bank::banks::<Vector>(&raw);
    let mut seen = BTreeSet::new();
    for row in &vectors {
        assert!(seen.insert(&row.id), "duplicate sound vector id");
        assert_eq!(row.source, "constructed");
        assert_ne!(row.entries, Vec::<String>::new());
        assert_eq!(
            row.boost.is_some(),
            row.steps.iter().any(|step| step.boost_at_lap_end.is_some())
        );
        for step in &row.steps {
            assert!(step.occasion.is_none() || step.cue.is_some());
            assert!(step.reply.is_none() || step.service.is_some());
        }
        let bank = bank_for(row, &banks);
        check_bad_saves(row, &bank);
        if row.sender.is_empty() {
            check_work(row, &bank);
        } else {
            check_services(row, &bank);
        }
    }
    assert_eq!(seen.len(), 35);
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
        assert!(
            error.to_string().contains("unknown field `unexpected`"),
            "{error}"
        );
    }
}
