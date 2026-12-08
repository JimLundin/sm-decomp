use enum_map::EnumMap;
use types::supplies::{Ammo, Selectable, Supplies};
use types::{Facing, Pair, WholeEnergy};

use crate::countdown::{CountdownInputs, PassageDraws};
use crate::grid::Place;
use crate::her_control::MovedBy;
use crate::map::MapCellSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FrameCount(pub u8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Equipped {
    pub grapple_beam: bool,
    pub x_ray_scope: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StockAtStart {
    pub counts: EnumMap<Ammo, u16>,
    pub equipped: Equipped,
}

impl StockAtStart {
    #[must_use]
    pub fn has(&self, item: Selectable) -> bool {
        match item {
            Selectable::Ammo(ammo) => self.counts[ammo] != 0,
            Selectable::GrappleBeam => self.equipped.grapple_beam,
            Selectable::XRayScope => self.equipped.x_ray_scope,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SelectButton {
    NotPressed,
    Pressed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CancelButton {
    NotPressed,
    Pressed,
    Held,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mute {
    Grapple,
    SpinJump,
    TimeStopped,
    WallJump,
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

#[derive(Clone, Copy, Debug)]
pub struct MiniMapInputs {
    pub runs: bool,
    pub turned_on: bool,
    pub position: Pair<u16>,
    pub room: Room,
    pub map_collected: bool,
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
    pub mother_brain_falls: bool,
    pub energy: WholeEnergy,
    pub supplies: Supplies,
    pub collected: Option<Selectable>,
    pub muted_by: Option<Mute>,
    pub dropped_before_status_bar: Dropped,
    pub dropped_after_status_bar: Dropped,
    pub countdown: CountdownInputs,
}

#[derive(Clone, Copy, Debug)]
pub enum NewArea<'cells> {
    SameArea,
    Entered(&'cells MapCellSet),
}

#[derive(Clone, Copy, Debug)]
pub struct OutOfPlayInputs<'cells> {
    pub mini_map_turned_on: bool,
    pub new_area: NewArea<'cells>,
    pub dropped: Dropped,
    pub doors_draw: PassageDraws,
}
