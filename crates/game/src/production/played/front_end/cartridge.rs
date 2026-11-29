use super::{Answers, Content, Fault, FileStart, FrameInput, Rules, Screen, State};
use crate::exact::save_files::{Format, writable};
use crate::production::save_files::{Input, Receipt, advance, image, power_on};
use save_files::{
    BootReport, ChoiceStage, FileSelectFrame, FrameOfWork, SaveFiles, SaveWork, file_begins,
};
use types::file_select::{FileSelectStage, MenuPhase, Slot};
use types::save_files::{BatteryImage, PendingAction, RunSnapshot, SaveFilesState};
use types::{ControllerButton, RandomSequence, Set};

/// Cartridge state carried through the screens and into the run they start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cartridge {
    /// Complete battery-backed owner, including any interrupted publication and the started run.
    pub state: SaveFilesState,
    files: Set<Slot>,
    cursor: Option<Slot>,
}

impl Cartridge {
    /// The platform supplies one initial battery image at power-on.
    #[must_use]
    pub fn power_on(format: &Format, battery: &BatteryImage) -> Self {
        Self {
            state: power_on(format, battery),
            files: Set::default(),
            cursor: None,
        }
    }

    /// The cartridge diagnostic has finished and startup scans the files.
    ///
    /// # Errors
    /// A pending file action prevents a new scan.
    pub fn boot(&mut self, format: &Format) -> Result<BootReport, Fault> {
        let Receipt::Boot(report) = advance(&mut self.state, format, Input::Boot)
            .map(|output| output.receipt)
            .map_err(Fault::Cartridge)?
        else {
            return Err(Fault::CartridgeReceipt);
        };
        Ok(report)
    }

    /// The complete platform battery at this cut.
    #[must_use]
    pub fn image(&self, format: &Format) -> BatteryImage {
        image(format, &self.state)
    }

    /// The run the chosen file started, with the settings the options menu left it.
    #[must_use]
    pub const fn started(&self) -> Option<&RunSnapshot> {
        self.state.run.as_ref()
    }

    /// How the started file starts: its settings and actor from the run, and how it begins from
    /// the model's `StartRoute`. None before a run starts, or where the route names no way.
    #[must_use]
    pub fn file_start(&self) -> Option<FileStart> {
        let run = self.started()?;
        Some(FileStart {
            settings: run.profile.settings,
            actor: super::ActorFile::from(&run.profile),
            begins: file_begins(run.restart.destination)?,
        })
    }

    /// Transfer the active cartridge and its live capture to the shaft save scheduler.
    ///
    /// # Errors
    /// The active run must exist and the arrival write must be complete.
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

    /// The save files' part of a frame end, from the frame of work its screen reports.
    ///
    /// The model carries out the whole frame of work. Residual (#1049): where that frame of
    /// work runs on through an unfinished frame end (`finished` false), the platform shows
    /// there only the first milestone of a choice or a save, and the next finished frame end,
    /// which ends the same frame of work, finishes it.
    ///
    /// # Errors
    /// The model's refusal, or `CartridgeReceipt` for an inspection or a settings change
    /// reported at an unfinished end; the State is unchanged.
    pub fn frame_end(
        &mut self,
        format: &Format,
        frame: FrameOfWork,
        finished: bool,
    ) -> Result<(), Fault> {
        let mut owner = SaveFiles::new(format.clone(), self.state.clone());
        if self.state.pending != PendingAction::Idle {
            if finished {
                if let PendingAction::Choice(_) = self.state.pending {
                    owner.continue_choice().map(drop)
                } else {
                    owner.continue_write()
                }
                .map_err(|refusal| Fault::Cartridge(refusal.into()))?;
                self.state = owner.state;
            }
            return Ok(());
        }
        let work = owner
            .frame_of_work(frame)
            .map_err(|refusal| Fault::Cartridge(refusal.into()))?;
        if let (SaveWork::Saved, Some(run)) = (&work, &owner.state.run) {
            // The model's encoding can't refuse a button the format has no word for, so its
            // save of a run binding one is refused here and dropped.
            writable(&run.profile).map_err(|button| Fault::Cartridge(button.into()))?;
        }
        self.state = match (work, finished) {
            (SaveWork::Nothing, _) => return Ok(()),
            // Only a choice or a save splits across an unfinished end.
            (SaveWork::Inspected(_) | SaveWork::SettingsFollowed, false) => {
                return Err(Fault::CartridgeReceipt);
            }
            (SaveWork::Inspected(report), true) => {
                self.files = Set::default();
                for receipt in report.receipts {
                    self.files[receipt.slot] = receipt.is_valid();
                }
                self.cursor = Some(report.cursor);
                owner.state
            }
            (SaveWork::Started(_) | SaveWork::Saved | SaveWork::SettingsFollowed, true) => {
                owner.state
            }
            (SaveWork::Started(_), false) => {
                let slot = owner.state.active.ok_or(Fault::CartridgeReceipt)?;
                let mut first = SaveFiles::new(format.clone(), self.state.clone());
                first
                    .choose_file(slot, ChoiceStage::SelectionWritten)
                    .map_err(|refusal| Fault::Cartridge(refusal.into()))?;
                first.state
            }
            (SaveWork::Saved, false) => self.payload_only(owner.state)?,
        };
        Ok(())
    }

    /// The save `saved` finished, as the platform shows it with its payload written and the
    /// slot's checks still the ones before: the new pair pending.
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

/// The frame of work of the screen that runs at `before`, as save memory's owner reads it
/// ahead of the screen: file select's load, which inspects before it reads the slots.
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

/// Whether the screen that runs at `state` reports what its frame of work did to save memory
/// only as the frame of work ends: file select's menu, which reports the file chosen.
const fn reports_at_its_end(state: &State) -> bool {
    if let State::Screens(screens) = state
        && let Screen::FileSelect(file) = &screens.screen
    {
        matches!(file.menu.stage, FileSelectStage::Menu(_))
    } else {
        false
    }
}

/// The file file select is confirming at `screen`, if any.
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

/// The frame of work of the screen that ran from `before` to `after`, as save memory's owner
/// reads it after the screen: file select's menu with the file chosen in it, if any, and the
/// options menu with its settings after it.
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

/// Front-end replies that are independent of the cartridge.
pub trait Platform {
    /// The platform timing phase at an unfinished intro cut.
    fn intro_timing(&self) -> super::IntroTiming;
    /// The audio sender's count seen by a room actor.
    fn sounds_waiting(&self) -> samus_appearance::SoundsWaiting;
    /// The suit selection and grapple activity a room actor's hurt colours read, as observed.
    fn hurt(&self) -> Option<samus_appearance::PulseObservations>;
    /// The initial random word at title entry.
    fn settled_random(&self) -> RandomSequence;
    /// Whether an intro track waits to load.
    fn track(&self) -> screens_intro::TrackReply;
}

struct LiveAnswers<'a, P> {
    cartridge: &'a Cartridge,
    platform: &'a P,
    pressed: Set<ControllerButton>,
}

impl<P> screens_file_select::SaveMemory for LiveAnswers<'_, P> {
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
    fn sounds_waiting(&self) -> samus_appearance::SoundsWaiting {
        self.platform.sounds_waiting()
    }
    fn hurt(&self) -> Option<samus_appearance::PulseObservations> {
        self.platform.hurt()
    }
    fn settled_random(&self) -> RandomSequence {
        self.platform.settled_random()
    }

    fn track(&self) -> screens_intro::TrackReply {
        self.platform.track()
    }

    fn file(&self) -> Option<FileStart> {
        self.cartridge.file_start()
    }
}

/// One cut's independent non-save premises.
pub struct CartridgeFrame<'a, P> {
    /// Screen workload and audio upload progress.
    pub end: FrameInput,
    /// Buttons examined by a frame still in progress.
    pub in_flight: Set<ControllerButton>,
    /// Front-end rules.
    pub rules: &'a Rules,
    /// Screen content.
    pub content: &'a Content,
    /// Non-cartridge replies.
    pub platform: &'a P,
}

impl State {
    /// Step the front end with the live battery as its save memory.
    ///
    /// # Errors
    /// An unsupported screen or cartridge action commits neither owner.
    pub fn step_with_cartridge(
        &mut self,
        cartridge: &mut Cartridge,
        format: &Format,
        frame: &CartridgeFrame<'_, impl Platform>,
    ) -> Result<Vec<super::Sound>, Fault> {
        let mut next = self.clone();
        let mut save = cartridge.clone();
        let finished = !matches!(frame.end.work, types::FrameEnd::NoneFinished);
        if finished && let Some(work) = ahead_of_screen(self) {
            save.frame_end(format, work, true)?;
        }
        let answers = LiveAnswers {
            cartridge: &save,
            platform: frame.platform,
            pressed: frame.in_flight,
        };
        let sounds = next.step(frame.end, frame.rules, frame.content, &answers)?;
        let ran = if finished {
            after_screen(self, &next)
        } else if reports_at_its_end(self) {
            // The frame of work that runs on, as it will end, from the buttons it began with.
            let mut ahead = self.clone();
            let ending = FrameInput {
                work: types::FrameEnd::OneFinished(frame.in_flight),
                ..frame.end
            };
            ahead.step(ending, frame.rules, frame.content, &answers)?;
            after_screen(self, &ahead)
        } else {
            None
        };
        if let Some(work) = ran {
            save.frame_end(format, work, finished)?;
        }
        *self = next;
        *cartridge = save;
        Ok(sounds)
    }
}
