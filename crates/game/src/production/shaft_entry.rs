use crate::state::video::{BgMode, Mode7, Mode7Select};
use data::assets::world::{DoorRule, RoomSetup};
use data::level::{BlockKind, Slope};
use rooms::shaft_entry::door::{self, FirstBlockScriptTurn, ShaftVersion};
use rooms::shaft_entry::state::{
    DoorPlacement, HoldTurns, RoomView, RotationDirection, RotationSample, RotationSeed,
    ScreenMode, ViewSplit,
};
use rooms::shaft_entry::view;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use types::Pair;
use types::ceres_shaft::ShaftView;

const BEFORE_SETUP: RoomView = RoomView {
    mode: ScreenMode::Tiled,
    affine: false,
    transform: ShaftView {
        pivot: Pair {
            x: core::num::Wrapping(0),
            y: core::num::Wrapping(0),
        },
        matrix: [0, 0, 0, 0],
    },
    split: ViewSplit::Unsplit,
    rotation: RotationSeed {
        sample: RotationSample::Centre,
        next: RotationDirection::Clockwise,
        hold: HoldTurns(0),
    },
};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Haze {
    #[default]
    Absent,
    Ordinary,
    Red,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    pub door: DoorRule,
    pub room: RoomSetup,
    pub ridley_beaten: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rotation {
    pub sample: i16,
    pub reverse: bool,
    pub hold: u16,
}

impl Rotation {
    const fn seeded(seed: RotationSeed) -> Result<Self, super::room_loading::LoadFault> {
        match seed.sample {
            RotationSample::Centre => Ok(Self {
                sample: 0,
                reverse: matches!(seed.next, RotationDirection::Counterclockwise),
                hold: seed.hold.0,
            }),
            RotationSample::OffCentre => Err(super::room_loading::LoadFault::ShaftSeed),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    pub hud: BgMode,
    pub select: Mode7Select,
    pub room: rooms::shaft_entry::state::RoomView,
    pub rotation: Rotation,
}

impl Default for View {
    fn default() -> Self {
        Self {
            hud: BgMode::default(),
            select: Mode7Select::default(),
            room: BEFORE_SETUP,
            rotation: Rotation::default(),
        }
    }
}

impl View {
    #[must_use]
    pub const fn affine(&self) -> bool {
        self.room.affine
    }

    #[must_use]
    pub const fn mode(&self) -> BgMode {
        match self.room.mode {
            ScreenMode::Tiled => BgMode::TILED,
            ScreenMode::Affine => BgMode::AFFINE,
        }
    }

    #[must_use]
    pub fn transform(&self) -> Mode7 {
        let ShaftView { pivot, matrix } = self.room.transform;
        Mode7 {
            select: self.select,
            matrix,
            centre: [pivot.x.0, pivot.y.0].map(u16::cast_signed),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub packed_slopes: BTreeMap<usize, Slope>,
    pub placement: rooms::shaft_entry::state::DoorPlacement,
    pub haze: Haze,
    pub displayed: Mode7,
    pub view: View,
}

impl Default for State {
    fn default() -> Self {
        Self {
            packed_slopes: BTreeMap::new(),
            placement: DoorPlacement::Absent,
            haze: Haze::Absent,
            displayed: Mode7::default(),
            view: View::default(),
        }
    }
}

pub fn packed_slopes(kinds: impl IntoIterator<Item = BlockKind>) -> BTreeMap<usize, Slope> {
    kinds
        .into_iter()
        .enumerate()
        .filter_map(|(index, kind)| {
            let BlockKind::Slope(slope) = kind else {
                return None;
            };
            Some((index, slope))
        })
        .collect()
}

impl State {
    pub const fn run_blocks(&mut self) {
        self.placement = door::block_script_turn(self.placement);
    }

    pub fn fetch(
        &mut self,
        setup: Setup,
        cells: &mut tilemap::RoomCells,
    ) -> Result<(), super::room_loading::LoadFault> {
        let mut view = self.view;
        view.room = view::after_door_setup(view.room, setup.door);
        if setup.door == DoorRule::ToCeresElevatorShaft {
            view.rotation = Rotation::seeded(view.room.rotation)?;
        }
        let sealing = match setup.room.closing_anchor() {
            Some([x, y]) => door::start_room_setup(
                ShaftVersion::Escape,
                Pair { x, y },
                cells,
                FirstBlockScriptTurn::Later,
            )
            .ok_or(super::room_loading::LoadFault::Geometry)?,
            None => door::RoomSetup::Unchanged,
        };
        if let door::RoomSetup::Sealed(pending) = sealing {
            self.placement = pending;
        }
        self.view = view;
        let haze_placed = sealing != door::RoomSetup::Unchanged
            || matches!(
                setup.room,
                RoomSetup::CeresHaze | RoomSetup::CeresRidleyHaze
            );
        self.haze = match (haze_placed, setup.ridley_beaten) {
            (false, _) => Haze::Absent,
            (true, true) => Haze::Red,
            (true, false) => Haze::Ordinary,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests;
