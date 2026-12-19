use crate::state::video::{BgMode, Mode7, Mode7Select};
use effects::haze::HazeColour;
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
    affine: rooms::shaft_entry::state::AffineView::Off,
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

impl TryFrom<HazeColour> for Haze {
    type Error = super::room_loading::LoadFault;

    fn try_from(colour: HazeColour) -> Result<Self, Self::Error> {
        match colour {
            HazeColour::Blue => Ok(Self::Ordinary),
            HazeColour::Red => Ok(Self::Red),
            HazeColour::Green => Err(Self::Error::HazeColour(colour)),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rotation {
    pub sample: i16,
    #[serde(with = "crate::production::systems::shaft_picture::saved_direction")]
    pub reverse: RotationDirection,
    pub hold: u16,
}

impl Default for Rotation {
    fn default() -> Self {
        Self {
            sample: 0,
            reverse: RotationDirection::Clockwise,
            hold: 0,
        }
    }
}

impl Rotation {
    const fn seeded(seed: RotationSeed) -> Result<Self, super::room_loading::LoadFault> {
        match seed.sample {
            RotationSample::Centre => Ok(Self {
                sample: 0,
                reverse: seed.next,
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
        self.room.affine.is_on()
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

    pub(super) fn loaded(
        view: View,
        packed_slopes: tilemap::PackedSlopes,
        setup: Option<door::RoomSetup>,
        haze: Option<HazeColour>,
    ) -> Result<Self, super::room_loading::LoadFault> {
        let placement = match setup {
            Some(door::RoomSetup::Sealed(pending)) => pending,
            Some(door::RoomSetup::Unchanged) | None => DoorPlacement::Absent,
        };
        Ok(Self {
            packed_slopes,
            placement,
            haze: haze.map(Haze::try_from).transpose()?.unwrap_or_default(),
            displayed: Mode7::default(),
            view,
        })
    }

    pub fn fetched(&mut self) -> Result<(), super::room_loading::LoadFault> {
        if self.view.affine() {
            self.view.rotation = Rotation::seeded(self.view.room.rotation)?;
        }
        Ok(())
    }
}
