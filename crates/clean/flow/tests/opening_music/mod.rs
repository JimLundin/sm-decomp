use core::convert::Infallible;
use std::collections::VecDeque;

use flow::modes::{
    BootProgress, IntroCompletion, IntroCutTiming, IntroOpeningReport, Mode, ModeEnd,
    MusicLoadTiming, OpeningCut, OpeningCutFailure, OpeningCutRefusal, OpeningCutReport,
    OpeningEvent, OpeningMusicCheckpoint, OpeningMusicContext, OpeningMusicPass, OpeningMusicState,
    OpeningRecipient, OpeningSceneWork, OpeningWorkReport, OpeningWorkTiming, OptionsWork, hand_on,
    take_opening_cut,
};
use render::light::{FadeCount, Level, ScreenLight};
use scenes::file_select::{
    self, FileSelectReport, FileSelectStage, FileSelectState, FrameOfWork, MenuPhase, MenuState,
};
use scenes::flight::Completion;
use scenes::intro::{CutPermissions, Offer, Publication};
use scenes::menu::FrameEnd;
use scenes::options::{self, LoadStep, LoadWorkEnd, NextPiece, OptionsStage};
use scenes::title::{TitleReport, TitleStage, TitleState};
use serde::{Deserialize, Serialize};
use sound::{
    ActiveMusicChange, DemoPlayback, MusicBank, MusicBankRow, MusicEffectHold, MusicHeard,
    MusicPassesLeft, MusicQueueSize, MusicReply, MusicRequest, MusicRequestCheckpoint,
    MusicSelection, MusicSet, MusicTrack, MusicTrackSelection, MusicWaiting, WaitingMusicChange,
};
use types::Set;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpeningVector {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: Before,
    cut: Vec<Cut>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    mode: Mode,
    pending_end: Option<ModeEnd>,
    options_stage: Option<OptionsStart>,
    options_way_out: Option<options::WayOut>,
    #[serde(default)]
    pass: OpeningMusicPass,
    hold: Option<MusicEffectHold>,
    set: Option<MusicSet>,
    track: Option<MusicTrackSelection>,
    active: Option<Active>,
    #[serde(default)]
    waiting: VecDeque<WaitingMusicChange>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Active {
    change: Option<MusicSelection>,
    remaining: Option<MusicPassesLeft>,
    loading: Option<SetLoad>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
enum SetLoad {
    Ready,
    LoadingSet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
enum ContinuationRestore {
    Restore,
}

impl Active {
    fn state(&self) -> Option<ActiveMusicChange> {
        match (&self.change, self.remaining, self.loading) {
            (None, None, Some(SetLoad::LoadingSet)) => Some(ActiveMusicChange::LoadingSet),
            (Some(change), Some(remaining), None) => Some(ActiveMusicChange::Counting {
                change: change.clone(),
                remaining,
            }),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    finished: u8,
    #[serde(default)]
    load: MusicLoadTiming,
    #[serde(default)]
    work_timing: OpeningWorkTiming,
    intro: Option<IntroTiming>,
    restore: Option<ContinuationRestore>,
    #[serde(default)]
    work: Vec<Work>,
    schedule: Vec<String>,
    delivered: Option<Vec<MusicRequest>>,
    selection: Option<MusicSelection>,
    unsupported: Option<Unsupported>,
    expected: Expected,
}

#[derive(Deserialize, Copy, Clone)]
enum IntroTiming {
    Hold,
    Begin,
    BeginAndRoom,
    Room,
    Continue,
    ContinueAndPublish,
    Publish,
    RoomAndPublish,
    BeginAndPublish,
}

impl IntroTiming {
    const fn declaration(self) -> CutPermissions {
        const WITHHELD_OFFERS: CutPermissions = CutPermissions {
            new_work: Offer::Withheld,
            scene_work_end: Offer::Withheld,
            room_advance: Offer::Withheld,
            publication: Offer::Withheld,
        };
        match self {
            Self::Hold | Self::Continue => WITHHELD_OFFERS,
            Self::Begin => CutPermissions {
                new_work: Offer::Offered,
                ..WITHHELD_OFFERS
            },
            Self::BeginAndRoom => CutPermissions {
                new_work: Offer::Offered,
                room_advance: Offer::Offered,
                ..WITHHELD_OFFERS
            },
            Self::Room => CutPermissions {
                room_advance: Offer::Offered,
                ..WITHHELD_OFFERS
            },
            Self::ContinueAndPublish | Self::RoomAndPublish => CutPermissions {
                room_advance: Offer::Offered,
                publication: Offer::Offered,
                ..WITHHELD_OFFERS
            },
            Self::Publish => CutPermissions {
                publication: Offer::Offered,
                ..WITHHELD_OFFERS
            },
            Self::BeginAndPublish => CutPermissions {
                new_work: Offer::Offered,
                room_advance: Offer::Offered,
                publication: Offer::Offered,
                ..WITHHELD_OFFERS
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Work {
    owner: Mode,
    end: Option<ModeEnd>,
    frame: Option<FrameOfWork>,
    way_out: Option<WayOut>,
    next_piece: Option<options::WayOut>,
    light: Option<Light>,
    publication: Option<Publication>,
    permissions: Option<Permissions>,
    load_work_end: Option<LoadWorkEnd>,
    sample: Option<Sample>,
    carried_sample: Option<Sample>,
    music_sample: Option<Sample>,
    #[serde(rename = "work_completed")]
    completed: Option<IntroCompletion>,
    #[serde(default)]
    offers: Vec<MusicRequest>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum OptionsStart {
    HandedOn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
enum WayOut {
    Title(TitleStage),
    FileSelect(file_select::WayOut),
    Options(options::WayOut),
}

#[derive(Deserialize)]
struct Light {
    level: Level,
    screen: LightKind,
}

#[derive(Deserialize)]
enum LightKind {
    Lit,
    Blank,
}

impl Light {
    const fn value(&self) -> ScreenLight {
        match self.screen {
            LightKind::Lit => ScreenLight::Lit(self.level),
            LightKind::Blank => ScreenLight::Blank(self.level),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
enum Permissions {
    PublishOnly,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    waiting: MusicWaiting,
    set: Option<MusicSet>,
    track: Option<MusicTrackSelection>,
}

impl Sample {
    fn reply(&self) -> MusicReply {
        MusicReply {
            waiting: self.waiting,
            set: self.set.clone(),
            track: heard(self.track.clone()),
        }
    }
}

#[derive(Debug, Deserialize, PartialEq)]
enum Unsupported {
    TimingCoverage,
    SceneWayOut,
    UnscheduledWayOut,
    InvalidContinuation,
}

const fn refusal_of(unsupported: &Unsupported) -> OpeningCutRefusal {
    match unsupported {
        Unsupported::TimingCoverage => OpeningCutRefusal::TimingCoverage,
        Unsupported::SceneWayOut => OpeningCutRefusal::SceneWayOut,
        Unsupported::UnscheduledWayOut => OpeningCutRefusal::UnscheduledWayOut,
        Unsupported::InvalidContinuation => OpeningCutRefusal::InvalidContinuation,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    mode: Mode,
    #[serde(default)]
    pass: OpeningMusicPass,
    hand_on: Option<Mode>,
    pending_end: Option<ModeEnd>,
    publication_pending: Option<Publication>,
    way_out: Option<WayOut>,
    options_stage: Option<OptionsStart>,
    options_way_out: Option<options::WayOut>,
    light: Option<Light>,
    hold: MusicEffectHold,
    waiting: Option<MusicWaiting>,
    set: Option<MusicSet>,
    track: Option<MusicTrackSelection>,
    countdown: Option<u16>,
    queued: Option<usize>,
    loading: Option<SetLoad>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct Journey<Opening = OpeningMusicState> {
    active: Mode,
    state: Opening,
    scene: FixtureScene,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct FixtureScene {
    title: TitleState,
    files: FileSelectStage,
    options: OptionsStage,
    intro: Publication,
    intro_sample: Option<MusicReply>,
}

fn seed_options(
    stage: Option<OptionsStart>,
    way_out: Option<options::WayOut>,
) -> Option<OptionsStage> {
    match (stage, way_out) {
        (Some(OptionsStart::HandedOn), Some(out)) => Some(OptionsStage::HandedOn(out)),
        (None, None) => Some(OptionsStage::Loading(LoadStep::First)),
        _ => None,
    }
}

impl FixtureScene {
    fn from_before(before: &Before) -> Self {
        let options = seed_options(before.options_stage, before.options_way_out)
            .expect("an Options dispatch seed supplies its way out");
        Self {
            title: TitleState::begun(ScreenLight::BLACK),
            files: FileSelectState::begin(ScreenLight::BLACK).stage,
            options,
            intro: Publication::None,
            intro_sample: None,
        }
    }

    const fn recipient(&self, active: Mode) -> OpeningRecipient {
        match active {
            Mode::PowerOn => OpeningRecipient::PowerOn,
            Mode::Title => OpeningRecipient::Title(self.title.stage),
            Mode::FileSelect => OpeningRecipient::FileSelect(self.files),
            Mode::Options => OpeningRecipient::Options(self.options),
            Mode::Intro => OpeningRecipient::Intro(self.intro),
            Mode::FlightToCeres => OpeningRecipient::FlightToCeres,
            Mode::Arrival
            | Mode::Rooms
            | Mode::Blackout
            | Mode::Station
            | Mode::FlightToZebes
            | Mode::LandingLoad => OpeningRecipient::Outside(active),
        }
    }

    fn way_out(&self, active: Mode) -> Option<WayOut> {
        match active {
            Mode::Title => self.title.stage.way_out().map(WayOut::Title),
            Mode::FileSelect => self.files.way_out().map(WayOut::FileSelect),
            Mode::Options => self.options.way_out().map(WayOut::Options),
            Mode::PowerOn
            | Mode::Intro
            | Mode::FlightToCeres
            | Mode::Arrival
            | Mode::Rooms
            | Mode::Blackout
            | Mode::Station
            | Mode::FlightToZebes
            | Mode::LandingLoad => None,
        }
    }
}

impl Before {
    fn checkpoint(&self) -> OpeningMusicCheckpoint {
        let music = MusicRequestCheckpoint {
            waiting: self.waiting.clone(),
            left_behind: MusicQueueSize::EMPTY,
            active: self
                .active
                .as_ref()
                .map(Active::state)
                .map(|state| state.expect("the active change is counting or loading a set")),
            set: self.set.clone(),
            track: heard(self.track.clone()),
            hold: self.hold.unwrap_or(MusicEffectHold::NONE),
        };
        OpeningMusicCheckpoint {
            pass: self.pass,
            music,
            pending_end: self.pending_end,
            dispatched_file: None,
        }
    }
}

fn heard(track: Option<MusicTrackSelection>) -> MusicHeard {
    let Some(current) = track else {
        return MusicHeard::Silence;
    };
    MusicHeard::Track(current)
}

fn intro_timing(declaration: Option<&CutPermissions>) -> IntroCutTiming<'_> {
    let Some(permissions) = declaration else {
        return IntroCutTiming::Ordinary;
    };
    IntroCutTiming::Exceptional(core::slice::from_ref(permissions))
}

fn bank() -> MusicBank {
    let named = |name: &'static str| std::borrow::Cow::Borrowed(name);
    MusicBank::from_arrays(
        [MusicSet::new(named("alpha")), MusicSet::new(named("beta"))],
        [MusicBankRow::Shared(MusicTrack::new(named("first_tune")))],
    )
    .expect("the invented sets and tracks form a bank")
}

fn frame_end(finished: u8) -> FrameEnd {
    match finished {
        0 => FrameEnd::NoneFinished,
        1 => FrameEnd::OneFinished(Set::default()),
        2 => FrameEnd::TwoFinished([Set::default(), Set::default()]),
        _ => panic!("unsupported vector frame count {finished}"),
    }
}

impl OpeningVector {
    pub(crate) fn check(&self) {
        let bank = bank();
        let checkpoint = self.before.checkpoint();
        let active = self.before.mode;
        let saved =
            if self.cut.first().and_then(|cut| cut.restore) == Some(ContinuationRestore::Restore) {
                round_trip(&checkpoint)
            } else {
                checkpoint
            };
        match OpeningMusicState::admit(saved.clone(), active, &bank) {
            Ok(state) => self.check_journey(state, &bank),
            Err(refusal) => self.check_invalid(&saved, &bank, refusal),
        }
    }

    fn check_journey(&self, state: OpeningMusicState, bank: &MusicBank) {
        let active = self.before.mode;
        let mut journey = Journey {
            active,
            state,
            scene: FixtureScene::from_before(&self.before),
        };
        for (index, cut) in self.cut.iter().enumerate() {
            let at = format!("{} cut {index}", self.id);
            cut.check(&mut journey, bank, &at);
        }
    }

    fn check_invalid(
        &self,
        checkpoint: &OpeningMusicCheckpoint,
        bank: &MusicBank,
        refusal: OpeningCutRefusal,
    ) {
        assert_eq!(
            self.cut.len(),
            1,
            "{}: an invalid continuation has one cut",
            self.id
        );
        let [cut] = self
            .cut
            .as_array::<1>()
            .expect("an invalid continuation has one cut");
        assert_eq!(
            Some(refusal),
            cut.unsupported.as_ref().map(refusal_of),
            "{}",
            self.id
        );
        assert_eq!(cut.restore, Some(ContinuationRestore::Restore));
        assert_eq!(cut.schedule.len(), 0, "cut.schedule must be empty");
        assert_eq!(cut.work.len(), 0, "cut.work must be empty");
        assert_eq!(cut.expected.mode, self.before.mode);
        assert_eq!(cut.expected.pass, checkpoint.pass);
        assert_eq!(cut.expected.pending_end, checkpoint.pending_end);
        let music = bank
            .restore(checkpoint.music.clone())
            .expect("complete music with an invalid continuation");
        cut.expected.check_music(&music, &music.reply(), &self.id);
    }
}

fn restored_journey(journey: &Journey, bank: &MusicBank) -> Journey {
    let saved = toml::to_string(journey).expect("save the opening journey");
    let wire: Journey<flow::modes::SavedOpeningMusicState> =
        toml::from_str(&saved).expect("read saved music names");
    Journey {
        active: wire.active,
        scene: wire.scene,
        state: wire.state.restore(bank).expect("restore opening music"),
    }
}

impl Cut {
    fn check(&self, journey: &mut Journey, bank: &MusicBank, at: &str) {
        if self.restore == Some(ContinuationRestore::Restore) {
            let restored = restored_journey(journey, bank);
            assert_eq!(*journey, restored);
            *journey = restored;
        }
        let before = journey.clone();
        let reply = match self.take(journey, bank, at) {
            Ok(reply) => reply,
            Err(OpeningCutFailure::Scene(error)) => match error {},
            Err(OpeningCutFailure::Opening(error)) => {
                assert_eq!(
                    Some(error),
                    self.unsupported.as_ref().map(refusal_of),
                    "{at}"
                );
                assert_eq!(*journey, before, "{at}: rejected cut changed state");
                assert_eq!(self.schedule.len(), 0, "{at}: rejected cut has no schedule");
                journey.state.music().reply()
            }
        };
        self.expected.check(journey, &reply, at);
    }

    fn take(
        &self,
        journey: &mut Journey,
        bank: &MusicBank,
        at: &str,
    ) -> Result<MusicReply, OpeningCutFailure<Infallible>> {
        let declaration = self.intro.map(IntroTiming::declaration);
        let intro = intro_timing(declaration.as_ref());
        let mut work = self.work.iter();
        let mut staged = journey.scene.clone();
        let result = take_opening_cut(
            &mut journey.state,
            OpeningCut {
                recipient: journey.scene.recipient(journey.active),
                frames: frame_end(self.finished),
                intro,
                work: self.work_timing,
                load: self.load,
            },
            OpeningMusicContext {
                bank,
                demo: DemoPlayback::Inactive,
            },
            |reached| {
                let row = work.next().expect("the cut names each reached scene");
                Ok::<_, Infallible>(row.report(reached, &mut staged, at))
            },
        );
        assert_eq!(work.len(), 0, "{at}: unreached fixture work");
        let report = result?;
        assert_eq!(self.unsupported, None, "{at}: expected refusal");
        self.check_events(&report, at);
        journey.active = report.active;
        journey.scene = staged;
        Ok(report.reply)
    }

    fn check_events(&self, report: &OpeningCutReport, at: &str) {
        let schedule: Vec<String> = report.events.iter().filter_map(event_name).collect();
        let selections: Vec<&MusicSelection> = report.events.iter().filter_map(selected).collect();
        let actual_samples: Vec<SceneSample> = report.events.iter().filter_map(sampled).collect();
        let delivered: Vec<&MusicRequest> = report.events.iter().filter_map(offered).collect();
        assert_eq!(schedule, self.schedule, "{at}: schedule");
        assert_eq!(
            selections,
            self.selection.iter().collect::<Vec<_>>(),
            "{at}: selections"
        );
        let expected = self
            .work
            .iter()
            .flat_map(|work| {
                work.sample
                    .iter()
                    .chain(&work.music_sample)
                    .map(|sample| SceneSample {
                        owner: work.owner,
                        reply: sample.reply(),
                    })
            })
            .collect::<Vec<SceneSample>>();
        assert_eq!(actual_samples, expected, "{at}: actual scene reads");
        assert_eq!(
            delivered,
            self.expected_offers(),
            "{at}: ordered music offers"
        );
    }

    fn expected_offers(&self) -> Vec<&MusicRequest> {
        match &self.delivered {
            Some(delivered) => delivered.iter().collect(),
            None => self
                .work
                .iter()
                .flat_map(|work| work.offers.iter())
                .collect(),
        }
    }
}

fn event_name(event: &OpeningEvent) -> Option<String> {
    match event {
        OpeningEvent::Work(owner) => Some(format!("{owner:?}")),
        OpeningEvent::Service(_) => Some("Service".to_owned()),
        OpeningEvent::LoadReturned(_) => Some("LoadReturned".to_owned()),
        OpeningEvent::Sample(..) => Some("Sample".to_owned()),
        OpeningEvent::Offer { .. } => Some("Offer".to_owned()),
        OpeningEvent::Effects(_) => Some("Effects".to_owned()),
        OpeningEvent::Admitted(_) => None,
    }
}

fn selected(event: &OpeningEvent) -> Option<&MusicSelection> {
    match event {
        OpeningEvent::Service(selection) => selection.as_ref(),
        OpeningEvent::Work(_)
        | OpeningEvent::LoadReturned(_)
        | OpeningEvent::Sample(..)
        | OpeningEvent::Offer { .. }
        | OpeningEvent::Effects(_)
        | OpeningEvent::Admitted(_) => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
struct SceneSample {
    owner: Mode,
    reply: MusicReply,
}

fn sampled(event: &OpeningEvent) -> Option<SceneSample> {
    match event {
        OpeningEvent::Sample(owner, sample) => Some(SceneSample {
            owner: *owner,
            reply: sample.clone(),
        }),
        OpeningEvent::Work(_)
        | OpeningEvent::Service(_)
        | OpeningEvent::LoadReturned(_)
        | OpeningEvent::Offer { .. }
        | OpeningEvent::Effects(_)
        | OpeningEvent::Admitted(_) => None,
    }
}

fn offered(event: &OpeningEvent) -> Option<&MusicRequest> {
    match event {
        OpeningEvent::Offer { request, .. } => Some(request),
        OpeningEvent::Work(_)
        | OpeningEvent::Service(_)
        | OpeningEvent::LoadReturned(_)
        | OpeningEvent::Sample(..)
        | OpeningEvent::Effects(_)
        | OpeningEvent::Admitted(_) => None,
    }
}

impl Work {
    fn report(
        &self,
        reached: &OpeningSceneWork,
        scene: &mut FixtureScene,
        at: &str,
    ) -> OpeningWorkReport {
        match (self.owner, reached) {
            (Mode::PowerOn, OpeningSceneWork::PowerOn(_)) => {
                OpeningWorkReport::PowerOn(self.boot_progress(at))
            }
            (Mode::Title, &OpeningSceneWork::Title(frame)) => self.title_report(frame, scene),
            (Mode::Options, OpeningSceneWork::Options(_)) => self.options_report(scene),
            (Mode::Options, OpeningSceneWork::OptionsLoad) => OpeningWorkReport::OptionsLoad(
                self.load_work_end.expect("early work reports its result"),
            ),
            (Mode::FileSelect, OpeningSceneWork::FileSelect(_)) => self.file_report(scene),
            (Mode::Intro, OpeningSceneWork::Intro { permissions, music }) => {
                self.intro_report(*permissions, music, scene)
            }
            (Mode::FlightToCeres, OpeningSceneWork::Flight(music)) => self.flight_report(music),
            (owner, actual) => panic!("{at}: {owner:?} expected work, got {actual:?}"),
        }
    }

    fn boot_progress(&self, at: &str) -> BootProgress {
        assert_eq!(
            self.end.filter(|&end| end != ModeEnd::BootSettled),
            None,
            "{at}: PowerOn cannot report it"
        );
        match self.end {
            None => BootProgress::Running,
            Some(_) => BootProgress::Settled,
        }
    }

    fn title_report(&self, frame: FrameEnd, scene: &mut FixtureScene) -> OpeningWorkReport {
        if let Some(progress) = self.frame {
            assert_eq!(frame.cut().is_unfinished(), progress == FrameOfWork::GoesOn);
        }
        let screen = match &self.light {
            Some(light) => light.value(),
            None => scene.title.screen,
        };
        let stage = title_stage(self.end, self.way_out).expect("Title owns its way out");
        let title = TitleState { stage, screen };
        scene.title = title;
        OpeningWorkReport::Title(TitleReport {
            state: title,
            music: self.offers.clone(),
        })
    }

    fn options_report(&self, scene: &mut FixtureScene) -> OpeningWorkReport {
        if let Some(piece) = self.next_piece {
            assert_eq!(scene.options.way_out(), Some(piece));
            assert_eq!(
                piece.file_begins().map(flow::modes::file_start_end),
                self.end
            );
            return OpeningWorkReport::Options(OptionsWork::Dispatched(NextPiece(piece)));
        }
        if let Some(way_out) = self.way_out {
            let out = options_out(way_out).expect("Options owns its way out");
            scene.options = OptionsStage::HandedOn(out);
        }
        OpeningWorkReport::Options(OptionsWork::Stepped(scene.options.way_out()))
    }

    fn file_report(&self, scene: &mut FixtureScene) -> OpeningWorkReport {
        scene.files =
            files_after(self.end, self.way_out, scene.files).expect("File Select owns its way out");
        OpeningWorkReport::FileSelect {
            report: FileSelectReport {
                sounds: Vec::new(),
                frame: self.frame.expect("File Select reports its work progress"),
            },
            way_out: scene.files.way_out(),
        }
    }

    fn intro_report(
        &self,
        permissions: CutPermissions,
        music: &MusicReply,
        scene: &mut FixtureScene,
    ) -> OpeningWorkReport {
        self.check_intro_permissions(permissions);
        let sample = self.sample.as_ref().map(|_| {
            assert_eq!(permissions.new_work, Offer::Offered);
            scene.intro_sample = Some(music.clone());
            music.clone()
        });
        self.check_carried_sample(scene);
        let publication = self.publication.unwrap_or(scene.intro);
        scene.intro = match publication {
            Publication::Published | Publication::None => Publication::None,
            Publication::Pending => Publication::Pending,
        };
        let completed = self.completed.unwrap_or(IntroCompletion::Pending);
        OpeningWorkReport::Intro(IntroOpeningReport {
            completed,
            publication,
            end: self.end,
            sample,
            offers: self.offers.clone(),
        })
    }

    fn check_intro_permissions(&self, permissions: CutPermissions) {
        if self.permissions == Some(Permissions::PublishOnly) {
            assert_eq!(
                permissions,
                CutPermissions {
                    publication: Offer::Offered,
                    ..CutPermissions::NONE
                }
            );
        }
    }

    fn check_carried_sample(&self, scene: &FixtureScene) {
        if let Some(carried) = &self.carried_sample {
            assert_eq!(
                scene.intro_sample.as_ref(),
                Some(&carried.reply()),
                "carried sample"
            );
        }
    }

    fn flight_report(&self, music: &MusicReply) -> OpeningWorkReport {
        let completion = flight_completion(self.end).expect("Flight owns its end");
        OpeningWorkReport::Flight {
            completion,
            sample: self.music_sample.as_ref().map(|_| music.clone()),
            offers: self.offers.clone(),
        }
    }
}

fn title_stage(end: Option<ModeEnd>, way_out: Option<WayOut>) -> Option<TitleStage> {
    match (end, way_out) {
        (Some(ModeEnd::FileSelectReady), None)
        | (_, Some(WayOut::Title(TitleStage::FileSelectBegins))) => {
            Some(TitleStage::FileSelectBegins)
        }
        (_, Some(WayOut::Title(TitleStage::OpeningPlays))) => Some(TitleStage::OpeningPlays),
        (_, Some(WayOut::Title(TitleStage::DemoBegins))) => Some(TitleStage::DemoBegins),
        (None, None) => Some(TitleStage::Loading),
        _ => None,
    }
}

fn options_out(way_out: WayOut) -> Option<options::WayOut> {
    match way_out {
        WayOut::Options(out) => Some(out),
        WayOut::FileSelect(_) | WayOut::Title(_) => None,
    }
}

fn files_after(
    end: Option<ModeEnd>,
    way_out: Option<WayOut>,
    files: FileSelectStage,
) -> Option<FileSelectStage> {
    match (end, way_out) {
        (Some(ModeEnd::OptionsReady), None) => Some(file_stage(file_select::WayOut::OptionsBegin)),
        (None, Some(WayOut::FileSelect(out))) => Some(file_stage(out)),
        (None, None) => Some(files),
        _ => None,
    }
}

fn flight_completion(end: Option<ModeEnd>) -> Option<Completion> {
    match end {
        Some(ModeEnd::CeresFlightFinished) => Some(Completion::Arrived),
        None => Some(Completion::Flying),
        _ => None,
    }
}

fn file_stage(out: file_select::WayOut) -> FileSelectStage {
    FileSelectStage::Menu(MenuState {
        phase: MenuPhase::Out(out),
        cursor: file_select::MenuItem::File(types::file_select::Slot::First),
        copy_and_clear: file_select::CopyAndClear::Offered,
        fade_wait: FadeCount::ZERO,
    })
}

fn round_trip<T: Serialize + serde::de::DeserializeOwned + Eq + core::fmt::Debug>(state: &T) -> T {
    let restored =
        toml::from_str(&toml::to_string(state).expect("a cut saves")).expect("a cut restores");
    assert_eq!(*state, restored);
    restored
}

impl Expected {
    fn check(&self, journey: &Journey, reply: &MusicReply, at: &str) {
        assert_eq!(journey.active, self.mode, "{at}: active owner");
        assert_eq!(journey.state.pass(), self.pass, "{at}: pass");
        let pending_arrival = journey_arrival(self.hand_on);
        assert_eq!(
            journey.state.pending_end(),
            self.pending_end.or(pending_arrival),
            "{at}: pending mode end"
        );
        let hand_on = journey
            .state
            .pending_end()
            .and_then(|end| hand_on(journey.active, end, ()))
            .map(|hand_on| hand_on.owner);
        if self.hand_on.is_some() {
            assert_eq!(hand_on, self.hand_on, "{at}: pending hand-on");
        }
        self.check_scene(journey, at);
        self.check_music(journey.state.music(), reply, at);
    }

    fn check_scene(&self, journey: &Journey, at: &str) {
        let scene = &journey.scene;
        if let Some(pending) = self.publication_pending {
            assert_eq!(scene.intro, pending, "{at}: retained publication");
        }
        if let Some(way_out) = self.way_out {
            assert_eq!(
                scene.way_out(journey.active),
                Some(way_out),
                "{at}: way out"
            );
        }
        if self.options_stage == Some(OptionsStart::HandedOn) {
            assert_eq!(
                scene.options.way_out(),
                self.options_way_out,
                "{at}: Options dispatch status"
            );
            assert_ne!(
                scene.options.way_out(),
                None,
                "scene.options.way_out() must not be None"
            );
        }
        if let Some(light) = &self.light {
            assert_eq!(scene.title.screen, light.value(), "{at}: title light");
        }
    }

    fn check_music(&self, music: &sound::MusicRequestState, reply: &MusicReply, at: &str) {
        let state = music.checkpoint();
        assert_eq!(*reply, music.reply(), "{at}: live music reply");
        assert_eq!(state.hold, self.hold, "{at}: hold");
        if let Some(waiting) = self.waiting {
            assert_eq!(reply.waiting, waiting, "{at}: waiting");
        }
        if let Some(set) = &self.set {
            assert_eq!(reply.set.as_ref(), Some(set), "{at}: set");
        }
        if let Some(track) = &self.track {
            assert_eq!(reply.track, MusicHeard::Track(track.clone()), "{at}: track");
        }
        if let Some(countdown) = self.countdown {
            let remaining = match &state.active {
                Some(ActiveMusicChange::Counting { remaining, .. }) => remaining.get(),
                _ => 0,
            };
            assert_eq!(remaining, countdown, "{at}: countdown");
        }
        if let Some(queued) = self.queued {
            let active = usize::from(state.active.is_some());
            assert_eq!(
                state.waiting.len().saturating_add(active),
                queued,
                "{at}: queue"
            );
        }
        let actual_loading = match music.set_loading() {
            Some(_) => SetLoad::LoadingSet,
            None => SetLoad::Ready,
        };
        if let Some(loading) = self.loading {
            assert_eq!(actual_loading, loading, "{at}: loading");
        }
    }
}

fn journey_arrival(mode: Option<Mode>) -> Option<ModeEnd> {
    assert_eq!(
        mode.unwrap_or(Mode::Arrival),
        Mode::Arrival,
        "only Arrival has a pending admission"
    );
    mode.map(|_| ModeEnd::CeresFlightFinished)
}
