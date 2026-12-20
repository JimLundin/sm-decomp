use super::{
    Answers, Content, Fault, FileStart, FrameClock, FrameInput, FrameReport, Rules, Screen,
    Session, State,
};
use crate::exact::save_files::{Format, writable};
use crate::production::save_files::{Input, Receipt, advance, image, power_on};
use ::save_files::{BatteryImage, PendingAction, ReadReceipt, RunSnapshot, SaveFilesState};
use player::appearance::{PulseObservations, SoundsWaiting};
use save_files::{
    BootReport, FileSelectFrame, FrameOfWork, Refusal, SaveFiles, SaveFrameEnd, SaveWork,
    file_begins,
};
use scenes::cut::CutEnd;
use scenes::file_select::FileSelectStage;
use scenes::file_select::MenuPhase;
use shared_random::RandomSequence;
use types::file_select::Slot;
use types::{ControllerButton, Set};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Cartridge {
    pub state: SaveFilesState,
    files: Set<Slot>,
    cursor: Option<Slot>,
}

impl Cartridge {
    #[must_use]
    pub fn power_on(format: &Format, battery: &BatteryImage) -> Self {
        Self::from_saved_state(power_on(format, battery))
    }

    #[must_use]
    pub fn from_saved_state(state: SaveFilesState) -> Self {
        Self {
            state,
            files: Set::default(),
            cursor: None,
        }
    }

    pub fn boot(&mut self, format: &Format) -> Result<BootReport, Fault> {
        let Receipt::Boot(report) = advance(&mut self.state, format, Input::Boot)
            .map(|output| output.receipt)
            .map_err(Fault::Cartridge)?
        else {
            return Err(Fault::CartridgeReceipt);
        };
        Ok(report)
    }

    #[must_use]
    pub fn image(&self, format: &Format) -> BatteryImage {
        image(format, &self.state)
    }

    #[must_use]
    pub const fn started(&self) -> Option<&RunSnapshot> {
        self.state.run.as_ref()
    }

    #[must_use]
    pub fn file_start(&self) -> Option<FileStart> {
        let run = self.started()?;
        Some(FileStart {
            entry: scenes::options::HandOn {
                file: scenes::options::FileStart::Starts(run.profile.settings),
                run: Box::new(run.clone()),
            },
            begins: file_begins(run.restart.destination)?,
        })
    }

    pub fn capture_shaft_save(
        &self,
        room: (
            &crate::production::played::State,
            &session::progress::Progress,
        ),
        location: (types::Area, types::StationId),
    ) -> Result<crate::production::played::save_snapshot::Capture, Fault> {
        let selected = self.started().ok_or(Fault::FileUnstarted)?;
        if self.state.active.is_none() || self.state.pending != PendingAction::Idle {
            return Err(Fault::CartridgeReceipt);
        }
        let capture = crate::production::played::save_snapshot::capture(selected, room, location)
            .ok_or(Fault::CartridgeReceipt)?;
        Ok(capture)
    }

    pub fn frame_end(
        &mut self,
        format: &Format,
        frame: FrameOfWork,
        cut: CutEnd,
    ) -> Result<(), Fault> {
        self.frame_end_report(format, frame, cut).map(drop)
    }

    pub(in crate::production) fn arrival_published(
        &mut self,
        format: &Format,
    ) -> Result<(FrameOfWork, SaveWork), Fault> {
        let arrival = FrameOfWork::Arrival;
        let receipt = self.frame_end_report(format, arrival, CutEnd::Finished)?;
        Ok((arrival, receipt))
    }

    pub(in crate::production) fn frame_end_report(
        &mut self,
        format: &Format,
        frame: FrameOfWork,
        cut: CutEnd,
    ) -> Result<SaveWork, Fault> {
        let mut owner = SaveFiles::new(format.clone(), self.state.clone());
        let end = match cut {
            CutEnd::Unfinished => SaveFrameEnd::FirstMilestone,
            CutEnd::Finished => SaveFrameEnd::Finished,
        };
        let work = owner.end_frame(frame, end).map_err(cartridge_fault)?;
        if let (SaveWork::PayloadWritten | SaveWork::Saved, Some(run)) = (&work, &owner.state.run) {
            writable(&run.profile).map_err(|button| Fault::Cartridge(button.into()))?;
        }
        if let SaveWork::Inspected(report) = &work {
            self.files = inspected_files(&report.receipts);
            self.cursor = Some(report.cursor);
        }
        self.state = owner.state;
        Ok(work)
    }
}

fn cartridge_fault(refusal: Refusal) -> Fault {
    if refusal == Refusal::UnfinishedFrame {
        Fault::CartridgeReceipt
    } else {
        Fault::Cartridge(refusal.into())
    }
}

fn inspected_files(receipts: &[ReadReceipt]) -> Set<Slot> {
    let mut files = Set::default();
    for receipt in receipts {
        files[receipt.slot] = receipt.is_valid();
    }
    files
}

const fn ahead_of_screen(before: &State) -> Option<FrameOfWork> {
    if let State::Screens(screens) = before
        && let Screen::FileSelect(file) = &screens.screen
        && let FileSelectStage::Loading(step) = file.menu.stage
    {
        Some(FrameOfWork::FileSelect(FileSelectFrame::Loading(step)))
    } else {
        None
    }
}

const fn reports_at_its_end(state: &State) -> bool {
    if let State::Screens(screens) = state
        && let Screen::FileSelect(file) = &screens.screen
    {
        matches!(file.menu.stage, FileSelectStage::Menu(_))
    } else {
        false
    }
}

const fn confirming(screen: &Screen) -> Option<Slot> {
    if let Screen::FileSelect(file) = screen
        && let FileSelectStage::Menu(menu) = file.menu.stage
        && let MenuPhase::Confirming { chosen, .. } = menu.phase
    {
        Some(chosen)
    } else {
        None
    }
}

fn after_screen(before: &State, after: &State) -> Option<FrameOfWork> {
    let (State::Screens(before), State::Screens(after)) = (before, after) else {
        return None;
    };
    if before.retiring_options() {
        return crate::production::scene_mode::options_settings(&after.screen)
            .map(FrameOfWork::Options);
    }
    match (&before.screen, &after.screen) {
        (Screen::FileSelect(file), next) => {
            let FileSelectStage::Menu(_) = file.menu.stage else {
                return None;
            };
            let chosen = confirming(next).filter(|_| confirming(&before.screen).is_none());
            Some(FrameOfWork::FileSelect(FileSelectFrame::Menu(chosen)))
        }
        (Screen::Options(_), next) => {
            crate::production::scene_mode::options_settings(next).map(FrameOfWork::Options)
        }
        (Screen::Title(_) | Screen::Intro(_) | Screen::SavedArrival(_), _) => None,
    }
}

pub trait Platform {
    fn intro_timing(&self) -> flow::modes::IntroCutTiming<'_>;
    fn sounds_waiting(&self) -> player::appearance::SoundsWaiting;
    fn hurt(&self) -> Option<player::appearance::PulseObservations>;
    fn settled_random(&self) -> RandomSequence;
}

struct LiveAnswers<'a, P: ?Sized> {
    cartridge: &'a Cartridge,
    platform: &'a P,
    pressed: Set<ControllerButton>,
}

impl<P: ?Sized> scenes::file_select::SaveMemory for LiveAnswers<'_, P> {
    fn files(&self) -> Set<Slot> {
        self.cartridge.files
    }

    fn last_chosen(&self) -> Option<Slot> {
        self.cartridge.cursor
    }
}

impl<P: Platform + ?Sized> Answers for LiveAnswers<'_, P> {
    fn intro_timing(&self) -> flow::modes::IntroCutTiming<'_> {
        self.platform.intro_timing()
    }
    fn pending_buttons(&self) -> Set<ControllerButton> {
        self.pressed
    }
    fn sounds_waiting(&self) -> SoundsWaiting {
        self.platform.sounds_waiting()
    }
    fn hurt(&self) -> Option<PulseObservations> {
        self.platform.hurt()
    }
    fn settled_random(&self) -> RandomSequence {
        self.platform.settled_random()
    }

    fn file(&self) -> Option<FileStart> {
        self.cartridge.file_start()
    }
}

pub struct CartridgeFrame<'a, P: ?Sized> {
    pub end: FrameInput,
    pub in_flight: Set<ControllerButton>,
    pub rules: &'a Rules,
    pub content: &'a Content,
    pub platform: &'a P,
}

impl State {
    pub fn step_with_cartridge(
        &mut self,
        (cartridge, clock): (&mut Cartridge, &mut Option<FrameClock>),
        format: &Format,
        frame: &CartridgeFrame<'_, impl Platform>,
    ) -> Result<Vec<super::Sound>, Fault> {
        self.step_with_cartridge_report((cartridge, clock), format, frame)
            .map(|report| report.sounds)
    }

    pub fn step_with_cartridge_report<P: Platform + ?Sized>(
        &mut self,
        (cartridge, clock): (&mut Cartridge, &mut Option<FrameClock>),
        format: &Format,
        frame: &CartridgeFrame<'_, P>,
    ) -> Result<FrameReport, Fault> {
        let mut next = self.clone();
        let mut next_clock = *clock;
        let mut save = cartridge.clone();
        let cut = frame.end.work.cut();
        if cut == CutEnd::Finished
            && let Some(work) = ahead_of_screen(self)
        {
            save.frame_end(format, work, CutEnd::Finished)?;
        }
        let answers = LiveAnswers {
            cartridge: &save,
            platform: frame.platform,
            pressed: frame.in_flight,
        };
        let session = Session {
            rules: frame.rules,
            content: frame.content,
        };
        let mut report = next.step_report((&mut next_clock, frame.end), &session, &answers)?;
        let ran = if !cut.is_unfinished() {
            after_screen(self, &next)
        } else if reports_at_its_end(self) {
            let mut ahead = self.clone();
            let ending = FrameInput {
                work: scenes::menu::FrameEnd::OneFinished(frame.in_flight),
                ..frame.end
            };
            let mut ahead_clock = *clock;
            ahead.step_report((&mut ahead_clock, ending), &session, &answers)?;
            after_screen(self, &ahead)
        } else {
            None
        };
        if let Some(work) = ran {
            let receipt = save.frame_end_report(format, work, cut)?;
            report.cartridge_work = Some((work, receipt));
        }
        report.cartridge_boot = self.finish_boot(&next, &mut save, format)?;
        *self = next;
        *clock = next_clock;
        *cartridge = save;
        Ok(report)
    }
}
