#![cfg(test)]

use core::convert::Infallible;
use enum_map::EnumMap;
use flow::modes::{
    Admission, FirstWork, IntroCompletion, IntroCutTiming, IntroOpeningReport, Mode, ModeEnd,
    MusicLoadTiming, OpeningCut, OpeningCutFailure, OpeningCutRefusal, OpeningCutReport,
    OpeningEvent, OpeningMusicCheckpoint, OpeningMusicContext, OpeningMusicPass, OpeningMusicState,
    OpeningRecipient, OpeningSceneWork, OpeningWorkReport, OpeningWorkTiming, OptionsWork,
    WorkOpportunity, take_opening_cut,
};
use render::light::{FadeCount, Level, ScreenLight};
use render::{Colour, PALETTE_SLOTS, Palette};
use scenes::file_select::{
    self, FileSelectStage, FileSelectState, MenuPhase, MenuState, SaveMemory,
};
use scenes::flight::Completion;
use scenes::intro::state::{IntroStage, IntroState};
use scenes::intro::{
    self, AdvancePress, CutPermissions, DissolveSets, Installation, IntroContent, IntroCut,
    IntroCutEvent, IntroInstallation, IntroRoomContext, IntroRoomPlay, IntroRoomTurn,
    IntroRoomTurned, IntroTiming, Offer, Publication, ScriptContext,
};
use scenes::menu::FrameEnd;
use scenes::options::{self, OptionsItem, OptionsStage, OptionsState, WayOut};
use scenes::title::{self, TitleStage, TitleState};
use serde::{Serialize, de::DeserializeOwned};
use sound::{
    ActiveMusicChange, DemoPlayback, MusicBank, MusicBankRow, MusicEffectHold, MusicHeard,
    MusicQueueSize, MusicRequestCheckpoint, MusicSet, MusicTrack,
};
use types::file_select::{LoadStep as FileLoadStep, Slot};
use types::options::{FileBegins, Settings};
use types::program::Program;
use types::{Pair, Parity, Set};

fn bank() -> MusicBank {
    MusicBank::new(
        Vec::from([MusicSet::TITLE, MusicSet::OPENING_FIRST]),
        Vec::from([MusicBankRow::Shared(MusicTrack::OPENING_THEME)]),
    )
    .unwrap()
}

fn play(
    state: &mut OpeningMusicState,
    cut: OpeningCut<'_>,
    producer: impl FnMut(&OpeningSceneWork) -> Result<OpeningWorkReport, Infallible>,
) -> Result<OpeningCutReport, OpeningCutFailure<Infallible>> {
    let bank = bank();
    take_opening_cut(
        state,
        cut,
        OpeningMusicContext {
            bank: &bank,
            demo: DemoPlayback::Inactive,
        },
        producer,
    )
}

fn ordinary(recipient: OpeningRecipient, frames: FrameEnd) -> OpeningCut<'static> {
    OpeningCut {
        recipient,
        frames,
        intro: IntroCutTiming::Ordinary,
        work: OpeningWorkTiming::AtFrameEnd,
        load: MusicLoadTiming::NoReturn,
    }
}

fn one() -> FrameEnd {
    FrameEnd::OneFinished(Set::default())
}

fn two() -> FrameEnd {
    FrameEnd::TwoFinished([Set::default(), Set::default()])
}

fn restore<T: Serialize + DeserializeOwned + Eq + core::fmt::Debug>(state: &T) -> T {
    let loaded = toml::from_str(&toml::to_string(state).unwrap()).unwrap();
    assert_eq!(*state, loaded);
    loaded
}

fn restore_music(state: &OpeningMusicState) -> OpeningMusicState {
    let saved = toml::to_string(state).unwrap();
    let wire: flow::modes::SavedOpeningMusicState = toml::from_str(&saved).unwrap();
    let loaded = wire.restore(&bank()).unwrap();
    assert_eq!(*state, loaded);
    loaded
}

fn effects(report: &OpeningCutReport) -> usize {
    report
        .events
        .iter()
        .filter(|event| matches!(event, OpeningEvent::Effects(_)))
        .count()
}

fn services(report: &OpeningCutReport) -> usize {
    report
        .events
        .iter()
        .filter(|event| matches!(event, OpeningEvent::Service(_)))
        .count()
}

fn admissions(report: &OpeningCutReport) -> usize {
    report
        .events
        .iter()
        .filter(|event| matches!(event, OpeningEvent::Admitted(_)))
        .count()
}

fn title_frame(work: &OpeningSceneWork) -> Option<FrameEnd> {
    match work {
        &OpeningSceneWork::Title(frame) => Some(frame),
        OpeningSceneWork::PowerOn(_)
        | OpeningSceneWork::FileSelect(_)
        | OpeningSceneWork::Options(_)
        | OpeningSceneWork::OptionsLoad
        | OpeningSceneWork::Intro { .. }
        | OpeningSceneWork::Flight(_) => None,
    }
}

fn file_select_press(work: &OpeningSceneWork) -> Option<Set<types::ControllerButton>> {
    match work {
        &OpeningSceneWork::FileSelect(pressed) => Some(pressed),
        OpeningSceneWork::PowerOn(_)
        | OpeningSceneWork::Title(_)
        | OpeningSceneWork::Options(_)
        | OpeningSceneWork::OptionsLoad
        | OpeningSceneWork::Intro { .. }
        | OpeningSceneWork::Flight(_) => None,
    }
}

fn options_frames(work: &OpeningSceneWork) -> Option<FrameEnd> {
    match work {
        &OpeningSceneWork::Options(frames) => Some(frames),
        OpeningSceneWork::PowerOn(_)
        | OpeningSceneWork::Title(_)
        | OpeningSceneWork::FileSelect(_)
        | OpeningSceneWork::OptionsLoad
        | OpeningSceneWork::Intro { .. }
        | OpeningSceneWork::Flight(_) => None,
    }
}

fn options_begun(start: options::MenuBegins) -> Option<OptionsState> {
    match start {
        options::MenuBegins::Begun(state) => Some(state),
        options::MenuBegins::NotYet | options::MenuBegins::NoWayToStart => None,
    }
}

fn intro_input(work: &OpeningSceneWork) -> Option<IntroCut> {
    match work {
        OpeningSceneWork::Intro { permissions, music } => Some(IntroCut {
            permissions: *permissions,
            pressed: AdvancePress::None,
            music: music.clone(),
            frame_count: Parity::Even,
        }),
        OpeningSceneWork::PowerOn(_)
        | OpeningSceneWork::Title(_)
        | OpeningSceneWork::FileSelect(_)
        | OpeningSceneWork::Options(_)
        | OpeningSceneWork::OptionsLoad
        | OpeningSceneWork::Flight(_) => None,
    }
}

#[test]
fn title_holds_open_at_zero_ends_and_refuses_a_way_out_across_two_ends() {
    let mut state = OpeningMusicState::POWER_ON;
    let mut title = TitleState {
        stage: TitleStage::Loading,
        screen: ScreenLight::Lit(Level::new(6).unwrap()),
    };
    let report = title_cut(&mut state, &mut title, FrameEnd::NoneFinished).unwrap();
    assert_eq!(title.screen, ScreenLight::BLACK);
    assert_eq!(services(&report), 1);
    assert_eq!(effects(&report), 0);
    let state_before = state.clone();
    let title_before = title;
    assert_eq!(
        title_cut(&mut state, &mut title, two()),
        Err(OpeningCutFailure::Opening(OpeningCutRefusal::SceneWayOut))
    );
    assert_eq!(state, state_before);
    assert_eq!(title, title_before);
    let title_report = title_cut(&mut state, &mut title, one()).unwrap();
    assert_eq!(title.stage, TitleStage::OpeningPlays);
    assert_eq!(services(&title_report), 0);
    assert_eq!(effects(&title_report), 1);
    let mut restored_state = restore_music(&state);
    let mut restored_title = restore(&title);
    let prior_state = restored_state.clone();
    let prior_title = restored_title;
    assert_eq!(
        title_cut(
            &mut restored_state,
            &mut restored_title,
            FrameEnd::NoneFinished
        ),
        Err(OpeningCutFailure::Opening(
            OpeningCutRefusal::UnscheduledWayOut
        ))
    );
    assert_eq!(restored_state, prior_state);
    assert_eq!(restored_title, prior_title);
}

fn title_cut(
    state: &mut OpeningMusicState,
    title: &mut TitleState,
    frame: FrameEnd,
) -> Result<OpeningCutReport, OpeningCutFailure<Infallible>> {
    let mut staged = *title;
    let report = play(
        state,
        ordinary(OpeningRecipient::from_title(staged), frame),
        |work| {
            let title_frame = title_frame(work).expect("expected Title work");
            let report = title::end_frame(staged, title::Rules::REFERENCE, &title_frame).unwrap();
            staged = report.state;
            Ok(OpeningWorkReport::Title(report))
        },
    )?;
    *title = staged;
    Ok(report)
}

#[test]
fn title_exit_projects_file_select_across_an_unfinished_cut() {
    let mut flow = OpeningMusicState::POWER_ON;
    let title = TitleState {
        stage: TitleStage::FileSelectBegins,
        screen: ScreenLight::BLACK,
    };
    let recipient = OpeningRecipient::from_title(title);
    assert_eq!(
        recipient,
        OpeningRecipient::FileSelect(FileSelectStage::Loading(FileLoadStep::Step0))
    );
    assert_held_menu(&mut flow, recipient);
    let restored_title = restore(&title);
    let cut = ordinary(OpeningRecipient::from_title(restored_title), one());
    let report = play(&mut flow, cut, |work| {
        Ok(file_select_entry(restored_title, work))
    })
    .unwrap();
    assert_eq!(report.active, Mode::FileSelect);
    assert_eq!(report.events, [OpeningEvent::Work(Mode::FileSelect)]);
    assert_eq!(flow.pass(), OpeningMusicPass::Open);
}

fn file_select_entry(title: TitleState, work: &OpeningSceneWork) -> OpeningWorkReport {
    let pressed = file_select_press(work).expect("expected File Select work");
    let start = file_select::begin_after_title(
        &title,
        FrameEnd::OneFinished(pressed),
        &EmptySave,
        &file_select::Rules::REFERENCE,
    );
    file_select_begun(start).expect("File Select begins after the title")
}

fn file_select_begun(start: file_select::Beginning) -> Option<OpeningWorkReport> {
    match start {
        file_select::Beginning::Begun { state, reports } => {
            Some(file_select_report(state, reports))
        }
        file_select::Beginning::TitleStillOn => None,
    }
}

fn file_select_report(
    state: FileSelectState,
    reports: Vec<file_select::FileSelectReport>,
) -> OpeningWorkReport {
    let expected = FileSelectStage::Loading(FileLoadStep::Step1);
    assert_eq!(state.stage, expected);
    assert_eq!(
        OpeningRecipient::from_file_select(state),
        OpeningRecipient::FileSelect(expected)
    );
    let [report] = reports
        .try_into()
        .expect("exactly one File Select completion");
    OpeningWorkReport::FileSelect {
        report,
        way_out: None,
    }
}

struct EmptySave;

impl SaveMemory for EmptySave {
    fn files(&self) -> Set<Slot> {
        Set::default()
    }
    fn last_chosen(&self) -> Option<Slot> {
        None
    }
}

#[test]
fn file_select_exit_projects_options_across_an_unfinished_cut() {
    let mut flow = OpeningMusicState::POWER_ON;
    let files = FileSelectState {
        stage: FileSelectStage::Menu(MenuState {
            phase: MenuPhase::Out(file_select::WayOut::OptionsBegin),
            cursor: file_select::MenuItem::File(Slot::First),
            copy_and_clear: file_select::CopyAndClear::Offered,
            fade_wait: FadeCount::ZERO,
        }),
        screen: ScreenLight::BLACK,
    };
    let recipient = OpeningRecipient::from_file_select(files);
    assert_eq!(
        recipient,
        OpeningRecipient::Options(OptionsStage::Loading(options::LoadStep::First))
    );
    assert_held_menu(&mut flow, recipient);
    let restored_files = restore(&files);
    let cut = ordinary(OpeningRecipient::from_file_select(restored_files), one());
    let report = play(&mut flow, cut, |work| {
        Ok(first_options_work(restored_files.stage, work))
    })
    .unwrap();
    assert_eq!(report.active, Mode::Options);
    assert_eq!(services(&report), 0);
    assert_eq!(effects(&report), 1);
    assert_eq!(flow.pass(), OpeningMusicPass::AwaitingPass);
}

fn first_options_work(files: FileSelectStage, work: &OpeningSceneWork) -> OpeningWorkReport {
    let frames = options_frames(work).expect("expected Options work");
    let start = options::begin(
        files,
        options::FileStart::Starts(Settings::default()),
        frames,
    );
    let state = options_begun(start).expect("Options begins after File Select");
    assert_eq!(
        state.stage,
        OptionsStage::Loading(options::LoadStep::Second)
    );
    OpeningWorkReport::Options(OptionsWork::Stepped(state.stage.way_out()))
}

fn assert_held_menu(flow: &mut OpeningMusicState, recipient: OpeningRecipient) {
    let report = play(
        flow,
        ordinary(recipient, FrameEnd::NoneFinished),
        unexpected_work,
    )
    .unwrap();
    assert_eq!(report.active, recipient.mode());
    assert_eq!(report.events, [OpeningEvent::Service(None)]);
    assert_eq!(flow.pass(), OpeningMusicPass::Open);
    *flow = restore_music(flow);
}

#[test]
fn options_fade_and_dispatch_are_distinct_producer_opportunities() {
    let mut state = OpeningMusicState::POWER_ON;
    let mut options = OptionsState {
        stage: OptionsStage::Leaving {
            cursor: OptionsItem::StartGame,
            begins: FileBegins::Intro,
        },
        screen: ScreenLight::Lit(Level::new(2).unwrap()),
        settings: Settings::default(),
    };
    let report = options_cut(&mut state, &mut options, two()).unwrap();
    assert_eq!(effects(&report), 2);
    assert_eq!(report.active, Mode::Options);
    assert_eq!(options.stage, OptionsStage::HandedOn(WayOut::IntroBegins));
    let options_report = options_cut(&mut state, &mut options, one()).unwrap();
    assert_eq!(options_report.active, Mode::Intro);
    assert_eq!(services(&options_report), 1);
    assert_eq!(effects(&options_report), 1);
    assert_eq!(state.pass(), OpeningMusicPass::AwaitingPass);
}

struct DispatchCase {
    way_out: WayOut,
    recipient: OpeningRecipient,
}

#[test]
fn options_dispatches_every_file_start_once() {
    for case in [
        DispatchCase {
            way_out: WayOut::IntroBegins,
            recipient: OpeningRecipient::Intro(Publication::None),
        },
        DispatchCase {
            way_out: WayOut::EscapeBegins,
            recipient: OpeningRecipient::Outside(Mode::Station),
        },
        DispatchCase {
            way_out: WayOut::CeresBegins,
            recipient: OpeningRecipient::Outside(Mode::Arrival),
        },
        DispatchCase {
            way_out: WayOut::PlayContinues,
            recipient: OpeningRecipient::Outside(Mode::Rooms),
        },
    ] {
        assert_dispatch(case);
    }
}

fn assert_dispatch(DispatchCase { way_out, recipient }: DispatchCase) {
    let mut state = OpeningMusicState::POWER_ON;
    let mut options = OptionsState {
        stage: OptionsStage::HandedOn(way_out),
        screen: ScreenLight::BLACK,
        settings: Settings::default(),
    };
    let mut prior_state = state.clone();
    let prior_options = options;
    assert_eq!(
        options_cut(&mut state, &mut options, two()),
        Err(OpeningCutFailure::Opening(OpeningCutRefusal::SceneWayOut))
    );
    assert_eq!(state, prior_state);
    assert_eq!(options, prior_options);

    let report = options_cut(&mut state, &mut options, one()).unwrap();
    assert_dispatch_events(&report, recipient, FirstWork::FollowingCut, 1);
    assert_eq!(state.pass(), OpeningMusicPass::AwaitingPass);

    let mut restored_options = restore(&prior_options);
    let resumed_report = options_cut(
        &mut prior_state,
        &mut restored_options,
        FrameEnd::NoneFinished,
    )
    .unwrap();
    assert_dispatch_events(&resumed_report, recipient, FirstWork::NextNewWork, 0);
    assert_eq!(prior_state.pass(), OpeningMusicPass::AwaitingDispatchEnd);
    assert_restored_dispatch(&prior_state, recipient);
}

fn assert_restored_dispatch(prior_state: &OpeningMusicState, recipient: OpeningRecipient) {
    let restored_state = restore_music(prior_state);
    let wrong = if recipient.mode() == Mode::Arrival {
        Mode::Rooms
    } else {
        Mode::Arrival
    };
    assert_bad_cut(
        restored_state.clone(),
        ordinary(OpeningRecipient::Outside(wrong), one()),
    );
    let Retirement {
        state: retired_state,
        report: retired_report,
    } = held_then_retired(restored_state, recipient);
    assert_eq!(retired_report.active, recipient.mode());
    assert_eq!(retired_report.events.len(), 1);
    assert_eq!(effects(&retired_report), 1);
    assert_eq!(retired_state.pass(), OpeningMusicPass::AwaitingPass);
    assert_following_cut(retired_state, recipient);
}

fn assert_dispatch_events(
    report: &OpeningCutReport,
    recipient: OpeningRecipient,
    first_work: FirstWork,
    effect_count: usize,
) {
    assert_eq!(report.active, recipient.mode());
    assert_eq!(services(report), 1);
    assert_eq!(effects(report), effect_count);
    let admissions = Vec::from_iter(report.events.iter().filter_map(admission));
    assert_eq!(
        admissions,
        vec![&flow::modes::HandOn {
            owner: recipient.mode(),
            opportunity: WorkOpportunity {
                admission: Admission::ReportCut,
                first_work,
            },
            entry: (),
        }]
    );
}

fn admission(event: &OpeningEvent) -> Option<&flow::modes::HandOn<()>> {
    if let OpeningEvent::Admitted(entry) = event {
        Some(entry)
    } else {
        None
    }
}

struct Retirement {
    state: OpeningMusicState,
    report: OpeningCutReport,
}

fn held_then_retired(mut state: OpeningMusicState, recipient: OpeningRecipient) -> Retirement {
    let before = state.clone();
    let held = play(
        &mut state,
        ordinary(recipient, FrameEnd::NoneFinished),
        unexpected_work,
    )
    .unwrap();
    assert_eq!(held.active, recipient.mode());
    assert_eq!(held.events, Vec::new());
    assert_eq!(state, before);
    let retired = play(&mut state, ordinary(recipient, one()), unexpected_work).unwrap();
    Retirement {
        state,
        report: retired,
    }
}

fn assert_following_cut(mut state: OpeningMusicState, recipient: OpeningRecipient) {
    if recipient.mode() == Mode::Intro {
        let report =
            intro_cut(&mut state, &mut intro_fading(), one(), CutPermissions::ALL).unwrap();
        assert_eq!(services(&report.cut), 1);
        assert_eq!(effects(&report.cut), 1);
        assert_eq!(report.completed, 1);
    } else {
        let report = play(&mut state, ordinary(recipient, one()), unexpected_work).unwrap();
        assert_eq!(report.active, recipient.mode());
        assert_eq!(report.events, Vec::new());
    }
}

#[test]
fn options_refuses_unsupported_dispatch_after_restore() {
    let state = OpeningMusicState::POWER_ON;
    let options = OptionsState {
        stage: OptionsStage::HandedOn(WayOut::FileSelectAgain),
        screen: ScreenLight::BLACK,
        settings: Settings::default(),
    };
    let mut restored_options = restore(&options);
    let mut restored_state = restore_music(&state);
    let state_before = restored_state.clone();
    let options_before = restored_options;
    assert_eq!(
        options_cut(&mut restored_state, &mut restored_options, one()),
        Err(OpeningCutFailure::Opening(
            OpeningCutRefusal::UnscheduledWayOut
        ))
    );
    assert_eq!(restored_state, state_before);
    assert_eq!(restored_options, options_before);
}

fn options_cut(
    state: &mut OpeningMusicState,
    options: &mut OptionsState,
    frames: FrameEnd,
) -> Result<OpeningCutReport, OpeningCutFailure<Infallible>> {
    let mut staged = *options;
    let report = play(
        state,
        ordinary(OpeningRecipient::Options(staged.stage), frames),
        |work| {
            let option_frames = options_frames(work).expect("expected Options work");
            let outcome = match options::step(&mut staged, option_frames, FileBegins::Intro) {
                Ok(_) => OptionsWork::Stepped(staged.stage.way_out()),
                Err(piece) => OptionsWork::Dispatched(piece),
            };
            Ok(OpeningWorkReport::Options(outcome))
        },
    )?;
    *options = staged;
    Ok(report)
}

const PUBLICATION_WITHHELD: CutPermissions = CutPermissions {
    publication: Offer::Withheld,
    ..CutPermissions::ALL
};

#[test]
fn a_real_intro_publishes_a_final_picture_after_its_pass_retires() {
    for end in [FrameEnd::NoneFinished, one()] {
        let mut state = OpeningMusicState::POWER_ON;
        let mut intro = intro_fading();
        let work = PUBLICATION_WITHHELD;
        let report = intro_cut(&mut state, &mut intro, one(), work).unwrap();
        assert_eq!(services(&report.cut), 1);
        assert_eq!(effects(&report.cut), 1);
        assert_eq!((report.completed, report.published), (1, 0));
        assert_eq!(state.pass(), OpeningMusicPass::AwaitingPass);
        assert_eq!(intro.publication(), Publication::Pending);
        let mut restored_state = restore_music(&state);
        let mut restored_intro = restore(&intro);
        let held = intro_cut(
            &mut restored_state,
            &mut restored_intro,
            FrameEnd::NoneFinished,
            CutPermissions::NONE,
        )
        .unwrap();
        assert_eq!(held.cut.events, Vec::new());
        let intro_report = intro_cut(
            &mut restored_state,
            &mut restored_intro,
            end,
            CutPermissions::ALL,
        )
        .unwrap();
        assert_eq!(intro_report.cut.active, Mode::FlightToCeres);
        assert_eq!(services(&intro_report.cut), 0);
        assert_eq!(effects(&intro_report.cut), 0);
        assert_eq!((intro_report.completed, intro_report.published), (0, 1));
        assert_eq!(restored_intro.publication(), Publication::None);
        flight_service(&mut restored_state);
    }
}

#[test]
fn final_intro_publication_before_its_end_keeps_the_outgoing_owner() {
    let mut state = OpeningMusicState::POWER_ON;
    let mut intro = intro_fading();
    let permissions = PUBLICATION_WITHHELD;
    let frame_end = FrameEnd::NoneFinished;
    let cut = OpeningCut {
        intro: IntroCutTiming::Exceptional(core::slice::from_ref(&permissions)),
        work: OpeningWorkTiming::MayEnd,
        ..ordinary(OpeningRecipient::Intro(intro.publication()), frame_end)
    };
    let report = play_intro(&mut state, &mut intro, cut).unwrap();
    assert_eq!(services(&report.cut), 1);
    assert_eq!(effects(&report.cut), 1);
    assert_eq!((report.completed, report.published), (1, 0));
    let resumed_report = intro_cut(&mut state, &mut intro, frame_end, CutPermissions::ALL).unwrap();
    assert_eq!(resumed_report.cut.active, Mode::Intro);
    assert_eq!(services(&resumed_report.cut), 0);
    assert_eq!(effects(&resumed_report.cut), 0);
    assert_eq!((resumed_report.completed, resumed_report.published), (0, 1));
    assert_eq!(state.pending_end(), Some(ModeEnd::IntroFinished));
    let restored_state = restore_music(&state);
    let restored_intro = restore(&intro);
    let Retirement {
        state: mut retired_state,
        report: retired_report,
    } = held_then_retired(
        restored_state,
        OpeningRecipient::Intro(restored_intro.publication()),
    );
    assert_eq!(retired_report.active, Mode::FlightToCeres);
    assert_eq!(retired_report.events.len(), 1);
    assert_eq!(admissions(&retired_report), 1);
    assert_eq!(retired_state.pending_end(), None);
    flight_service(&mut retired_state);
}

fn flight_service(state: &mut OpeningMusicState) {
    let report = play(
        state,
        ordinary(OpeningRecipient::FlightToCeres, FrameEnd::NoneFinished),
        unexpected_work,
    )
    .unwrap();
    assert_eq!(report.events, vec![OpeningEvent::Service(None)]);
}

#[test]
fn an_untrusted_restore_refuses_before_touching_any_owner() {
    refuse_forged_continuation();
    refuse_flight_restore();
}

fn refuse_forged_continuation() {
    let loading = MusicRequestCheckpoint {
        active: Some(ActiveMusicChange::LoadingSet),
        set: Some(MusicSet::TITLE),
        track: MusicHeard::Silence,
        waiting: std::collections::VecDeque::default(),
        left_behind: MusicQueueSize::EMPTY,
        hold: MusicEffectHold::FULL,
    };
    let loaded = OpeningMusicState::admit(
        OpeningMusicCheckpoint {
            music: loading,
            pass: OpeningMusicPass::Open,
            pending_end: None,
            dispatched_file: None,
        },
        Mode::Title,
        &bank(),
    )
    .unwrap();
    let serialized = toml::to_string(&loaded)
        .unwrap()
        .replace("continuation = \"Open\"", "continuation = \"Ready\"");
    let saved: flow::modes::SavedOpeningMusicState = toml::from_str(&serialized).unwrap();
    assert_eq!(
        saved.restore(&bank()),
        Err(OpeningCutRefusal::InvalidContinuation)
    );
}

fn refuse_flight_restore() {
    let idle = OpeningMusicState::POWER_ON;
    let flight = OpeningMusicState::admit(
        OpeningMusicCheckpoint {
            music: idle.music().checkpoint(),
            pass: OpeningMusicPass::AwaitingPass,
            pending_end: Some(ModeEnd::CeresFlightFinished),
            dispatched_file: None,
        },
        Mode::FlightToCeres,
        &bank(),
    )
    .unwrap();
    assert_bad_cut(
        restore_music(&flight),
        ordinary(OpeningRecipient::Outside(Mode::Arrival), one()),
    );
    let invalid = OpeningMusicCheckpoint {
        music: idle.music().checkpoint(),
        pass: OpeningMusicPass::Open,
        pending_end: Some(ModeEnd::CeresFlightFinished),
        dispatched_file: None,
    };
    assert_eq!(
        OpeningMusicState::admit(restore(&invalid), Mode::FlightToCeres, &bank()),
        Err(OpeningCutRefusal::InvalidContinuation)
    );
}

#[test]
fn an_outside_recipient_cannot_disguise_an_opening_mode() {
    for mode in [
        Mode::PowerOn,
        Mode::Title,
        Mode::FileSelect,
        Mode::Options,
        Mode::Intro,
        Mode::FlightToCeres,
    ] {
        let cut = ordinary(OpeningRecipient::Outside(mode), one());
        assert_bad_cut(OpeningMusicState::POWER_ON, cut);
    }
}

#[test]
fn boot_rejects_a_reply_for_another_scene_before_admission() {
    let mut state = OpeningMusicState::POWER_ON;
    let cut = ordinary(OpeningRecipient::PowerOn, one());
    assert_eq!(
        play(&mut state, cut, |_| Ok(OpeningWorkReport::Options(
            OptionsWork::Stepped(None)
        ))),
        Err(OpeningCutFailure::Opening(OpeningCutRefusal::WrongReport))
    );
    assert_eq!(state, OpeningMusicState::POWER_ON);
}

#[test]
fn a_producer_failure_returns_its_error_without_committing_the_cut() {
    let mut state = OpeningMusicState::POWER_ON;
    let cut = ordinary(OpeningRecipient::Title(TitleStage::Loading), one());
    let result = take_opening_cut(
        &mut state,
        cut,
        OpeningMusicContext {
            bank: &bank(),
            demo: DemoPlayback::Inactive,
        },
        |_| Err("title work refused"),
    );
    assert_eq!(result, Err(OpeningCutFailure::Scene("title work refused")));
    assert_eq!(state, OpeningMusicState::POWER_ON);
}

#[test]
fn intro_rejects_a_foreign_end_in_new_work_and_retained_publication() {
    for (status, completed) in [
        (Publication::None, IntroCompletion::Completed),
        (Publication::Pending, IntroCompletion::Pending),
    ] {
        let mut state = OpeningMusicState::POWER_ON;
        let cut = ordinary(OpeningRecipient::Intro(status), one());
        assert_eq!(
            play(&mut state, cut, |_| Ok(foreign_intro_end(completed))),
            Err(OpeningCutFailure::Opening(OpeningCutRefusal::WrongReport))
        );
        assert_eq!(state, OpeningMusicState::POWER_ON);
    }
}

fn foreign_intro_end(completed: IntroCompletion) -> OpeningWorkReport {
    OpeningWorkReport::Intro(IntroOpeningReport {
        completed,
        publication: Publication::Published,
        end: Some(ModeEnd::CeresFlightFinished),
        sample: None,
        offers: Vec::new(),
    })
}

#[test]
fn final_flight_admits_arrival_on_the_following_cut() {
    let mut state = OpeningMusicState::POWER_ON;
    let cut = ordinary(OpeningRecipient::FlightToCeres, one());
    let report = play(&mut state, cut, |_| {
        Ok(OpeningWorkReport::Flight {
            completion: Completion::Arrived,
            sample: None,
            offers: Vec::new(),
        })
    })
    .unwrap();
    assert_eq!(report.active, Mode::FlightToCeres);
    assert_eq!(report.events.iter().find_map(admission), None);
    let flight_cut = ordinary(OpeningRecipient::FlightToCeres, FrameEnd::NoneFinished);
    let flight_report = play(&mut state, flight_cut, unexpected_work).unwrap();
    assert_eq!(flight_report.active, Mode::Arrival);
    assert_eq!(
        flight_report.events.iter().find_map(admission),
        Some(&flow::modes::HandOn {
            owner: Mode::Arrival,
            opportunity: WorkOpportunity {
                admission: Admission::FollowingCut,
                first_work: FirstWork::FollowingCut,
            },
            entry: (),
        })
    );
    assert_eq!(flight_report.events.len(), 1);
}

fn assert_bad_cut(mut state: OpeningMusicState, cut: OpeningCut<'_>) {
    let before = state.clone();
    assert_eq!(
        play(&mut state, cut, unexpected_work),
        Err(OpeningCutFailure::Opening(
            OpeningCutRefusal::InvalidContinuation
        ))
    );
    assert_eq!(state, before);
}

fn unexpected_work(work: &OpeningSceneWork) -> Result<OpeningWorkReport, Infallible> {
    panic!("unexpected scene work {work:?}");
}

struct IntroReport {
    cut: OpeningCutReport,
    completed: usize,
    published: usize,
}

fn intro_cut(
    state: &mut OpeningMusicState,
    intro: &mut IntroTiming<()>,
    frames: FrameEnd,
    permissions: CutPermissions,
) -> Result<IntroReport, OpeningCutFailure<Infallible>> {
    let cut = OpeningCut {
        intro: IntroCutTiming::Exceptional(core::slice::from_ref(&permissions)),
        ..ordinary(OpeningRecipient::Intro(intro.publication()), frames)
    };
    play_intro(state, intro, cut)
}

fn play_intro(
    state: &mut OpeningMusicState,
    intro: &mut IntroTiming<()>,
    cut: OpeningCut<'_>,
) -> Result<IntroReport, OpeningCutFailure<Infallible>> {
    let mut staged = StagedIntro {
        timing: intro.clone(),
        events: Vec::new(),
    };
    let completed_cut = play(state, cut, |request| Ok(staged.work(request)))?;
    let StagedIntro { timing, events } = staged;
    *intro = timing;
    let completed = events
        .iter()
        .filter(|event| matches!(event, IntroCutEvent::WorkCompleted))
        .count();
    let published = events
        .iter()
        .filter(|event| matches!(event, IntroCutEvent::Published(_)))
        .count();
    Ok(IntroReport {
        cut: completed_cut,
        completed,
        published,
    })
}

struct StagedIntro {
    events: Vec<IntroCutEvent<()>>,
    timing: IntroTiming<()>,
}

impl StagedIntro {
    fn work(&mut self, request: &OpeningSceneWork) -> OpeningWorkReport {
        let input = intro_input(request).expect("expected Intro work");
        let content = content();
        let script = ScriptContext {
            content: &content,
            rules: intro::Rules::REFERENCE,
        };
        self.events = intro::take_cut(&mut self.timing, &input, script, &mut NoRoom);
        OpeningWorkReport::Intro(IntroOpeningReport::from_events(
            &self.events,
            self.timing.publication(),
        ))
    }
}

fn intro_fading() -> IntroTiming<()> {
    let IntroTiming { scene, room, work } = IntroTiming::waiting();
    IntroTiming {
        scene: IntroState {
            stage: IntroStage::FadingOut,
            brightness: ScreenLight::Lit(Level::new(1).unwrap()),
            ..scene
        },
        room,
        work,
    }
}

fn empty_script<Key>(_: Key) -> intro::Script {
    Program(Vec::new())
}

fn content() -> IntroContent {
    IntroContent {
        pages: EnumMap::from_fn(empty_script),
        eyes: EnumMap::from_fn(empty_script),
        baby: EnumMap::from_fn(empty_script),
        caret: EnumMap::from_fn(empty_script),
        full: Palette([Colour::BLACK; PALETTE_SLOTS]),
        sets: EnumMap::from_fn(|_| DissolveSets {
            dims: Vec::new(),
            brightens: Vec::new(),
        }),
        text: Vec::new(),
        caret_colours: Vec::new(),
        caret_home: Pair {
            x: core::num::Wrapping(0),
            y: core::num::Wrapping(0),
        },
    }
}

struct NoRoom;

impl IntroRoomPlay for NoRoom {
    type Picture = ();
    type Refusal = core::convert::Infallible;

    fn install(&mut self, _request: IntroInstallation) -> Installation {
        panic!("scene-only work has no room")
    }

    fn turn(
        &mut self,
        _turn: IntroRoomTurn,
        _context: IntroRoomContext<'_>,
    ) -> Result<IntroRoomTurned<()>, Self::Refusal> {
        panic!("scene-only work has no room")
    }
}
