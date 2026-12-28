use super::{
    Answers, Cartridge, Fault, FrameClock, FrameInput, FrameReport, Screen, ScreenOutput, Screens,
    Session, Sound, State, finished,
};
use flow::modes::{
    BootProgress, Mode, ModeEnd, OpeningCut, OpeningCutFailure, OpeningCutRefusal, OpeningEvent,
    OpeningMusicContext, OpeningMusicState, OpeningRecipient, OpeningSceneWork, OpeningWorkReport,
    take_opening_cut,
};
use scenes::boot::{Outcome, PowerOnFrame};
use scenes::menu::FrameEnd;

impl Screens {
    pub(super) fn retiring_options(&self) -> bool {
        self.opening.pass() == flow::modes::OpeningMusicPass::AwaitingDispatchEnd
    }

    fn can_step_opening(&self) -> bool {
        match &self.screen {
            Screen::SavedArrival(_) => self.retiring_options(),
            Screen::Intro(intro) => {
                intro.scene.intro.stage != scenes::intro::state::IntroStage::Done
                    || self.opening.pending_end() == Some(ModeEnd::IntroFinished)
            }
            Screen::Title(_) | Screen::FileSelect(_) | Screen::Options(_) => true,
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

impl State {
    pub(super) fn step_report(
        self,
        (clock, end): (Option<FrameClock>, FrameInput),
        context: &Session<'_>,
        answers: &impl Answers,
    ) -> Result<Stepped, Fault> {
        let retiring_options = self.is_retiring_options();
        let mut producing = Producing {
            state: self,
            output: ScreenOutput {
                clock,
                ..ScreenOutput::default()
            },
        };
        let (recipient, mut opening) = match &mut producing.state {
            Self::PowerOn(_) => Ok((OpeningRecipient::PowerOn, OpeningMusicState::POWER_ON)),
            Self::Screens(screens) if !screens.can_step_opening() => Err(Fault::ModeEnd),
            Self::Screens(screens) => Ok((
                screens.recipient(),
                std::mem::replace(&mut screens.opening, OpeningMusicState::POWER_ON),
            )),
        }?;
        if let Self::Screens(screens) = &mut producing.state
            && matches!(recipient, OpeningRecipient::Options(_))
        {
            screens.screen.admit_options(answers)?;
        }
        let cut = OpeningCut {
            recipient,
            frames: end.work,
            intro: answers.intro_timing(),
            work: end.work_end,
            load: end.load,
        };
        let bank = OpeningMusicContext {
            bank: &context.content.music,
            demo: sound::DemoPlayback::Inactive,
        };
        let music = take_opening_cut(&mut opening, cut, bank, |work| {
            producing.produce((work, end), (context, answers))
        })
        .map_err(|failure| match failure {
            OpeningCutFailure::Scene(fault) => fault,
            OpeningCutFailure::Opening(reason) => opening_fault(reason, recipient, end.work),
        })?;
        let ceres_flight = music.events.iter().find_map(flight_handoff);
        let draws = if retiring_options || matches!(recipient, OpeningRecipient::Options(_)) {
            finished(end.work)
        } else {
            producing.output.draws
        };
        producing.settle(opening, end.work, draws)?;
        let Producing { state, output } = producing;
        Ok(Stepped {
            state,
            clock: output.clock,
            report: FrameReport {
                intro_picture: output.intro_picture,
                cartridge_boot: None,
                cartridge_work: None,
                sounds: output.sounds,
                discovery: output.discovery,
                ceres_flight,
                music,
            },
        })
    }

    fn is_retiring_options(&self) -> bool {
        matches!(self, Self::Screens(screens) if screens.retiring_options())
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

pub(super) struct Stepped {
    pub state: State,
    pub clock: Option<FrameClock>,
    pub report: FrameReport,
}

struct Producing {
    state: State,
    output: ScreenOutput,
}

impl Producing {
    fn produce(
        &mut self,
        (work, end): (&OpeningSceneWork, FrameInput),
        (context, answers): (&Session<'_>, &impl Answers),
    ) -> Result<OpeningWorkReport, Fault> {
        let rules = context.rules;
        match (&mut self.state, work) {
            (State::PowerOn(boot), &OpeningSceneWork::PowerOn(completion)) => {
                let frame = PowerOnFrame {
                    work: completion,
                    upload: end.upload,
                };
                let outcome = scenes::boot::step(rules.power_on, *boot, frame);
                Ok(OpeningWorkReport::PowerOn(self.apply_boot(outcome)))
            }
            (State::PowerOn(_), _) => Err(Fault::ModeEnd),
            (State::Screens(screens), offered) => match (&mut screens.screen, offered) {
                (Screen::Title(state), OpeningSceneWork::Title(frame)) => {
                    let report = scenes::title::end_frame(*state, rules.title, frame)
                        .map_err(|_| Fault::TitleLeft)?;
                    *state = report.state;
                    self.output.title_drawn(frame, &report.music);
                    Ok(OpeningWorkReport::Title(report))
                }
                (screen, &OpeningSceneWork::FileSelect(pressed)) => screen.select(
                    FrameEnd::OneFinished(pressed),
                    (rules.file_select, answers),
                    &mut self.output,
                ),
                (screen, &OpeningSceneWork::Options(frame)) => screen
                    .options(frame, &mut self.output)
                    .map(OpeningWorkReport::Options),
                (Screen::Options(options), OpeningSceneWork::OptionsLoad) => {
                    Ok(OpeningWorkReport::OptionsLoad(
                        scenes::options::end_load_work(&mut options.menu),
                    ))
                }
                (Screen::Intro(intro), OpeningSceneWork::Intro { permissions, music }) => intro
                    .advance_timing(
                        (end.work, *permissions, music),
                        (context, answers),
                        &mut self.output,
                    )
                    .map(OpeningWorkReport::Intro),
                _ => Err(Fault::ModeEnd),
            },
        }
    }

    fn apply_boot(&mut self, outcome: Outcome) -> BootProgress {
        match outcome {
            Outcome::PowerOn(next) => {
                self.state = State::PowerOn(next);
                BootProgress::Running
            }
            Outcome::TitleBegins { screen, frames } => {
                self.state = State::Screens(self.output.start_title(screen, frames));
                BootProgress::Settled
            }
        }
    }

    fn settle(
        &mut self,
        opening: OpeningMusicState,
        work: FrameEnd,
        draws: u16,
    ) -> Result<(), Fault> {
        if let State::Screens(screens) = &mut self.state {
            screens.reopen(opening);
            self.output.advance_clock(work, draws)?;
        }
        Ok(())
    }
}

impl Screens {
    fn reopen(&mut self, opening: OpeningMusicState) {
        self.opening = opening;
    }
}

impl ScreenOutput {
    const fn start_title(
        &mut self,
        screen: render::light::ScreenLight,
        scenes::boot::FinishedFrames(frames): scenes::boot::FinishedFrames,
    ) -> Screens {
        let sequence = shared_random::power_on_random_reset();
        self.clock = Some(FrameClock::opening(frames, sequence));
        Screens::settled(screen)
    }

    fn title_drawn(&mut self, &frame: &FrameEnd, music: &[sound::MusicRequest]) {
        self.record_draws(finished(frame));
        self.sounds.extend(music.iter().cloned().map(Sound::Music));
    }

    fn advance_clock(&mut self, work: FrameEnd, draws: u16) -> Result<(), Fault> {
        let current = self.clock.ok_or(Fault::CheckpointContent)?;
        self.clock = Some(current.after_opening(finished(work), draws));
        Ok(())
    }
}

fn flight_handoff(event: &OpeningEvent) -> Option<flow::modes::HandOn<()>> {
    if let OpeningEvent::Admitted(handoff) = event
        && handoff.owner == Mode::FlightToCeres
    {
        Some(handoff.clone())
    } else {
        None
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
