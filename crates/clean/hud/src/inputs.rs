use enum_map::EnumMap;
use player::controls::{ControllerSample, bound_button};
use player::pose::Action;
use types::save_files::{Control, ControlBindings};
use types::supplies::{Ammo, Selectable, Supplies};
use types::{Facing, Item, Pair, Set, WholeEnergy};

use crate::countdown::{CountdownInputs, PassageDraws};
use crate::grid::Place;
use crate::her_control::MovedBy;
use crate::map::MapCellSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FrameCount(pub u8);

impl FrameCount {
    #[must_use]
    pub const fn count(self) -> u8 {
        self.0
    }
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct StockAtStart {
    pub counts: EnumMap<Ammo, u16>,
    pub equipped: Set<Item>,
}

impl StockAtStart {
    #[must_use]
    pub fn has(&self, item: Selectable) -> bool {
        match item {
            Selectable::Ammo(ammo) => self.counts[ammo] != 0,
            Selectable::GrappleBeam => self.equipped.contains(Item::GrappleBeam),
            Selectable::XRayScope => self.equipped.contains(Item::XRayScope),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Deserialize)]
pub enum SelectButton {
    NotPressed,
    Pressed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Deserialize)]
pub enum CancelButton {
    NotPressed,
    Pressed,
    Held,
}

pub fn bound_item_controls(
    sample: &ControllerSample,
    bindings: &ControlBindings,
) -> Result<ItemButtons, Control> {
    let select = bound_button(bindings, Control::ItemSelect)?;
    let cancel = bound_button(bindings, Control::ItemCancel)?;
    let select_press = if sample.pressed.contains(select) {
        SelectButton::Pressed
    } else {
        SelectButton::NotPressed
    };
    let cancel_press = if sample.pressed.contains(cancel) {
        CancelButton::Pressed
    } else if sample.held.contains(cancel) {
        CancelButton::Held
    } else {
        CancelButton::NotPressed
    };
    Ok(ItemButtons {
        select: select_press,
        cancel: cancel_press,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ItemButtons {
    pub select: SelectButton,
    pub cancel: CancelButton,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClickContext {
    Unrestricted,
    Action(Action),
    Grapple,
    TimeStopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Controls {
    pub select: SelectButton,
    pub cancel: CancelButton,
    pub facing: Facing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Room {
    pub cell: Place,
    pub blocks: Pair<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MiniMapTurn {
    Held,
    Runs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum MiniMapWake {
    Unchanged,
    TurnOn,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaMap {
    Uncollected,
    Collected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum MotherBrainFall {
    NoFall,
    Falls,
}

#[derive(Clone, Copy, Debug)]
pub struct MiniMapInputs {
    pub runs: MiniMapTurn,
    pub turned_on: MiniMapWake,
    pub position: Pair<u16>,
    pub room: Room,
    pub map_collected: AreaMap,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dropped {
    Nothing,
    Selection,
    OneShotItemAlone,
}

#[derive(Clone, Copy, Debug)]
pub struct FrameInputs {
    pub frame: FrameCount,
    pub stock_at_start: StockAtStart,
    pub moved_by: MovedBy,
    pub controls: Controls,
    pub mini_map: MiniMapInputs,
    pub mother_brain_falls: MotherBrainFall,
    pub energy: WholeEnergy,
    pub supplies: Supplies,
    pub collected: Option<Selectable>,
    pub click_context: ClickContext,
    pub dropped_before_status_bar: Dropped,
    pub dropped_after_status_bar: Dropped,
    pub countdown: CountdownInputs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewArea<'cells> {
    SameArea,
    Entered(&'cells MapCellSet),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutOfPlayInputs<'cells> {
    pub mini_map_turned_on: MiniMapWake,
    pub new_area: NewArea<'cells>,
    pub dropped: Dropped,
    pub doors_draw: PassageDraws,
}
