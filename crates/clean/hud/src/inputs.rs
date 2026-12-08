use enum_map::EnumMap;
use types::Pair;

use crate::countdown::{CountdownInputs, PassageDraws};
use crate::grid::Place;
use crate::her_control::{Facing, MovedBy};
use crate::item::{Ammo, SelectableItem};
use crate::map::{HerMap, MapCellSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FrameCount(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Energy {
    pub now: u16,
    pub capacity: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReserveMode {
    Auto,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reserve {
    pub energy: u16,
    pub mode: ReserveMode,
}

const fn largest_allowed(ammo: Ammo) -> u16 {
    match ammo {
        Ammo::Missiles => 999,
        Ammo::SuperMissiles | Ammo::PowerBombs => 99,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Stock {
    pub count: u16,
    pub capacity: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ammunition(EnumMap<Ammo, Stock>);

impl Ammunition {
    #[must_use]
    pub fn new(stocks: EnumMap<Ammo, Stock>) -> Option<Self> {
        stocks
            .iter()
            .all(|(ammo, stock)| stock.count.max(stock.capacity) <= largest_allowed(ammo))
            .then_some(Self(stocks))
    }

    #[must_use]
    pub fn of(&self, ammo: Ammo) -> &Stock {
        &self.0[ammo]
    }

    pub fn stocks(&self) -> impl Iterator<Item = (Ammo, &Stock)> {
        self.0.iter()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub energy: Energy,
    pub reserve: Reserve,
    pub ammunition: Ammunition,
}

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
    pub fn has(&self, item: SelectableItem) -> bool {
        match item {
            SelectableItem::Ammo(ammo) => self.counts[ammo] != 0,
            SelectableItem::GrappleBeam => self.equipped.grapple_beam,
            SelectableItem::XRayScope => self.equipped.x_ray_scope,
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
pub struct MiniMapInputs<'map> {
    pub runs: bool,
    pub turned_on: bool,
    pub position: Pair<u16>,
    pub room: Room,
    pub map: &'map HerMap,
    pub map_collected: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dropped {
    Nothing,
    Selection,
    OneShotItemAlone,
}

#[derive(Clone, Copy, Debug)]
pub struct FrameInputs<'map> {
    pub frame: FrameCount,
    pub stock_at_start: StockAtStart,
    pub moved_by: MovedBy,
    pub controls: Controls,
    pub mini_map: MiniMapInputs<'map>,
    pub mother_brain_falls: bool,
    pub status: Status,
    pub collected: Option<SelectableItem>,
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
