use crate::state::video::{BgMode, Mode7, Mode7Select};
use data::assets::world::{DoorRule, RoomSetup};
use data::level::{BlockKind, Slope};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use types::ceres_shaft::ShaftView;
use types::room_cell::{CellKind, Mark, RoomCell};
use types::{Look, Pair};
use world_shaft_entry::door::{self, FirstBlockScriptTurn, RoomGrid, ShaftVersion};
use world_shaft_entry::shaft_entry::{
    AffineView, DoorPlacement, HoldTurns, PlaceHaze, RoomView, RotationDirection, RotationSample,
    RotationSeed, ScreenMode, ViewSplit,
};
use world_shaft_entry::view::ViewStep;

const BEFORE_SETUP: RoomView = RoomView {
    mode: ScreenMode::Tiled,
    affine: AffineView::Disabled,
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
    pub room: world_shaft_entry::shaft_entry::RoomView,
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
    pub fn affine(&self) -> bool {
        self.room.affine == AffineView::Enabled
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

    pub const fn step(&mut self, step: ViewStep) {
        self.room = step.apply(self.room);
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub packed_slopes: BTreeMap<usize, Slope>,
    pub placement: world_shaft_entry::shaft_entry::DoorPlacement,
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
        cells: &mut world_blocks::RoomCells,
    ) -> Result<(), super::room_loading::LoadFault> {
        let geometry = super::room_loading::LoadFault::Geometry;
        let sealed = match setup.room {
            RoomSetup::CeresHazeDoorShut { top: [x, y] } => match door::start_room_setup(
                ShaftVersion::Escape,
                Pair { x, y },
                &Grid(cells),
                FirstBlockScriptTurn::Later,
            ) {
                door::RoomSetup::Sealed {
                    cells,
                    placement,
                    haze: PlaceHaze,
                } => Some((*cells, placement)),
                door::RoomSetup::Unchanged => None,
            },
            RoomSetup::Nothing | RoomSetup::CeresHaze | RoomSetup::CeresRidleyHaze => None,
        };
        let mut view = self.view;
        match setup.door {
            DoorRule::ToCeresElevatorShaft => {
                view.step(ViewStep::ShaftEntrySetup);
                view.rotation = Rotation::seeded(view.room.rotation)?;
            }
            DoorRule::FromCeresElevatorShaft => view.step(ViewStep::ShaftExitSetup),
            DoorRule::Nothing => {}
        }
        let did_seal = sealed.is_some();
        if let Some((changes, pending)) = sealed {
            if changes.iter().any(|change| cells.get(change.at).is_none()) {
                return Err(geometry);
            }
            for change in changes {
                *cells.get_mut(change.at).ok_or(geometry)? = change.cell;
            }
            self.placement = pending;
        }
        self.view = view;
        let haze_placed = did_seal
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

struct Grid<'a>(&'a world_blocks::RoomCells);

impl RoomGrid for Grid<'_> {
    fn cell(&self, at: types::Cell) -> RoomCell {
        self.0.get(at).cloned().unwrap_or_else(|| RoomCell {
            kind: CellKind::Air,
            look: Look::default(),
            mark: Mark::Number(0),
        })
    }
}

#[cfg(test)]
mod tests;
