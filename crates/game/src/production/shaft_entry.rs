use crate::state::video::{BgMode, Mode7, Mode7Select};
use data::assets::world::{DoorRule, RoomSetup};
use rooms::shaft_entry::door;
use rooms::shaft_entry::state::{
    DoorPlacement, HoldTurns, RoomView, RotationDirection, RotationSample, RotationSeed,
    ScreenMode, ViewSplit,
};
use serde::{Deserialize, Serialize};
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
    pub packed_slopes: tilemap::PackedSlopes,
    pub placement: rooms::shaft_entry::state::DoorPlacement,
    pub haze: Haze,
    pub displayed: Mode7,
    pub view: View,
}

impl Default for State {
    fn default() -> Self {
        Self {
            packed_slopes: tilemap::PackedSlopes(Vec::new()),
            placement: DoorPlacement::Absent,
            haze: Haze::Absent,
            displayed: Mode7::default(),
            view: View::default(),
        }
    }
}

impl State {
    pub const fn run_blocks(&mut self) {
        self.placement = door::block_script_turn(self.placement);
    }

    /// The contents call's rest, after the load's setup: the shaft's rotation seeds from the
    /// view the entrance's rule left, the setup's door placement is held, and the haze shows.
    pub fn fetched(
        &mut self,
        setup: Setup,
        sealing: Option<door::RoomSetup>,
    ) -> Result<(), super::room_loading::LoadFault> {
        if setup.door == DoorRule::ToCeresElevatorShaft {
            self.view.rotation = Rotation::seeded(self.view.room.rotation)?;
        }
        if let Some(door::RoomSetup::Sealed(pending)) = sealing {
            self.placement = pending;
        }
        let haze_placed = sealing.is_some_and(|sealing| sealing != door::RoomSetup::Unchanged)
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
