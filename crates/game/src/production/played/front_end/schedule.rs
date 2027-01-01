use super::{
    Answers, Cartridge, Fault, FrameInput, FrameReport, FrameStep, Producing, Screen, ScreenOutput,
    Screens, Session, Sound, State, finished, frame,
};
use flow::modes::{
    BootProgress, Mode, ModeEnd, OpeningCut, OpeningCutFailure, OpeningCutRefusal, OpeningEvent,
    OpeningMusicContext, OpeningMusicState, OpeningRecipient, OpeningSceneWork, OpeningWorkReport,
    take_opening_cut,
};
use scenes::boot::{Outcome, PowerOnFrame};
use scenes::menu::FrameEnd;

pub(super) fn menu_memory(menu: save_files::MenuInspection) -> scenes::file_select::SaveMemory {
    match menu {
        save_files::MenuInspection::Uninspected => scenes::file_select::SaveMemory {
            files: types::Set::default(),
            last_chosen: None,
        },
        save_files::MenuInspection::Inspected { valid, cursor } => {
            scenes::file_select::SaveMemory {
                files: valid,
                last_chosen: Some(cursor),
            }
        }
    }
}

impl FrameStep {
    const fn advance_clock(&mut self, clock: frame::State) {
        self.clock = Some(clock);
    }
}

impl Screens<OpeningMusicState> {
    fn resume_opening(&mut self, opening: OpeningMusicState) {
        self.opening = opening;
    }

    fn show_title(&mut self, title: scenes::title::TitleState) {
        self.screen = Screen::Title(title);
    }

    pub(super) fn is_retiring_options(&self) -> bool {
        self.opening.pass() == flow::modes::OpeningMusicPass::AwaitingDispatchEnd
    }

    fn can_step_opening(&self) -> bool {
        match &self.screen {
            Screen::SavedArrival(_) => self.is_retiring_options(),
            Screen::Intro(intro) => {
                intro.scene.intro.stage != scenes::intro::state::IntroStage::Done
                    || self.opening.pending_end() == Some(ModeEnd::IntroFinished)
            }
            Screen::Title(_) | Screen::FileSelect(_) | Screen::Options(_) => true,
        }
    }

    fn take_opening(&mut self) -> Result<TakenOpening, Fault> {
        if self.can_step_opening() {
            Ok(TakenOpening {
                recipient: self.recipient(),
                opening: std::mem::replace(&mut self.opening, OpeningMusicState::POWER_ON),
            })
        } else {
            Err(Fault::ModeEnd)
        }
    }

    pub(super) fn recipient(&self) -> OpeningRecipient {
        match &self.screen {
            &Screen::Title(title) => OpeningRecipient::from_title(title),
            Screen::FileSelect(file) => OpeningRecipient::from_file_select(file.menu),
            Screen::Options(options) => OpeningRecipient::Options(options.menu.stage),
            Screen::Intro(intro) => OpeningRecipient::Intro(intro.publication()),
            Screen::SavedArrival(_) => OpeningRecipient::Outside(Mode::Arrival),
        }
    }
}

impl State<OpeningMusicState> {
    pub(super) fn step_report(
        &mut self,
        frame: &mut FrameStep,
        context: &Session<'_>,
        answers: &Answers,
    ) -> Result<FrameReport, Fault> {
        let end = frame.end;
        let mut output = ScreenOutput::starting(frame.clock);
        let retiring_options =
            matches!(self, Self::Screens(screens) if screens.is_retiring_options());
        let TakenOpening {
            recipient,
            mut opening,
        } = self.begin_step(answers)?;
        let cut = opening_cut(recipient, end, context.intro_timing);
        let mut turn = Producing {
            context: *context,
            answers,
            end,
            output: &mut output,
        };
        let music = take_opening_cut(
            &mut opening,
            cut,
            quiet_music(&context.content.music),
            |work| self.produce(work, &mut turn),
        )
        .map_err(|failure| cut_fault(failure, recipient, end.work))?;
        let ceres_flight = music.events.iter().find_map(flight_handoff);
        let draws = if retiring_options || matches!(recipient, OpeningRecipient::Options(_)) {
            finished(end.work)
        } else {
            output.draws
        };
        if let Self::Screens(screens) = self {
            screens.resume_opening(opening);
            frame.advance_clock(output.next_clock(end.work, draws)?);
        }
        Ok(output.report(ceres_flight, music))
    }

    fn begin_step(&mut self, answers: &Answers) -> Result<TakenOpening, Fault> {
        let taken = self.take_opening()?;
        if let (Self::Screens(screens), OpeningRecipient::Options(_)) = (self, &taken.recipient) {
            screens.screen.admit_options(answers)?;
        }
        Ok(taken)
    }

    fn take_opening(&mut self) -> Result<TakenOpening, Fault> {
        match self {
            Self::PowerOn(_) => Ok(TakenOpening {
                recipient: OpeningRecipient::PowerOn,
                opening: OpeningMusicState::POWER_ON,
            }),
            Self::Screens(screens) => screens.take_opening(),
        }
    }

    fn produce(
        &mut self,
        work: &OpeningSceneWork,
        turn: &mut Producing<'_>,
    ) -> Result<OpeningWorkReport, Fault> {
        if let (&Self::PowerOn(boot), &OpeningSceneWork::PowerOn(completion)) = (&*self, work) {
            return Ok(self.power_on_work(boot, completion, turn));
        }
        match (self, work) {
            (Self::PowerOn(_), _) => Err(Fault::ModeEnd),
            (Self::Screens(screens), offered) => match (&mut screens.screen, offered) {
                (Screen::Title(state), OpeningSceneWork::Title(frame)) => {
                    let report =
                        scenes::title::end_frame(*state, turn.context.rules.screens.title, frame)
                            .map_err(|_| Fault::TitleLeft)?;
                    screens.show_title(report.state);
                    turn.output.title_drawn(frame, &report.music);
                    Ok(OpeningWorkReport::Title(report))
                }
                (screen, &OpeningSceneWork::FileSelect(pressed)) => {
                    screen.select(FrameEnd::OneFinished(pressed), turn)
                }
                (screen, &OpeningSceneWork::Options(frame)) => screen
                    .options(frame, turn.output)
                    .map(OpeningWorkReport::Options),
                (Screen::Options(options), OpeningSceneWork::OptionsLoad) => {
                    Ok(OpeningWorkReport::OptionsLoad(options.menu.end_load_work()))
                }
                (Screen::Intro(intro), OpeningSceneWork::Intro { permissions, music }) => intro
                    .advance_timing(*permissions, music, turn)
                    .map(OpeningWorkReport::Intro),
                _ => Err(Fault::ModeEnd),
            },
        }
    }

    fn power_on_work(
        &mut self,
        boot: scenes::boot::PowerOnState,
        completion: scenes::cut::CutEnd,
        turn: &mut Producing<'_>,
    ) -> OpeningWorkReport {
        OpeningWorkReport::PowerOn(self.apply_boot(
            scenes::boot::step(
                turn.context.rules.screens.power_on,
                boot,
                PowerOnFrame {
                    work: completion,
                    upload: turn.end.upload,
                },
            ),
            turn.output,
        ))
    }

    fn apply_boot(&mut self, outcome: Outcome, output: &mut ScreenOutput) -> BootProgress {
        match outcome {
            Outcome::PowerOn(next) => {
                *self = Self::PowerOn(next);
                BootProgress::Running
            }
            Outcome::TitleBegins { screen, frames } => {
                *self = Self::Screens(output.start_title(screen, frames));
                BootProgress::Settled
            }
        }
    }

    pub(super) fn finish_boot(
        &self,
        next: &Self,
        cartridge: &mut Cartridge,
        format: &crate::exact::save_files::Format,
    ) -> Result<Option<::save_files::BootReport>, Fault> {
        match (self, next) {
            (Self::PowerOn(_), Self::Screens(_)) => cartridge.boot(format).map(Some),
            _ => Ok(None),
        }
    }
}

struct TakenOpening {
    recipient: OpeningRecipient,
    opening: OpeningMusicState,
}

const fn opening_cut(
    recipient: OpeningRecipient,
    end: FrameInput,
    intro: flow::modes::IntroCutTiming,
) -> OpeningCut {
    OpeningCut {
        recipient,
        frames: end.work,
        intro,
        work: end.work_end,
        load: end.load,
    }
}

const fn quiet_music(bank: &sound::MusicBank) -> OpeningMusicContext<'_> {
    OpeningMusicContext {
        bank,
        demo: sound::DemoPlayback::Inactive,
    }
}

impl ScreenOutput {
    fn starting(clock: Option<frame::State>) -> Self {
        Self {
            clock,
            ..Self::default()
        }
    }

    fn report(
        self,
        ceres_flight: Option<flow::modes::HandOn<()>>,
        music: flow::modes::OpeningCutReport,
    ) -> FrameReport {
        FrameReport {
            intro_picture: self.intro_picture,
            cartridge_boot: None,
            cartridge_work: None,
            sounds: self.sounds,
            discovery: self.discovery,
            ceres_flight,
            music,
        }
    }

    const fn start_title(
        &mut self,
        screen: render::light::ScreenLight,
        scenes::boot::FinishedFrames(frames): scenes::boot::FinishedFrames,
    ) -> Screens<OpeningMusicState> {
        let sequence = shared_random::power_on_sequence();
        self.clock = Some(frame::State::opening(frames, sequence));
        Screens::settled(screen)
    }

    fn title_drawn(&mut self, &frame: &FrameEnd, music: &[sound::MusicRequest]) {
        self.record_draws(finished(frame));
        self.sounds.extend(music.iter().cloned().map(Sound::Music));
    }

    fn next_clock(&self, work: FrameEnd, draws: u16) -> Result<frame::State, Fault> {
        let current = self.clock.ok_or(Fault::CheckpointContent)?;
        Ok(current.after_opening(finished(work), draws))
    }
}

fn flight_handoff(event: &OpeningEvent) -> Option<flow::modes::HandOn<()>> {
    let OpeningEvent::Admitted(handoff) = event else {
        return None;
    };
    if handoff.owner == Mode::FlightToCeres {
        Some(handoff.clone())
    } else {
        None
    }
}

const fn cut_fault(
    failure: OpeningCutFailure<Fault>,
    recipient: OpeningRecipient,
    frame: FrameEnd,
) -> Fault {
    match failure {
        OpeningCutFailure::Scene(fault) => fault,
        OpeningCutFailure::Opening(reason) => opening_fault(reason, recipient, frame),
    }
}

const fn opening_fault(
    reason: OpeningCutRefusal,
    recipient: OpeningRecipient,
    frame: FrameEnd,
) -> Fault {
    match (reason, recipient, frame) {
        (OpeningCutRefusal::IntroCoverage(coverage), _, _) => Fault::IntroCoverage(coverage),
        (OpeningCutRefusal::SceneWayOut, OpeningRecipient::Title(_), _) => Fault::TitleLeft,
        (
            OpeningCutRefusal::SceneWayOut | OpeningCutRefusal::TimingCoverage,
            _,
            FrameEnd::TwoFinished(_),
        ) => Fault::TwoFinished,
        _ => Fault::Opening(reason),
    }
}
