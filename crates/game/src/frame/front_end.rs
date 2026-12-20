use super::{
    Answers, Cartridge, Fault, FrameClock, FrameInput, FrameReport, Screen, ScreenOutput, Screens,
    Session, Sound, State, finished,
};
use flow::modes::{
    Mode, ModeEnd, OpeningCut, OpeningCutRefusal, OpeningEvent, OpeningMusicContext,
    OpeningMusicState, OpeningRecipient, OpeningSceneWork, OpeningWorkReport, take_opening_cut,
};
use scenes::boot::{Outcome, PowerOnFrame};
use scenes::menu::FrameEnd;

impl Screens {
    pub(super) fn retiring_options(&self) -> bool {
        self.opening.pass() == flow::modes::OpeningMusicPass::AwaitingDispatchEnd
    }

    fn still_open(&self) -> bool {
        match &self.screen {
            Screen::SavedArrival(_) => self.retiring_options(),
            Screen::Intro(intro)
                if intro.scene.intro.stage == scenes::intro::state::IntroStage::Done =>
            {
                self.opening.pending_end() == Some(ModeEnd::IntroFinished)
            }
            Screen::Title(_) | Screen::FileSelect(_) | Screen::Options(_) | Screen::Intro(_) => {
                true
            }
        }
    }

    pub(super) fn recipient(&self) -> OpeningRecipient {
        match &self.screen {
            Screen::Title(title) => OpeningRecipient::from_title(*title),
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
            clock: *clock,
            ..ScreenOutput::default()
        };
        let retiring_options = matches!(self, Self::Screens(screens) if screens.retiring_options());
        let (recipient, mut opening) = match self {
            Self::PowerOn(_) => (OpeningRecipient::PowerOn, OpeningMusicState::POWER_ON),
            Self::Screens(screens) if !screens.still_open() => return Err(Fault::ModeEnd),
            Self::Screens(screens) => (
                screens.recipient(),
                std::mem::replace(&mut screens.opening, OpeningMusicState::POWER_ON),
            ),
        };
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
        let mut refused = None;
        let music = take_opening_cut(&mut opening, cut, bank, |work| {
            let result = self.produce((work, end), (context, answers), &mut output);
            refused = result.as_ref().err().copied();
            result.map_err(|_| OpeningCutRefusal::SceneCoverage)
        })
        .map_err(|reason| opening_fault(reason, recipient, end.work, refused))?;
        let ceres_flight = music.events.iter().find_map(flight_handoff);
        if retiring_options || matches!(recipient, OpeningRecipient::Options(_)) {
            output.draws = finished(end.work);
        }
        if let Self::Screens(screens) = self {
            screens.opening = opening;
            *clock = Some(output.next_clock(end.work)?);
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
        use OpeningSceneWork as Work;
        use OpeningWorkReport as Report;
        let rules = context.rules;
        if let (Self::PowerOn(boot), Work::PowerOn(completion)) = (&*self, work) {
            let frame = PowerOnFrame {
                work: *completion,
                upload: end.upload,
            };
            let outcome = scenes::boot::step(rules.power_on, boot.model, frame);
            let event = self.apply_boot(outcome, answers, output)?;
            return Ok(Report::PowerOn(event));
        }
        let Self::Screens(screens) = self else {
            return Err(Fault::ModeEnd);
        };
        match (&mut screens.screen, work) {
            (Screen::Title(state), Work::Title(frame)) => {
                let report = scenes::title::end_frame(*state, rules.title, frame)
                    .map_err(|_| Fault::TitleLeft)?;
                *state = report.state;
                output.draws = output.draws.wrapping_add(finished(*frame));
                output
                    .sounds
                    .extend(report.music.iter().cloned().map(Sound::Music));
                Ok(Report::Title(report))
            }
            (screen, Work::FileSelect(pressed)) => screen.select(
                FrameEnd::OneFinished(*pressed),
                (rules.file_select, answers),
                output,
            ),
            (screen, Work::Options(frame)) => screen.options(*frame, output),
            (Screen::Options(options), Work::OptionsLoad) => Ok(Report::OptionsLoad(
                scenes::options::end_load_work(&mut options.menu),
            )),
            (Screen::Intro(intro), Work::Intro { permissions, music }) => intro
                .advance_timing((end.work, *permissions, music), (context, answers), output)
                .map(Report::Intro),
            _ => Err(Fault::ModeEnd),
        }
    }

    fn apply_boot(
        &mut self,
        outcome: Outcome,
        answers: &impl Answers,
        output: &mut ScreenOutput,
    ) -> Result<Option<ModeEnd>, Fault> {
        let Self::PowerOn(boot) = self else {
            return Err(Fault::ModeEnd);
        };
        match outcome {
            Outcome::PowerOn(model) => {
                boot.model = model;
                Ok(None)
            }
            Outcome::TitleBegins => {
                output.clock = Some(FrameClock::opening(
                    boot.model.frames.0,
                    answers.settled_random(),
                ));
                *self = Self::Screens(Screens::settled(*boot));
                Ok(Some(ModeEnd::BootSettled))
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
    fn next_clock(&self, work: FrameEnd) -> Result<FrameClock, Fault> {
        let current = self.clock.ok_or(Fault::CheckpointContent)?;
        Ok(current.after_opening(finished(work), self.draws))
    }
}

fn flight_handoff(event: &OpeningEvent) -> Option<flow::modes::HandOn<()>> {
    if let OpeningEvent::Admitted(handoff) = event
        && handoff.owner == Mode::FlightToCeres
    {
        return Some(handoff.clone());
    }
    None
}

fn opening_fault(
    reason: OpeningCutRefusal,
    recipient: OpeningRecipient,
    frame: FrameEnd,
    refused: Option<Fault>,
) -> Fault {
    if let Some(fault) = refused {
        return fault;
    }
    if let OpeningCutRefusal::IntroCoverage(coverage) = reason {
        return Fault::IntroCoverage(coverage);
    }
    if reason == OpeningCutRefusal::SceneWayOut && matches!(recipient, OpeningRecipient::Title(_)) {
        return Fault::TitleLeft;
    }
    if matches!(
        reason,
        OpeningCutRefusal::SceneWayOut | OpeningCutRefusal::TimingCoverage
    ) && matches!(frame, FrameEnd::TwoFinished(_))
    {
        return Fault::TwoFinished;
    }
    Fault::Opening(reason)
}
