use super::{
    Answers, Content, Fault, FileSelect, FileStart, FrameInput, FrameReport, FrameStep, Rules,
    Screen, Screens, Session, State, frame,
};
use crate::exact::save_files::{Format, writable};
use crate::production::save_files::{Input, Receipt, advance, image, power_on};
use ::save_files::{BatteryImage, PendingAction, RunSnapshot, SaveFilesState};
use flow::modes::IntroCutTiming;
use flow::modes::OpeningMusicState;
use save_files::{
    BootReport, FileSelectFrame, FrameOfWork, Refusal, SaveFiles, SaveFrameEnd, SaveWork,
    file_begins,
};
use scenes::cut::CutEnd;
use scenes::file_select::MenuPhase;
use scenes::file_select::{FileSelectStage, FileSelectState, MenuState};
use types::file_select::Slot;
use types::{ControllerButton, Set};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CartridgeWork {
    pub frame: FrameOfWork,
    pub receipt: SaveWork,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Cartridge {
    pub state: SaveFilesState,
    files: Set<Slot>,
    cursor: Option<Slot>,
}

impl Cartridge {
    pub(in crate::production) fn commit(&mut self, next: Self) {
        *self = next;
    }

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

    pub(in crate::production) fn new_file(&self) -> Option<&RunSnapshot> {
        let &save_files::SaveFilesState {
            menu: save_files::MenuInspection::Inspected,
            active: Some(slot),
            pending: PendingAction::Idle,
            ..
        } = &self.state
        else {
            return None;
        };
        self.started().filter(|run| {
            !self.files.contains(slot) && run.restart.destination == save_files::Destination::Intro
        })
    }

    #[must_use]
    pub fn file_start(&self) -> Option<FileStart> {
        let run = self.started()?;
        let begins = file_begins(run.restart.destination)?;
        Some(FileStart {
            entry: scenes::options::HandOn {
                file: scenes::options::FileStart::Starts(run.profile.settings),
                run: Box::new(run.clone()),
            },
            begins,
        })
    }

    pub fn capture_shaft_save(
        &self,
        room: &crate::production::played::State,
        progress: &session::progress::Progress,
        location: crate::production::played::save_snapshot::SaveLocation,
    ) -> Result<crate::production::played::save_snapshot::Capture, Fault> {
        let selected = self.started().ok_or(Fault::FileUnstarted)?;
        if self.state.active.is_some() && self.state.pending == PendingAction::Idle {
            crate::production::played::save_snapshot::capture(selected, room, progress, location)
                .ok_or(Fault::CartridgeReceipt)
        } else {
            Err(Fault::CartridgeReceipt)
        }
    }

    pub fn frame_end(
        &mut self,
        format: &Format,
        frame: FrameOfWork,
        cut: CutEnd,
    ) -> Result<(), Fault> {
        let _ = self.frame_end_report(format, frame, cut)?;
        Ok(())
    }

    pub(in crate::production) fn arrival_published(
        &mut self,
        format: &Format,
    ) -> Result<CartridgeWork, Fault> {
        self.work_receipt(format, FrameOfWork::Arrival, CutEnd::Finished)
    }

    fn work_receipt(
        &mut self,
        format: &Format,
        frame: FrameOfWork,
        cut: CutEnd,
    ) -> Result<CartridgeWork, Fault> {
        let receipt = self.frame_end_report(format, frame, cut)?;
        Ok(CartridgeWork { frame, receipt })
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
            self.files = report.valid_files();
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

const fn ahead_of_screen(before: &State<OpeningMusicState>) -> Option<FrameOfWork> {
    match before {
        State::Screens(Screens {
            screen:
                Screen::FileSelect(FileSelect {
                    menu:
                        FileSelectState {
                            stage: FileSelectStage::Loading(step),
                            ..
                        },
                    ..
                }),
            ..
        }) => Some(FrameOfWork::FileSelect(FileSelectFrame::Loading(*step))),
        State::PowerOn(_) | State::Screens(_) => None,
    }
}

const fn is_reporting_menu(state: &State<OpeningMusicState>) -> bool {
    matches!(
        state,
        State::Screens(Screens {
            screen: Screen::FileSelect(FileSelect {
                menu: FileSelectState {
                    stage: FileSelectStage::Menu(_),
                    ..
                },
                ..
            }),
            ..
        })
    )
}

const fn confirming(screen: &Screen) -> Option<Slot> {
    match screen {
        Screen::FileSelect(FileSelect {
            menu:
                FileSelectState {
                    stage:
                        FileSelectStage::Menu(MenuState {
                            phase: MenuPhase::Confirming { chosen, .. },
                            ..
                        }),
                    ..
                },
            ..
        }) => Some(*chosen),
        Screen::Title(_)
        | Screen::FileSelect(_)
        | Screen::Options(_)
        | Screen::Intro(_)
        | Screen::SavedArrival(_) => None,
    }
}

fn after_screen(
    before: &State<OpeningMusicState>,
    after: &State<OpeningMusicState>,
) -> Option<FrameOfWork> {
    let State::Screens(prior_screens) = before else {
        return None;
    };
    let State::Screens(next_screens) = after else {
        return None;
    };
    if prior_screens.is_retiring_options() || matches!(prior_screens.screen, Screen::Options(_)) {
        crate::production::scene_mode::options_settings(&next_screens.screen)
            .map(FrameOfWork::Options)
    } else {
        after_file_select(&prior_screens.screen, &next_screens.screen)
    }
}

fn after_file_select(prior: &Screen, next: &Screen) -> Option<FrameOfWork> {
    let Screen::FileSelect(file) = prior else {
        return None;
    };
    let FileSelectStage::Menu(_) = file.menu.stage else {
        return None;
    };
    let chosen = confirming(next).filter(|_| confirming(prior).is_none());
    Some(FrameOfWork::FileSelect(FileSelectFrame::Menu(chosen)))
}

pub struct CartridgeFrame<'a> {
    pub end: FrameInput,
    pub in_flight: Set<ControllerButton>,
    pub rules: &'a Rules,
    pub content: &'a Content,
    pub intro: IntroCutTiming<'a>,
    pub format: &'a Format,
}

impl CartridgeFrame<'_> {
    const fn session(&self) -> Session<'_> {
        Session {
            rules: self.rules,
            content: self.content,
            intro_timing: self.intro,
        }
    }
}

impl State<OpeningMusicState> {
    pub fn step_with_cartridge(
        &mut self,
        cartridge: &mut Cartridge,
        clock: &mut Option<frame::State>,
        frame: &CartridgeFrame<'_>,
    ) -> Result<Vec<super::Sound>, Fault> {
        self.cartridge_step(cartridge, clock, frame)
            .map(|report| report.sounds)
    }

    pub fn cartridge_step(
        &mut self,
        cartridge: &mut Cartridge,
        clock: &mut Option<frame::State>,
        frame: &CartridgeFrame<'_>,
    ) -> Result<FrameReport, Fault> {
        let mut next = self.clone();
        let mut step = FrameStep {
            clock: *clock,
            end: frame.end,
        };
        let cut = frame.end.work.cut();
        let mut save = self.saved_ahead(cartridge, frame.format, cut)?;
        let answers = Answers {
            save: scenes::file_select::SaveMemory {
                files: save.files,
                last_chosen: save.cursor,
            },
            pending_buttons: frame.in_flight,
            file: save.file_start(),
        };
        let report = next.step_report(&mut step, &frame.session(), &answers)?;
        let ran = if cut.is_unfinished() {
            self.work_after_unfinished(*clock, frame, &answers)?
        } else {
            after_screen(self, &next)
        };
        let receipt = ran
            .map(|work| save.work_receipt(frame.format, work, cut))
            .transpose()?;
        let cartridge_boot = self.finish_boot(&next, &mut save, frame.format)?;
        *self = next;
        *clock = step.clock;
        cartridge.commit(save);
        Ok(FrameReport {
            cartridge_boot,
            cartridge_work: receipt.or(report.cartridge_work),
            ..report
        })
    }

    fn saved_ahead(
        &self,
        cartridge: &Cartridge,
        format: &Format,
        cut: CutEnd,
    ) -> Result<Cartridge, Fault> {
        let mut save = cartridge.clone();
        if let (CutEnd::Finished, Some(work)) = (cut, ahead_of_screen(self)) {
            save.frame_end(format, work, CutEnd::Finished)?;
        }
        Ok(save)
    }

    fn work_after_unfinished(
        &self,
        clock: Option<frame::State>,
        frame: &CartridgeFrame<'_>,
        answers: &Answers,
    ) -> Result<Option<FrameOfWork>, Fault> {
        if is_reporting_menu(self) {
            let mut ahead = self.clone();
            let unfinished = frame.end;
            let ending = FrameInput {
                work: scenes::menu::FrameEnd::OneFinished(frame.in_flight),
                ..unfinished
            };
            let session = Session {
                rules: frame.rules,
                content: frame.content,
                intro_timing: frame.intro,
            };
            let _ = ahead.step_report(&mut FrameStep { clock, end: ending }, &session, answers)?;
            Ok(after_screen(self, &ahead))
        } else {
            Ok(None)
        }
    }
}
