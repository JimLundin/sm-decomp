mod report;
mod state;
mod work;

use scenes::cut::CutEnd;
use scenes::file_select::{self, FrameOfWork};
use scenes::flight::Completion;
use scenes::intro::{CutPermissions, Offer, Publication};
use scenes::menu::FrameEnd;
use scenes::options::{self, LoadWorkEnd};
use scenes::title::TitleStage;
use serde::Deserialize;
use sound::{DemoPlayback, MusicBank, MusicReply, MusicRequest};
use types::options::FileBegins;

use crate::modes::file_start::file_start_end;
use crate::modes::hand_on::{Admission, FirstWork, HandOn, WorkOpportunity, hand_on};
use crate::modes::intro_cut::{
    FirstIntroWork, IntroAdmission, IntroCutTiming, IntroWorkTiming, OpeningWorkTiming,
    admit_intro_cut,
};
use crate::modes::scene::{Mode, ModeEnd};

pub use report::{
    BootProgress, IntroCompletion, IntroOpeningReport, OpeningCutFailure, OpeningCutRefusal,
    OpeningCutReport, OpeningEvent, OpeningWorkReport, OptionsWork,
};
pub use state::{OpeningMusicCheckpoint, OpeningMusicPass, OpeningMusicState, SavedOpeningMusic};
pub use work::{OpeningRecipient, OpeningSceneWork};

use self::state::Continuation;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum MusicLoadTiming {
    NoReturn,
    MayReturn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpeningCut<'a> {
    pub recipient: OpeningRecipient,
    pub frames: FrameEnd,
    pub intro: IntroCutTiming<'a>,
    pub work: OpeningWorkTiming,
    pub load: MusicLoadTiming,
}

#[derive(Clone, Copy, Debug)]
pub struct OpeningMusicContext<'a> {
    pub bank: &'a MusicBank,
    pub demo: DemoPlayback,
}

pub fn take_opening_cut<E>(
    state: &mut OpeningMusicState,
    cut: OpeningCut<'_>,
    context: OpeningMusicContext<'_>,
    work: impl FnMut(&OpeningSceneWork) -> Result<OpeningWorkReport, E>,
) -> Result<OpeningCutReport, OpeningCutFailure<E>> {
    state.take_cut(cut, context, work)
}

impl OpeningMusicState {
    fn take_cut<E>(
        &mut self,
        cut: OpeningCut<'_>,
        context: OpeningMusicContext<'_>,
        mut work: impl FnMut(&OpeningSceneWork) -> Result<OpeningWorkReport, E>,
    ) -> Result<OpeningCutReport, OpeningCutFailure<E>> {
        let active = cut.recipient.mode();
        if matches!(cut.recipient, OpeningRecipient::Outside(_)) && active.is_opening() {
            Err(OpeningCutRefusal::InvalidContinuation.into())
        } else {
            self.validate(active, context.bank)?;
            let mut run = CutRun {
                state: self.clone(),
                context,
                active,
                events: Vec::new(),
                produce: &mut work,
            };
            run.take(cut)?;
            let reply = run.state.music.reply();
            *self = run.state;
            Ok(OpeningCutReport {
                active: run.active,
                reply,
                events: run.events,
            })
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OpeningMusicWork {
    Available,
    WaitingForSet,
}

struct CutRun<'a, E> {
    state: OpeningMusicState,
    context: OpeningMusicContext<'a>,
    active: Mode,
    events: Vec<OpeningEvent>,
    produce: &'a mut dyn FnMut(&OpeningSceneWork) -> Result<OpeningWorkReport, E>,
}

impl<E> CutRun<'_, E> {
    fn take(&mut self, cut: OpeningCut<'_>) -> Result<(), OpeningCutFailure<E>> {
        self.check_timing(cut)?;
        match self.state.continuation {
            Continuation::OptionsDispatched(_) => {
                self.retire_dispatch(cut.frames.cut());
                Ok(())
            }
            Continuation::FlightFinished => {
                self.continue_as(Continuation::Ready);
                self.admit(self.route(ModeEnd::CeresFlightFinished)?);
                Ok(())
            }
            Continuation::Ready
            | Continuation::Open
            | Continuation::WorkEnded
            | Continuation::IntroPublished => self.take_recipient(cut),
        }
    }

    fn take_recipient(&mut self, cut: OpeningCut<'_>) -> Result<(), OpeningCutFailure<E>> {
        let recipient = if cut.recipient == OpeningRecipient::PowerOn {
            self.boot(cut.frames.cut())?
        } else {
            cut.recipient
        };
        if matches!(
            recipient,
            OpeningRecipient::PowerOn | OpeningRecipient::Outside(_)
        ) {
            Ok(())
        } else {
            self.take_admitted(OpeningCut { recipient, ..cut })
        }
    }

    fn take_admitted(&mut self, admitted_cut: OpeningCut<'_>) -> Result<(), OpeningCutFailure<E>> {
        if has_unscheduled_exit(admitted_cut.recipient) {
            Err(OpeningCutRefusal::UnscheduledWayOut.into())
        } else {
            self.take_frames(admitted_cut)
        }
    }

    fn take_frames(&mut self, admitted_cut: OpeningCut<'_>) -> Result<(), OpeningCutFailure<E>> {
        match admitted_cut.frames {
            FrameEnd::TwoFinished([first, last]) => {
                self.opportunity(admitted_cut, FrameEnd::OneFinished(first))?;
                let frame = FrameEnd::OneFinished(last);
                self.opportunity(
                    OpeningCut {
                        frames: frame,
                        ..admitted_cut
                    },
                    frame,
                )
            }
            FrameEnd::NoneFinished | FrameEnd::OneFinished(_) => {
                self.opportunity(admitted_cut, admitted_cut.frames)
            }
        }
    }

    fn boot(&mut self, completion: CutEnd) -> Result<OpeningRecipient, OpeningCutFailure<E>> {
        let OpeningWorkReport::PowerOn(progress) =
            self.ask(&OpeningSceneWork::PowerOn(completion))?
        else {
            return Err(OpeningCutRefusal::WrongReport.into());
        };
        if progress == BootProgress::Running {
            Ok(OpeningRecipient::PowerOn)
        } else {
            self.settle_boot()
        }
    }

    fn settle_boot(&mut self) -> Result<OpeningRecipient, OpeningCutFailure<E>> {
        let entry = self.route(ModeEnd::BootSettled)?;
        if entry.opportunity.first_work == FirstWork::ReportCut {
            self.admit(entry);
            Ok(OpeningRecipient::Title(TitleStage::Begun))
        } else {
            Err(OpeningCutRefusal::TimingCoverage.into())
        }
    }

    fn check_timing(&self, cut: OpeningCut<'_>) -> Result<(), OpeningCutRefusal> {
        if (cut.work == OpeningWorkTiming::MayEnd
            && (cut.frames.cut() == CutEnd::Finished
                || !matches!(
                    cut.recipient,
                    OpeningRecipient::Options(_) | OpeningRecipient::Intro(_)
                )
                || !matches!(
                    self.state.continuation,
                    Continuation::Ready | Continuation::Open
                )))
            || (matches!(cut.frames, FrameEnd::TwoFinished(_))
                && (matches!(self.state.continuation, Continuation::OptionsDispatched(_))
                    || matches!(
                        cut.recipient,
                        OpeningRecipient::PowerOn
                            | OpeningRecipient::Intro(_)
                            | OpeningRecipient::FlightToCeres
                    )))
        {
            Err(OpeningCutRefusal::TimingCoverage)
        } else {
            Ok(())
        }
    }

    fn opportunity(
        &mut self,
        cut: OpeningCut<'_>,
        frame: FrameEnd,
    ) -> Result<(), OpeningCutFailure<E>> {
        let completion = frame.cut();
        match self.state.continuation {
            Continuation::IntroPublished => self
                .retire_intro(completion)
                .map_err(OpeningCutFailure::Opening),
            Continuation::WorkEnded => self.continue_finished_work(cut, completion),
            Continuation::Ready
                if cut.recipient == OpeningRecipient::Intro(Publication::Pending) =>
            {
                self.continue_finished_work(cut, completion)
            }
            Continuation::Ready | Continuation::Open => self.advance(cut, frame),
            Continuation::OptionsDispatched(_) | Continuation::FlightFinished => {
                Err(OpeningCutRefusal::InvalidContinuation.into())
            }
        }
    }

    fn advance(
        &mut self,
        cut: OpeningCut<'_>,
        frame: FrameEnd,
    ) -> Result<(), OpeningCutFailure<E>> {
        let intro = self.intro_permissions(cut, frame.cut())?;
        if self.service(cut.load, frame.cut())? == OpeningMusicWork::WaitingForSet {
            Ok(())
        } else {
            self.advance_available(cut, frame, intro)
        }
    }

    fn advance_available(
        &mut self,
        cut: OpeningCut<'_>,
        frame: FrameEnd,
        intro: CutPermissions,
    ) -> Result<(), OpeningCutFailure<E>> {
        let request = self.scene_work(cut, frame, intro);
        let result = match request.as_ref() {
            Some(pending) => self.advance_scene(pending)?,
            None => WorkResult::Open,
        };
        if matches!(cut.frames, FrameEnd::TwoFinished(_)) && !result.can_share_cut() {
            Err(OpeningCutRefusal::SceneWayOut.into())
        } else {
            self.finish(frame.cut(), result)
                .map_err(OpeningCutFailure::Opening)
        }
    }

    fn intro_permissions(
        &self,
        cut: OpeningCut<'_>,
        completion: CutEnd,
    ) -> Result<CutPermissions, OpeningCutRefusal> {
        let admitted = admit_intro_cut(
            self.active,
            FirstIntroWork::Eligible,
            cut.intro,
            IntroWorkTiming {
                completion,
                work: cut.work,
            },
        )?;
        match admitted.admission {
            IntroAdmission::Admitted(permissions) => Ok(permissions),
            IntroAdmission::Withheld => Ok(CutPermissions::NONE),
        }
    }

    fn scene_work(
        &self,
        cut: OpeningCut<'_>,
        frame: FrameEnd,
        intro: CutPermissions,
    ) -> Option<OpeningSceneWork> {
        match (cut.recipient, frame) {
            (OpeningRecipient::Title(_), _) => Some(OpeningSceneWork::Title(frame)),
            (OpeningRecipient::FileSelect(_), FrameEnd::OneFinished(pressed)) => {
                Some(OpeningSceneWork::FileSelect(pressed))
            }
            (OpeningRecipient::Options(stage), _) if stage.way_out().is_some() => {
                Some(OpeningSceneWork::Options(cut.frames))
            }
            (OpeningRecipient::Options(_), FrameEnd::OneFinished(_)) => {
                Some(OpeningSceneWork::Options(frame))
            }
            (OpeningRecipient::Options(_), FrameEnd::NoneFinished)
                if cut.work == OpeningWorkTiming::MayEnd =>
            {
                Some(OpeningSceneWork::OptionsLoad)
            }
            (OpeningRecipient::Intro(_), _) if intro != CutPermissions::NONE => {
                Some(OpeningSceneWork::Intro {
                    permissions: intro,
                    music: self.state.music.reply(),
                })
            }
            (OpeningRecipient::FlightToCeres, FrameEnd::OneFinished(_)) => {
                Some(OpeningSceneWork::Flight(self.state.music.reply()))
            }
            _ => None,
        }
    }

    fn advance_scene(
        &mut self,
        pending: &OpeningSceneWork,
    ) -> Result<WorkResult, OpeningCutFailure<E>> {
        let report = self.ask(pending)?;
        match (pending, report) {
            (OpeningSceneWork::Title(frame), OpeningWorkReport::Title(title_report)) => {
                self.deliver(None, title_report.music)?;
                Ok(title_work(frame.cut(), title_report.state.stage))
            }
            (
                OpeningSceneWork::FileSelect(_),
                OpeningWorkReport::FileSelect {
                    report: file_report,
                    way_out,
                },
            ) => Ok(file_work(file_report.frame, way_out)),
            (OpeningSceneWork::Options(_), OpeningWorkReport::Options(work)) => Ok(match work {
                OptionsWork::Stepped(way_out) => options_work(way_out),
                OptionsWork::Dispatched(options::NextPiece(piece)) => {
                    WorkResult::Dispatch(piece.file_begins())
                }
            }),
            (OpeningSceneWork::OptionsLoad, OpeningWorkReport::OptionsLoad(ended)) => {
                Ok(load_work(ended))
            }
            (OpeningSceneWork::Intro { .. }, OpeningWorkReport::Intro(intro_report)) => {
                self.receive_intro(intro_report)
            }
            (
                OpeningSceneWork::Flight(_),
                OpeningWorkReport::Flight {
                    completion,
                    sample,
                    offers,
                },
            ) => self.receive_flight(completion, sample, offers),
            _ => Err(OpeningCutRefusal::WrongReport.into()),
        }
    }

    fn receive_intro(
        &mut self,
        report: IntroOpeningReport,
    ) -> Result<WorkResult, OpeningCutFailure<E>> {
        let end = report.checked_end()?;
        self.deliver(report.sample, report.offers)?;
        match (report.completed, end) {
            (IntroCompletion::Completed, _) => Ok(complete_work(end)),
            (IntroCompletion::Pending, None) => Ok(WorkResult::Open),
            (IntroCompletion::Pending, Some(_)) => Err(OpeningCutRefusal::WrongReport.into()),
        }
    }

    fn receive_flight(
        &mut self,
        completion: Completion,
        sample: Option<MusicReply>,
        offers: Vec<MusicRequest>,
    ) -> Result<WorkResult, OpeningCutFailure<E>> {
        self.deliver(sample, offers)?;
        Ok(match completion {
            Completion::Flying => WorkResult::Ended,
            Completion::Arrived => WorkResult::WayOut(ModeEnd::CeresFlightFinished),
        })
    }

    fn continue_finished_work(
        &mut self,
        cut: OpeningCut<'_>,
        completion: CutEnd,
    ) -> Result<(), OpeningCutFailure<E>> {
        let permissions = self.intro_permissions(cut, completion)?;
        if completion == CutEnd::Finished {
            self.continue_as(Continuation::Ready);
        }
        if cut.recipient == OpeningRecipient::Intro(Publication::Pending)
            && permissions.publication.is_offered()
        {
            self.publish_retained()?;
        }
        Ok(())
    }

    fn publish_retained(&mut self) -> Result<(), OpeningCutFailure<E>> {
        let work = OpeningSceneWork::Intro {
            permissions: CutPermissions {
                publication: Offer::Offered,
                ..CutPermissions::NONE
            },
            music: self.state.music.reply(),
        };
        let OpeningWorkReport::Intro(report) = self.ask(&work)? else {
            return Err(OpeningCutRefusal::WrongReport.into());
        };
        if report.publication == Publication::Published
            && report.completed == IntroCompletion::Pending
            && report.sample.is_none()
            && report.offers.is_empty()
        {
            self.transfer_published(&report)
        } else {
            Err(OpeningCutRefusal::WrongReport.into())
        }
    }

    fn transfer_published(
        &mut self,
        report: &IntroOpeningReport,
    ) -> Result<(), OpeningCutFailure<E>> {
        if let Some(end) = report.checked_end()? {
            self.transfer(end)?;
        }
        Ok(())
    }

    fn stay_open(&self, completion: CutEnd) -> Result<(), OpeningCutRefusal> {
        if completion == CutEnd::Finished && self.active == Mode::Intro {
            Err(OpeningCutRefusal::TimingCoverage)
        } else {
            Ok(())
        }
    }

    fn finish(&mut self, completion: CutEnd, result: WorkResult) -> Result<(), OpeningCutRefusal> {
        match result {
            WorkResult::Open => self.stay_open(completion),
            WorkResult::Dispatch(Some(file)) => self.dispatch(completion, file),
            WorkResult::Dispatch(None) => Err(OpeningCutRefusal::UnscheduledWayOut),
            WorkResult::Ended | WorkResult::UnscheduledWayOut => {
                self.finish_work(completion);
                Ok(())
            }
            WorkResult::WayOut(end) => {
                self.finish_work(completion);
                self.transfer(end)
            }
        }
    }

    const fn continue_as(&mut self, continuation: Continuation) {
        self.state.continue_as(continuation);
    }

    fn finish_work(&mut self, completion: CutEnd) {
        self.effect();
        self.continue_as(match completion {
            CutEnd::Unfinished => Continuation::WorkEnded,
            CutEnd::Finished => Continuation::Ready,
        });
    }

    fn transfer(&mut self, end: ModeEnd) -> Result<(), OpeningCutRefusal> {
        let entry = self.route(end)?;
        let continuation = match (entry.opportunity.admission, self.state.continuation, end) {
            (Admission::ReportCut, Continuation::WorkEnded, ModeEnd::IntroFinished) => {
                Ok(Continuation::IntroPublished)
            }
            (Admission::FollowingCut, Continuation::Ready, ModeEnd::CeresFlightFinished) => {
                Ok(Continuation::FlightFinished)
            }
            (Admission::ReportCut, unchanged, _) => {
                self.admit(entry);
                Ok(unchanged)
            }
            _ => Err(OpeningCutRefusal::WrongReport),
        }?;
        self.continue_as(continuation);
        Ok(())
    }

    fn dispatch(&mut self, completion: CutEnd, file: FileBegins) -> Result<(), OpeningCutRefusal> {
        self.continue_as(Continuation::OptionsDispatched(file));
        self.retire_dispatch(completion);
        self.transfer(file_start_end(file))
    }

    fn retire_dispatch(&mut self, completion: CutEnd) {
        if completion == CutEnd::Finished {
            self.effect();
            self.continue_as(Continuation::Ready);
        }
    }

    fn retire_intro(&mut self, completion: CutEnd) -> Result<(), OpeningCutRefusal> {
        if completion == CutEnd::Finished {
            self.continue_as(Continuation::Ready);
            self.transfer(ModeEnd::IntroFinished)?;
        }
        Ok(())
    }

    fn service(
        &mut self,
        timing: MusicLoadTiming,
        completion: CutEnd,
    ) -> Result<OpeningMusicWork, OpeningCutRefusal> {
        if self.state.continuation == Continuation::Ready {
            self.continue_as(Continuation::Open);
            self.events
                .push(OpeningEvent::Service(self.state.music.service()));
        }
        let Some(set) = self.state.music.set_loading().cloned() else {
            return Ok(OpeningMusicWork::Available);
        };
        match (timing, completion) {
            (MusicLoadTiming::MayReturn, _) => {
                self.state
                    .music
                    .complete_set_load()
                    .map_err(|_| OpeningCutRefusal::InvalidContinuation)?;
                self.events.push(OpeningEvent::LoadReturned(set));
                Ok(OpeningMusicWork::Available)
            }
            (MusicLoadTiming::NoReturn, CutEnd::Unfinished) => Ok(OpeningMusicWork::WaitingForSet),
            (MusicLoadTiming::NoReturn, CutEnd::Finished) => Err(OpeningCutRefusal::TimingCoverage),
        }
    }

    fn ask(
        &mut self,
        request: &OpeningSceneWork,
    ) -> Result<OpeningWorkReport, OpeningCutFailure<E>> {
        let report = (self.produce)(request).map_err(OpeningCutFailure::Scene)?;
        self.events.push(OpeningEvent::Work(self.active));
        Ok(report)
    }

    fn deliver(
        &mut self,
        sample: Option<MusicReply>,
        offers: Vec<MusicRequest>,
    ) -> Result<(), OpeningCutRefusal> {
        if let Some(value) = sample {
            self.events.push(OpeningEvent::Sample(self.active, value));
        }
        for request in offers {
            let result = self.context.bank.offer(
                &mut self.state.music,
                request.clone(),
                self.context.demo,
            )?;
            self.events.push(OpeningEvent::Offer { request, result });
        }
        Ok(())
    }

    fn effect(&mut self) {
        self.events
            .push(OpeningEvent::Effects(self.state.music.effect_step()));
    }

    fn route(&self, end: ModeEnd) -> Result<HandOn<()>, OpeningCutRefusal> {
        hand_on(self.active, end, ()).ok_or(OpeningCutRefusal::WrongReport)
    }

    fn admit(&mut self, entry: HandOn<()>) {
        let admitted = if matches!(self.state.continuation, Continuation::OptionsDispatched(_)) {
            let opportunity = entry.opportunity;
            HandOn {
                opportunity: WorkOpportunity {
                    first_work: FirstWork::NextNewWork,
                    ..opportunity
                },
                ..entry
            }
        } else {
            entry
        };
        self.active = admitted.owner;
        self.events.push(OpeningEvent::Admitted(admitted));
    }
}

#[derive(Clone, Copy)]
enum WorkResult {
    Open,
    Ended,
    WayOut(ModeEnd),
    UnscheduledWayOut,
    Dispatch(Option<FileBegins>),
}

impl WorkResult {
    const fn can_share_cut(self) -> bool {
        matches!(self, Self::Open | Self::Ended)
    }
}

const fn title_work(end: CutEnd, stage: TitleStage) -> WorkResult {
    match (end, stage.way_out()) {
        (CutEnd::Unfinished, _) => WorkResult::Open,
        (CutEnd::Finished, Some(TitleStage::FileSelectBegins)) => {
            WorkResult::WayOut(ModeEnd::FileSelectReady)
        }
        (CutEnd::Finished, Some(_)) => WorkResult::UnscheduledWayOut,
        (CutEnd::Finished, None) => WorkResult::Ended,
    }
}

const fn has_unscheduled_exit(recipient: OpeningRecipient) -> bool {
    matches!(
        finished_menu_work(recipient),
        Some(WorkResult::UnscheduledWayOut)
    )
}

const fn finished_menu_work(recipient: OpeningRecipient) -> Option<WorkResult> {
    match recipient {
        OpeningRecipient::Title(stage) => Some(title_work(CutEnd::Finished, stage)),
        OpeningRecipient::FileSelect(stage) => Some(file_work(FrameOfWork::Ends, stage.way_out())),
        OpeningRecipient::PowerOn
        | OpeningRecipient::Intro(_)
        | OpeningRecipient::Options(_)
        | OpeningRecipient::FlightToCeres
        | OpeningRecipient::Outside(_) => None,
    }
}

const fn file_work(work: FrameOfWork, exit: Option<file_select::WayOut>) -> WorkResult {
    match (work, exit) {
        (_, Some(file_select::WayOut::OptionsBegin)) => WorkResult::WayOut(ModeEnd::OptionsReady),
        (
            _,
            Some(
                file_select::WayOut::CopyBegins
                | file_select::WayOut::ClearBegins
                | file_select::WayOut::TitleReturns,
            ),
        ) => WorkResult::UnscheduledWayOut,
        (FrameOfWork::Ends, None) => WorkResult::Ended,
        (FrameOfWork::GoesOn, None) => WorkResult::Open,
    }
}

const fn complete_work(end: Option<ModeEnd>) -> WorkResult {
    match end {
        Some(destination) => WorkResult::WayOut(destination),
        None => WorkResult::Ended,
    }
}

const fn options_work(way_out: Option<options::WayOut>) -> WorkResult {
    match way_out {
        Some(_) => WorkResult::UnscheduledWayOut,
        None => WorkResult::Ended,
    }
}

const fn load_work(ended: LoadWorkEnd) -> WorkResult {
    match ended {
        LoadWorkEnd::Ended => WorkResult::Ended,
        LoadWorkEnd::NoWork => WorkResult::Open,
    }
}
