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
        &mut self,
        (clock, end): (&mut Option<FrameClock>, FrameInput),
        context: &Session<'_>,
        answers: &impl Answers,
    ) -> Result<FrameReport, Fault> {
        let mut output = ScreenOutput {
            clock: clock.as_ref().copied(),
            ..ScreenOutput::default()
        };
        let retiring_options = matches!(self, Self::Screens(screens) if screens.retiring_options());
        let (recipient, mut opening) = match self {
            Self::PowerOn(_) => Ok((OpeningRecipient::PowerOn, OpeningMusicState::POWER_ON)),
            Self::Screens(screens) if !screens.can_step_opening() => Err(Fault::ModeEnd),
            Self::Screens(screens) => Ok((
                screens.recipient(),
                std::mem::replace(&mut screens.opening, OpeningMusicState::POWER_ON),
            )),
        }?;
        if let Self::Screens(screens) = self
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
            self.produce((work, end), (context, answers), &mut output)
        })
        .map_err(|failure| match failure {
            OpeningCutFailure::Scene(fault) => fault,
            OpeningCutFailure::Opening(reason) => opening_fault(reason, recipient, end.work),
        })?;
        let ceres_flight = music.events.iter().find_map(flight_handoff);
        let draws = if retiring_options || matches!(recipient, OpeningRecipient::Options(_)) {
            finished(end.work)
        } else {
            output.draws
        };
        if let Self::Screens(screens) = self {
            screens.opening = opening;
            *clock = Some(output.next_clock(end.work, draws)?);
        }
        Ok(FrameReport {
            intro_picture: output.intro_picture,
            cartridge_boot: None,
            cartridge_work: None,
            sounds: output.sounds,
            discovery: output.discovery,
            ceres_flight,
            music,
        })
    }

    fn produce(
        &mut self,
        (work, end): (&OpeningSceneWork, FrameInput),
        (context, answers): (&Session<'_>, &impl Answers),
        output: &mut ScreenOutput,
    ) -> Result<OpeningWorkReport, Fault> {
        let rules = context.rules;
        match (&mut *self, work) {
            (Self::PowerOn(boot), &OpeningSceneWork::PowerOn(completion)) => {
                let frame = PowerOnFrame {
                    work: completion,
                    upload: end.upload,
                };
                let outcome = scenes::boot::step(rules.power_on, *boot, frame);
                Ok(OpeningWorkReport::PowerOn(self.apply_boot(outcome, output)))
            }
            (Self::PowerOn(_), _) => Err(Fault::ModeEnd),
            (Self::Screens(screens), offered) => match (&mut screens.screen, offered) {
                (Screen::Title(state), OpeningSceneWork::Title(frame)) => {
                    let report = scenes::title::end_frame(*state, rules.title, frame)
                        .map_err(|_| Fault::TitleLeft)?;
                    *state = report.state;
                    output.title_drawn(frame, &report.music);
                    Ok(OpeningWorkReport::Title(report))
                }
                (screen, &OpeningSceneWork::FileSelect(pressed)) => screen.select(
                    FrameEnd::OneFinished(pressed),
                    (rules.file_select, answers),
                    output,
                ),
                (screen, &OpeningSceneWork::Options(frame)) => screen
                    .options(frame, output)
                    .map(OpeningWorkReport::Options),
                (Screen::Options(options), OpeningSceneWork::OptionsLoad) => {
                    Ok(OpeningWorkReport::OptionsLoad(options.menu.end_load_work()))
                }
                (Screen::Intro(intro), OpeningSceneWork::Intro { permissions, music }) => intro
                    .advance_timing((end.work, *permissions, music), (context, answers), output)
                    .map(OpeningWorkReport::Intro),
                _ => Err(Fault::ModeEnd),
            },
        }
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

    fn next_clock(&self, work: FrameEnd, draws: u16) -> Result<FrameClock, Fault> {
        let current = self.clock.ok_or(Fault::CheckpointContent)?;
        Ok(current.after_opening(finished(work), draws))
    }
}

fn flight_handoff(event: &OpeningEvent) -> Option<flow::modes::HandOn<()>> {
    match event {
        OpeningEvent::Admitted(handoff) => Some(handoff)
            .filter(|offered| offered.owner == Mode::FlightToCeres)
            .cloned(),
        OpeningEvent::Work(_)
        | OpeningEvent::Service(_)
        | OpeningEvent::LoadReturned(_)
        | OpeningEvent::Sample(..)
        | OpeningEvent::Offer { .. }
        | OpeningEvent::Effects(_) => None,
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
