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

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Haze {
    Absent,
    Ordinary,
    Red,
}

impl Haze {
    const fn of_colour(colour: HazeColour) -> Result<Self, super::room_loading::LoadFault> {
        match colour {
            HazeColour::Blue => Ok(Self::Ordinary),
            HazeColour::Red => Ok(Self::Red),
            HazeColour::Green => Err(super::room_loading::LoadFault::HazeColour(colour)),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rotation {
    pub sample: i16,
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
        let HoldTurns(hold) = seed.hold;
        match seed.sample {
            RotationSample::Centre => Ok(Self {
                sample: 0,
                reverse: seed.next,
                hold,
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
    pub const fn is_affine(&self) -> bool {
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
        let ShaftView {
            pivot:
                Pair {
                    x: core::num::Wrapping(x),
                    y: core::num::Wrapping(y),
                },
            matrix,
        } = self.room.transform;
        Mode7 {
            select: self.select,
            matrix,
            centre: [x, y].map(u16::cast_signed),
        }
    }

    fn seeded(self) -> Result<Self, super::room_loading::LoadFault> {
        Ok(Self {
            rotation: Rotation::seeded(self.room.rotation)?,
            ..self
        })
    }

    const fn after_passage_cut(self, report: &rooms::doors::Report) -> Self {
        Self {
            room: rooms::shaft_entry::view::after_passage_cut(self.room, report),
            ..self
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
            haze: haze
                .map(Haze::of_colour)
                .transpose()?
                .unwrap_or(Haze::Absent),
            displayed: Mode7::default(),
            view,
        })
    }

    pub(crate) const fn show_hud(&mut self, hud: BgMode) {
        let view = self.view;
        self.view = View { hud, ..view };
    }

    pub const fn cut_after_passage(&mut self, report: &rooms::doors::Report) {
        self.view = self.view.after_passage_cut(report);
    }

    pub fn fetched(&mut self) -> Result<(), super::room_loading::LoadFault> {
        if self.view.is_affine() {
            self.view = self.view.seeded()?;
        }
        Ok(())
    }
}
