use super::{
    Answers, Content, Fault, FileStart, FrameInput, FrameReport, Rules, Screen, Session, State,
};
use crate::exact::save_files::{Format, writable};
use crate::production::save_files::{Input, Receipt, advance, image, power_on};
use ::save_files::{BatteryImage, PendingAction, ReadReceipt, RunSnapshot, SaveFilesState};
use player::appearance::{PulseObservations, SoundsWaiting};
use save_files::{
    BootReport, ChoiceStage, FileSelectFrame, FrameOfWork, SaveFiles, SaveWork, file_begins,
};
use scenes::cut::CutEnd;
use scenes::file_select::FileSelectStage;
use scenes::file_select::MenuPhase;
use shared_random::RandomSequence;
use types::file_select::Slot;
use types::{ControllerButton, Set};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cartridge {
    pub state: SaveFilesState,
    files: Set<Slot>,
    cursor: Option<Slot>,
}

impl Cartridge {
    #[must_use]
    pub fn power_on(format: &Format, battery: &BatteryImage) -> Self {
        Self {
            state: power_on(format, battery),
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
            settings: run.profile.settings,
            actor: super::ActorFile::from(&run.profile),
            begins: file_begins(run.restart.destination)?,
        })
    }

    pub fn into_shaft_save(
        self,
        room: &crate::production::played::State,
        location: (types::Area, types::StationId),
    ) -> Result<
        (
            SaveFilesState,
            crate::production::played::save_snapshot::Capture,
        ),
        Fault,
    > {
        let selected = self.started().ok_or(Fault::FileUnstarted)?;
        if self.state.active.is_none() || self.state.pending != PendingAction::Idle {
            return Err(Fault::CartridgeReceipt);
        }
        let capture = crate::production::played::save_snapshot::capture(selected, room, location)
            .ok_or(Fault::CartridgeReceipt)?;
        Ok((self.state, capture))
    }

    pub fn frame_end(
        &mut self,
        format: &Format,
        frame: FrameOfWork,
        cut: CutEnd,
    ) -> Result<(), Fault> {
        let mut owner = SaveFiles::new(format.clone(), self.state.clone());
        if self.state.pending != PendingAction::Idle {
            return self.continue_pending(owner, cut);
        }
        let work = owner
            .frame_of_work(frame)
            .map_err(|refusal| Fault::Cartridge(refusal.into()))?;
        if let (SaveWork::Saved, Some(run)) = (&work, &owner.state.run) {
            writable(&run.profile).map_err(|button| Fault::Cartridge(button.into()))?;
        }
        self.state = match (work, cut) {
            (SaveWork::Nothing, _) => return Ok(()),
            (SaveWork::Inspected(_) | SaveWork::SettingsFollowed, CutEnd::Unfinished) => {
                return Err(Fault::CartridgeReceipt);
            }
            (SaveWork::Inspected(report), CutEnd::Finished) => {
                self.files = inspected_files(report.receipts);
                self.cursor = Some(report.cursor);
                owner.state
            }
            (
                SaveWork::Started(_) | SaveWork::Saved | SaveWork::SettingsFollowed,
                CutEnd::Finished,
            ) => owner.state,
            (SaveWork::Started(_), CutEnd::Unfinished) => {
                let slot = owner.state.active.ok_or(Fault::CartridgeReceipt)?;
                let mut first = SaveFiles::new(format.clone(), self.state.clone());
                first
                    .choose_file(slot, ChoiceStage::SelectionWritten)
                    .map_err(|refusal| Fault::Cartridge(refusal.into()))?;
                first.state
            }
            (SaveWork::Saved, CutEnd::Unfinished) => self.payload_only(owner.state)?,
        };
        Ok(())
    }

    fn continue_pending(&mut self, mut owner: SaveFiles<Format>, cut: CutEnd) -> Result<(), Fault> {
        if !cut.is_unfinished() {
            owner
                .complete_pending()
                .map_err(|refusal| Fault::Cartridge(refusal.into()))?;
            self.state = owner.state;
        }
        Ok(())
    }

    fn payload_only(&self, mut saved: SaveFilesState) -> Result<SaveFilesState, Fault> {
        let slot = saved.active.ok_or(Fault::CartridgeReceipt)?;
        let before = &self.state.cartridge.slots[slot];
        let record = &mut saved.cartridge.slots[slot];
        let pair = record.primary;
        record.primary = before.primary;
        record.mirror = before.mirror;
        saved.pending = PendingAction::Write { slot, pair };
        Ok(saved)
    }
}

fn inspected_files(receipts: Vec<ReadReceipt>) -> Set<Slot> {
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
    match (&before.screen, &after.screen) {
        (Screen::FileSelect(file), next) => {
            let FileSelectStage::Menu(_) = file.menu.stage else {
                return None;
            };
            let chosen = confirming(next).filter(|_| confirming(&before.screen).is_none());
            Some(FrameOfWork::FileSelect(FileSelectFrame::Menu(chosen)))
        }
        (Screen::Options(_), Screen::Options(options)) => {
            Some(FrameOfWork::Options(options.menu.settings))
        }
        (Screen::Options(_), Screen::Intro(intro)) => {
            Some(FrameOfWork::Options(intro.actors.entry.settings))
        }
        (Screen::Options(_), Screen::Title(_) | Screen::FileSelect(_))
        | (Screen::Title(_) | Screen::Intro(_), _) => None,
    }
}

pub trait Platform {
    fn intro_timing(&self) -> super::IntroTiming;
    fn sounds_waiting(&self) -> player::appearance::SoundsWaiting;
    fn hurt(&self) -> Option<player::appearance::PulseObservations>;
    fn settled_random(&self) -> RandomSequence;
    fn music(&self) -> Option<sound::MusicReply>;
}

struct LiveAnswers<'a, P> {
    cartridge: &'a Cartridge,
    platform: &'a P,
    pressed: Set<ControllerButton>,
}

impl<P> scenes::file_select::SaveMemory for LiveAnswers<'_, P> {
    fn files(&self) -> Set<Slot> {
        self.cartridge.files
    }

    fn last_chosen(&self) -> Option<Slot> {
        self.cartridge.cursor
    }
}

impl<P: Platform> Answers for LiveAnswers<'_, P> {
    fn intro_timing(&self) -> super::IntroTiming {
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

    fn music(&self) -> Option<sound::MusicReply> {
        self.platform.music()
    }

    fn file(&self) -> Option<FileStart> {
        self.cartridge.file_start()
    }
}

pub struct CartridgeFrame<'a, P> {
    pub end: FrameInput,
    pub in_flight: Set<ControllerButton>,
    pub rules: &'a Rules,
    pub content: &'a Content,
    pub platform: &'a P,
}

impl State {
    pub fn step_with_cartridge(
        &mut self,
        cartridge: &mut Cartridge,
        format: &Format,
        frame: &CartridgeFrame<'_, impl Platform>,
    ) -> Result<Vec<super::Sound>, Fault> {
        self.step_with_cartridge_report(cartridge, format, frame)
            .map(|report| report.sounds)
    }

    pub fn step_with_cartridge_report(
        &mut self,
        cartridge: &mut Cartridge,
        format: &Format,
        frame: &CartridgeFrame<'_, impl Platform>,
    ) -> Result<FrameReport, Fault> {
        let mut next = self.clone();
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
        let report = next.step_report(frame.end, &session, &answers)?;
        let ran = if !cut.is_unfinished() {
            after_screen(self, &next)
        } else if reports_at_its_end(self) {
            let mut ahead = self.clone();
            let ending = FrameInput {
                work: scenes::menu::FrameEnd::OneFinished(frame.in_flight),
                ..frame.end
            };
            ahead.step(ending, &session, &answers)?;
            after_screen(self, &ahead)
        } else {
            None
        };
        if let Some(work) = ran {
            save.frame_end(format, work, cut)?;
        }
        *self = next;
        *cartridge = save;
        Ok(report)
    }
}
