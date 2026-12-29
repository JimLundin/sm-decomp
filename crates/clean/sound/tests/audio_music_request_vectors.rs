#![cfg(test)]

use std::borrow::Cow;
use std::collections::VecDeque;

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sound::{
    ActiveMusicChange, DemoPlayback, MusicAdmission, MusicBank, MusicBankRow, MusicChange,
    MusicCheckpointError, MusicEffectHold, MusicEffects, MusicHeard, MusicOfferResult, MusicPasses,
    MusicPassesLeft, MusicPlace, MusicQueueSize, MusicReply, MusicRequest, MusicRequestCheckpoint,
    MusicRequestState, MusicSelection, MusicSet, MusicTrack, MusicTrackSelection, MusicWaiting,
    WaitingMusicChange,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Evidence {
    Constructed,
    Recorded,
}

#[derive(Deserialize)]
enum PowerOn {
    PowerOn,
}

#[derive(Clone, Copy, Deserialize)]
enum Loading {
    LoadingSet,
}

#[derive(Deserialize)]
enum Restore {
    Restore,
}

#[derive(Deserialize)]
enum TrackLabelVisibility {
    Unlabelled,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: Evidence,
    entries: Vec<String>,
    before: Option<StateRow>,
    after: Option<StateRow>,
    refused: Option<String>,
    power_on: Option<PowerOn>,
    passes: Option<usize>,
    #[serde(default)]
    asks: Vec<Ask>,
    #[serde(default)]
    no_service: Vec<usize>,
    #[serde(default)]
    no_effect_step: Vec<usize>,
    #[serde(default)]
    changes: Vec<Change>,
    #[serde(default)]
    waiting: Vec<[usize; 2]>,
    #[serde(default)]
    held: Vec<[usize; 2]>,
    #[serde(default)]
    dispositions: Vec<MusicOfferResult>,
    #[serde(default)]
    cut: Vec<Cut>,
    bank: Option<Vec<BankRow>>,
    bank_refused: Option<String>,
    offer: Option<OfferProbe>,
    offer_refused: Option<String>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct StateRow {
    waiting: VecDeque<WaitingMusicChange>,
    #[serde(default)]
    left_behind: u8,
    active: Option<ActiveRow>,
    set: Option<MusicSet>,
    track: Option<MusicTrackSelection>,
    hold: MusicEffectHold,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ActiveRow {
    change: Option<MusicSelection>,
    remaining: Option<MusicPassesLeft>,
    loading: Option<Loading>,
}

enum ActiveRowFault {
    MissingChange,
    InvalidProgress,
}

impl ActiveRowFault {
    fn into_text(self) -> String {
        match self {
            Self::MissingChange => "CountdownWithoutChange".to_owned(),
            Self::InvalidProgress => "InvalidActiveProgress".to_owned(),
        }
    }
}

impl ActiveRow {
    fn checkpoint(self) -> Result<ActiveMusicChange, ActiveRowFault> {
        match (self.change, self.remaining, self.loading) {
            (Some(change), Some(remaining), None) => {
                Ok(ActiveMusicChange::Counting { change, remaining })
            }
            (None, None, Some(Loading::LoadingSet)) => Ok(ActiveMusicChange::LoadingSet),
            (None, Some(_), None) => Err(ActiveRowFault::MissingChange),
            _ => Err(ActiveRowFault::InvalidProgress),
        }
    }
}

impl StateRow {
    fn checkpoint(&self) -> Result<MusicRequestCheckpoint, String> {
        Ok(MusicRequestCheckpoint {
            waiting: self.waiting.clone(),
            left_behind: MusicQueueSize::new(self.left_behind).ok_or("Capacity")?,
            active: self
                .active
                .clone()
                .map(ActiveRow::checkpoint)
                .transpose()
                .map_err(ActiveRowFault::into_text)?,
            set: self.set.clone(),
            track: heard(self.track.as_ref()),
            hold: self.hold,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BankRow {
    set: Option<MusicSet>,
    track: Option<MusicTrack>,
    shared: Option<MusicTrack>,
    place: Option<u16>,
}

enum BankRowFault {
    PlaceOutsideRange,
    InvalidRow,
}

impl BankRowFault {
    fn into_text(self) -> String {
        match self {
            Self::PlaceOutsideRange => "PlaceOutsideRange".to_owned(),
            Self::InvalidRow => "InvalidBankRow".to_owned(),
        }
    }
}

impl BankRow {
    fn music_row(&self) -> Result<MusicBankRow, BankRowFault> {
        match (&self.set, &self.track, &self.shared, self.place) {
            (Some(set), track, None, Some(place)) => Ok(MusicBankRow::Local {
                set: set.clone(),
                track: track.clone(),
                place: MusicPlace::new(place).ok_or(BankRowFault::PlaceOutsideRange)?,
            }),
            (None, None, Some(shared), None) => Ok(MusicBankRow::Shared(shared.clone())),
            _ => Err(BankRowFault::InvalidRow),
        }
    }
}

fn bank(rows: Option<&Vec<BankRow>>) -> Result<MusicBank, String> {
    let sets = ["alpha", "beta", "gamma"]
        .into_iter()
        .map(|name| MusicSet::new(Cow::Borrowed(name)))
        .collect();
    let bank_rows = match rows {
        Some(provided) => provided
            .iter()
            .map(BankRow::music_row)
            .collect::<Result<Vec<MusicBankRow>, BankRowFault>>()
            .map_err(BankRowFault::into_text)?,
        None => ["one", "two", "three", "four"]
            .map(|name| MusicBankRow::Shared(MusicTrack::new(Cow::Borrowed(name))))
            .to_vec(),
    };
    MusicBank::new(sets, bank_rows).map_err(|why| format!("{why:?}"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ask {
    pass: usize,
    requests: Vec<MusicRequest>,
    demo: Option<DemoPlayback>,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    pass: usize,
    change: MusicSelection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Opportunity {
    Service,
    SetLoaded,
    Work,
    Effects,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    opportunities: Vec<Opportunity>,
    requested: Option<Vec<Opportunity>>,
    restore: Option<Restore>,
    selection: Option<MusicSelection>,
    set_loading: Option<Loading>,
    reply: ReplyRow,
    hold: MusicEffectHold,
    track_label: Option<MusicTrack>,
    track_label_visibility: Option<TrackLabelVisibility>,
    during_work: Option<ReplyRow>,
    #[serde(default)]
    offers: Vec<MusicRequest>,
    work: Option<Vec<Work>>,
    #[serde(default)]
    dispositions: Vec<MusicOfferResult>,
    effects: Option<MusicEffects>,
    effect_results: Option<Vec<MusicEffects>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Work {
    during_work: Option<ReplyRow>,
    #[serde(default)]
    offers: Vec<MusicRequest>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplyRow {
    waiting: MusicWaiting,
    set: Option<MusicSet>,
    track: Option<MusicTrackSelection>,
}

impl From<&ReplyRow> for MusicReply {
    fn from(row: &ReplyRow) -> Self {
        Self {
            waiting: row.waiting,
            set: row.set.clone(),
            track: heard(row.track.as_ref()),
        }
    }
}

fn heard(track: Option<&MusicTrackSelection>) -> MusicHeard {
    match track {
        Some(selected) => MusicHeard::Track(selected.clone()),
        None => MusicHeard::Silence,
    }
}

fn round_trip<T: Serialize + DeserializeOwned>(value: &T) -> T {
    let saved = toml::to_string(value).expect("the checkpoint serializes");
    toml::from_str(&saved).expect("the checkpoint deserializes")
}

fn offers(
    music: &mut MusicRequestState,
    bank: &MusicBank,
    requests: &[MusicRequest],
    demo: DemoPlayback,
) -> Vec<MusicOfferResult> {
    requests
        .iter()
        .cloned()
        .map(|offer| bank.offer(music, offer, demo).expect("known music"))
        .collect()
}

fn ranges(passes: &[usize]) -> Vec<[usize; 2]> {
    passes
        .iter()
        .fold(Vec::new(), |joined, &pass| joined_pass(joined, pass))
}

fn joined_pass(joined: Vec<[usize; 2]>, pass: usize) -> Vec<[usize; 2]> {
    match joined.split_last() {
        Some((&[start, end], before)) if end.checked_add(1) == Some(pass) => {
            before.iter().copied().chain([[start, pass]]).collect()
        }
        _ => joined.into_iter().chain([[pass, pass]]).collect(),
    }
}

fn check_scheduled_passes(vector: &Vector, passes: usize) {
    let named = vector
        .asks
        .iter()
        .map(|ask| &ask.pass)
        .chain(&vector.no_service)
        .chain(&vector.no_effect_step);
    assert_eq!(
        named.into_iter().find(|&&pass| pass >= passes),
        None,
        "{}: scheduled pass range",
        vector.id
    );
}

fn run_passes(
    vector: &Vector,
    mut music: MusicRequestState,
    bank: &MusicBank,
) -> MusicRequestState {
    let passes = vector.passes.unwrap_or(1);
    check_scheduled_passes(vector, passes);
    let mut observed = PassObservations::default();
    for pass in 0..passes {
        if !vector.no_service.contains(&pass) {
            observed
                .changes
                .extend(music.service().map(|change| Change { pass, change }));
        }
        if music.set_loading().is_some() {
            music
                .complete_set_load()
                .expect("completion of the same service");
        }
        for ask in vector.asks.iter().filter(|ask| ask.pass == pass) {
            observed.dispositions.extend(offers(
                &mut music,
                bank,
                &ask.requests,
                ask.demo.unwrap_or(DemoPlayback::Inactive),
            ));
        }
        if music.reply().waiting.is_waiting() {
            observed.waiting.push(pass);
        }
        if !vector.no_effect_step.contains(&pass) && music.effect_step() == MusicEffects::Held {
            observed.held.push(pass);
        }
    }
    observed.check(vector);
    music
}

impl PassObservations {
    fn check(&self, vector: &Vector) {
        assert_eq!(self.changes, vector.changes, "{}: selections", vector.id);
        assert_eq!(
            self.dispositions, vector.dispositions,
            "{}: offers",
            vector.id
        );
        assert_eq!(
            ranges(&self.waiting),
            vector.waiting,
            "{}: pending passes",
            vector.id
        );
        assert_eq!(
            ranges(&self.held),
            vector.held,
            "{}: held effect steps",
            vector.id
        );
    }
}

#[derive(Default)]
struct PassObservations {
    held: Vec<usize>,
    waiting: Vec<usize>,
    dispositions: Vec<MusicOfferResult>,
    changes: Vec<Change>,
}

#[derive(Default)]
struct CutResult {
    admitted: Vec<Opportunity>,
    selections: Vec<MusicSelection>,
    dispositions: Vec<MusicOfferResult>,
    effects: Vec<MusicEffects>,
}

impl CutResult {
    fn check(&self, cut: &Cut, at: &str) {
        assert_eq!(
            self.admitted, cut.opportunities,
            "{at}: admitted opportunities"
        );
        assert_eq!(self.selections, cut.selection.as_slice(), "{at}: selection");
        assert_eq!(self.dispositions, cut.dispositions, "{at}: offers");
        let expected = match cut.effect_results.as_deref() {
            Some(results) => results,
            None => cut.effects.as_slice(),
        };
        assert_eq!(self.effects, expected, "{at}: effect steps");
    }
}

fn assert_sample(sample: Option<&MusicReply>, expected: Option<&ReplyRow>, at: &str) {
    if let Some(wanted) = expected {
        assert_eq!(sample, Some(&MusicReply::from(wanted)), "{at}: work sample");
    }
}

struct CutRun {
    music: MusicRequestState,
    sample: Option<MusicReply>,
}

impl CutRun {
    fn restore(&mut self, bank: &MusicBank) {
        let restored = bank
            .restore(round_trip(&self.music.checkpoint()))
            .expect("the receiving bank admits the saved music");
        assert_eq!(self.music, restored);
        self.music = restored;
        self.sample = self.sample.as_ref().map(round_trip);
    }

    fn sample_work(&mut self, cut: &Cut, row: Option<&Work>) {
        self.sample = Some(self.music.reply());
        assert_eq!(row.is_some(), cut.work.is_some(), "one row for each work");
        assert_sample(
            self.sample.as_ref(),
            row.and_then(|work| work.during_work.as_ref()),
            "admitted work",
        );
    }
}

fn run_cut(run: &mut CutRun, cut: &Cut, bank: &MusicBank) -> CutResult {
    if matches!(cut.restore, Some(Restore::Restore)) {
        run.restore(bank);
    }
    let mut work_rows = cut.work.iter().flatten();
    let requested = match &cut.requested {
        Some(requested) => requested,
        None => &cut.opportunities,
    };
    let mut result = CutResult::default();
    for &step in requested {
        if run.music.set_loading().is_none() || step == Opportunity::SetLoaded {
            result.admitted.push(step);
            match step {
                Opportunity::Service => result.selections.extend(run.music.service()),
                Opportunity::SetLoaded => {
                    run.music.complete_set_load().expect("a pending set load")
                }
                Opportunity::Work => {
                    let row = work_rows.next();
                    run.sample_work(cut, row);
                    let requests = match row {
                        Some(work) => work.offers.as_slice(),
                        None => cut.offers.as_slice(),
                    };
                    result.dispositions.extend(offers(
                        &mut run.music,
                        bank,
                        requests,
                        DemoPlayback::Inactive,
                    ));
                }
                Opportunity::Effects => result.effects.push(run.music.effect_step()),
            }
        }
    }
    assert_eq!(work_rows.count(), 0, "all work rows are used");
    result
}

fn run_cuts(vector: &Vector, music: MusicRequestState, bank: &MusicBank) -> MusicRequestState {
    let mut run = CutRun {
        music,
        sample: None,
    };
    for (index, cut) in vector.cut.iter().enumerate() {
        let at = format!("{}: cut {index}", vector.id);
        run_cut(&mut run, cut, bank).check(cut, &at);
        assert_sample(run.sample.as_ref(), cut.during_work.as_ref(), &at);
        check_cut_reply(cut, &run.music, bank, &at);
    }
    run.music
}

fn check_cut_reply(cut: &Cut, music: &MusicRequestState, bank: &MusicBank, at: &str) {
    let reply = music.reply();
    assert_eq!(reply, MusicReply::from(&cut.reply), "{at}: live reply");
    assert_eq!(
        music.set_loading().is_some(),
        matches!(cut.set_loading, Some(Loading::LoadingSet)),
        "{at}: set load"
    );
    assert_eq!(music.checkpoint().hold, cut.hold, "{at}: effect hold");
    if cut.track_label.is_some()
        || matches!(
            cut.track_label_visibility,
            Some(TrackLabelVisibility::Unlabelled)
        )
    {
        check_track_label(cut, &reply, bank, at);
    }
}

fn check_track_label(cut: &Cut, reply: &MusicReply, bank: &MusicBank, at: &str) {
    let choice = match &reply.track {
        MusicHeard::Track(choice) => Some(choice),
        MusicHeard::Silence => None,
    };
    assert_ne!(choice, None, "{at}: a track selection is current");
    assert_eq!(
        choice.map(|track| bank.track_label(reply.set.as_ref(), track)),
        Some(cut.track_label.as_ref()),
        "{at}: track label"
    );
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OfferProbe {
    change: MusicChange,
    delay: u16,
    admission: MusicAdmission,
}

fn refusal(bank: &MusicBank, probe: &OfferProbe) -> String {
    let fixture = toml::to_string(probe).expect("an offer with a numeric delay");
    let request = toml::from_str::<MusicRequest>(&fixture);
    match MusicPasses::new(probe.delay) {
        None => {
            assert_ne!(request.err(), None, "serde checks the delay");
            "DelayOutsideRange".to_owned()
        }
        Some(_) => {
            let typed_request = request.expect("a typed offer");
            format!(
                "{:?}",
                bank.prepare(typed_request)
                    .expect_err("an unadmitted offer")
            )
        }
    }
}

fn run(vector: &Vector) {
    assert_eq!(
        vector.source,
        Evidence::Constructed,
        "{}: source",
        vector.id
    );
    assert_ne!(
        vector.entries.len(),
        0,
        "{}: cite at least one spec entry",
        vector.id
    );
    let bank = bank(vector.bank.as_ref());
    match (&vector.bank_refused, &vector.offer_refused) {
        (Some(wanted), _) => {
            assert_eq!(&bank.expect_err("bank is refused"), wanted, "{}", vector.id);
        }
        (None, Some(wanted)) => {
            assert_eq!(
                &refusal(
                    &bank.expect("an admitted bank"),
                    vector.offer.as_ref().expect("an offer to refuse")
                ),
                wanted,
                "{}",
                vector.id
            );
        }
        (None, None) => run_checkpoint(vector, &bank.expect("an admitted bank")),
    }
}

fn checkpoint_refusal(reason: MusicCheckpointError) -> String {
    match reason {
        MusicCheckpointError::Selection(error) => format!("{error:?}"),
        rejected @ (MusicCheckpointError::Capacity
        | MusicCheckpointError::FullWaitingBeforeService
        | MusicCheckpointError::LoadingWithoutCurrentSet) => format!("{rejected:?}"),
    }
}

fn run_checkpoint(vector: &Vector, bank: &MusicBank) {
    let before = vector
        .before
        .as_ref()
        .expect("the starting state")
        .checkpoint()
        .and_then(|checkpoint| bank.restore(checkpoint).map_err(checkpoint_refusal));
    match &vector.refused {
        Some(wanted) => {
            assert_eq!(
                &before.expect_err("state is refused"),
                wanted,
                "{}",
                vector.id
            );
        }
        None => play_vector(vector, bank, before.expect("an admitted starting state")),
    }
}

fn play_vector(vector: &Vector, bank: &MusicBank, before: MusicRequestState) {
    let music = {
        if matches!(vector.power_on, Some(PowerOn::PowerOn)) {
            assert_eq!(before, MusicRequestState::POWER_ON);
            let normalized = MusicRequestState::POWER_ON;
            drop(before);
            normalized
        } else {
            before
        }
    };
    let played = if vector.cut.is_empty() {
        run_passes(vector, music, bank)
    } else {
        run_cuts(vector, music, bank)
    };
    let after = vector
        .after
        .as_ref()
        .expect("the ending state")
        .checkpoint();
    assert_eq!(
        played.checkpoint(),
        after.expect("a complete ending state"),
        "{}",
        vector.id
    );
}

#[test]
fn every_vector_passes() {
    let file: VectorFile = vector_file::load("audio-music-request").expect("the vector file reads");
    let _ = vector_file::for_each_case(&file.vector, run).expect("the vector suite contains cases");
}
