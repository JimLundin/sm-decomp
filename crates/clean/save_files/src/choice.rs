use crate::state::{
    ContentFlags, Destination, Gear, MenuInspection, MoveDirection, NO_PLAY_TIME, PendingAction,
    PlayerProfile, Progress, RestartPoint, RetainedWords, RunSnapshot, SaveFilesState, Stored,
    StoredArea, UnnamedParts, WorkingRun, blank_maps,
};
use enum_map::EnumMap;
use serde::{Deserialize, Serialize};
use types::ControllerButton;
use types::file_select::Slot;
use types::options::{FileBegins, Settings};
use types::save_files::{Binding, default_controls};
use types::supplies::{ReserveMode, Stock};

use crate::files::{Refusal, SaveFiles};
use crate::format::SaveFormat;
use crate::read::{ReadOutcome, ReadReceipt};
use crate::route::file_begins;
use crate::selection::selection_of;

const FRESH_ENERGY: Stock = Stock {
    count: 99,
    capacity: 99,
};
const FRESH_STARTUP_VALUE: u16 = 1;
const FRESH_SUPPLY_WORD: u16 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChoiceStage {
    SelectionWritten,
    ChoiceLoaded,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartData {
    pub receipt: ReadReceipt,
    pub run: RunSnapshot,
}

impl StartData {
    #[must_use]
    pub const fn begins(&self) -> Option<FileBegins> {
        file_begins(self.run.restart.destination)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChoiceProgress {
    SelectionWritten,
    Loaded(Box<StartData>),
}

impl ChoiceProgress {
    #[must_use]
    pub fn into_loaded(self) -> Option<Box<StartData>> {
        match self {
            Self::SelectionWritten => None,
            Self::Loaded(start) => Some(start),
        }
    }
}

const fn fresh_direction(direction: MoveDirection) -> Binding {
    Binding::Button(match direction {
        MoveDirection::Up => ControllerButton::Up,
        MoveDirection::Down => ControllerButton::Down,
        MoveDirection::Left => ControllerButton::Left,
        MoveDirection::Right => ControllerButton::Right,
    })
}

fn no_gear() -> Gear {
    Gear {
        items: types::Set::default(),
        beams: types::Set::default(),
        unnamed: UnnamedParts::NONE,
    }
}

fn fresh_profile(working: &PlayerProfile) -> PlayerProfile {
    PlayerProfile {
        owned: no_gear(),
        in_use: no_gear(),
        controls: default_controls(),
        directions: EnumMap::from_fn(fresh_direction),
        settings: Settings::default(),
        energy: FRESH_ENERGY,
        reserves: Stock::EMPTY,
        reserve_mode: Stored::Known(ReserveMode::NoTank),
        spare_supply_word: FRESH_SUPPLY_WORD,
        ammunition: EnumMap::default(),
        weapon: Stored::Known(None),
        play_time: NO_PLAY_TIME,
        placement_disabled: FRESH_STARTUP_VALUE,
        startup_word: FRESH_STARTUP_VALUE,
        retained: working.retained.clone(),
    }
}

fn fresh_progress(pass_through: RetainedWords) -> Progress {
    Progress {
        events: types::Set::default(),
        bosses: EnumMap::default(),
        item_count: 0,
        items: ContentFlags::default(),
        changed_locations: ContentFlags::default(),
        doors: ContentFlags::default(),
        stations: ContentFlags::default(),
        elevators: ContentFlags::default(),
        maps_collected: types::Set::default(),
        pass_through,
    }
}

impl<F: SaveFormat> SaveFiles<F> {
    pub fn choose_file(
        &mut self,
        slot: Slot,
        reached: ChoiceStage,
    ) -> Result<ChoiceProgress, Refusal> {
        self.admit()?;
        if self.state.menu == MenuInspection::Uninspected {
            Err(Refusal::MenuUninspected)
        } else {
            self.choose_inspected(slot, reached)
        }
    }

    fn choose_inspected(
        &mut self,
        slot: Slot,
        reached: ChoiceStage,
    ) -> Result<ChoiceProgress, Refusal> {
        self.state.choose(slot);
        match reached {
            ChoiceStage::SelectionWritten => Ok(ChoiceProgress::SelectionWritten),
            ChoiceStage::ChoiceLoaded => self
                .continue_choice()
                .map(|start| ChoiceProgress::Loaded(Box::new(start))),
        }
    }

    pub fn continue_choice(&mut self) -> Result<StartData, Refusal> {
        let PendingAction::Choice(slot) = self.state.pending else {
            return Err(Refusal::NothingToComplete);
        };
        let receipt = self.read(slot);
        let run = match &receipt.outcome {
            ReadOutcome::Decoded(run) => run.as_ref().clone(),
            &ReadOutcome::Empty { area, station } => {
                let copied = self.format.decode(&receipt.copied);
                let fresh = RunSnapshot {
                    profile: fresh_profile(&self.state.working.profile),
                    progress: fresh_progress(copied.progress.pass_through),
                    maps: blank_maps(),
                    restart: RestartPoint {
                        destination: Destination::Intro,
                        area: StoredArea::Known(area),
                        station,
                    },
                    tail: copied.tail,
                };
                self.state.working = WorkingRun {
                    profile: fresh.profile.clone(),
                    maps: fresh.maps.clone(),
                };
                fresh
            }
        };
        self.state.start_run(run.clone());
        Ok(StartData { receipt, run })
    }
}

impl SaveFilesState {
    const fn choose(&mut self, slot: Slot) {
        self.cartridge.selection = selection_of(slot);
        self.active = Some(slot);
        self.pending = PendingAction::Choice(slot);
    }

    fn start_run(&mut self, run: RunSnapshot) {
        self.pending = PendingAction::Idle;
        self.run = Some(run);
    }
}
