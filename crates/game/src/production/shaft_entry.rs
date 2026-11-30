use crate::state::video::{BgMode, Mode7, Mode7Select};
use data::assets::world::{DoorRule, RoomSetup};
use data::level::{Block, BlockKind};
use serde::{Deserialize, Serialize};
use types::ceres_shaft::ShaftView;
use types::shaft_entry::{
    AffineView, CellKind, CellMark, DoorPlacement, HoldTurns, OtherCellKind, PlaceHaze, RoomCell,
    RoomView, RotationDirection, RotationSample, RotationSeed, ScreenMode, ViewSplit,
};
use types::{Flip, Look, Pair, Picture};
use world_shaft_entry::door::{self, FirstBlockScriptTurn, RoomGrid, ShaftVersion};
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
    pub room: types::shaft_entry::RoomView,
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
    pub width: u16,
    pub cells: Vec<Block>,
    pub placement: types::shaft_entry::DoorPlacement,
    pub haze: Haze,
    pub displayed: Mode7,
    pub view: View,
}

impl Default for State {
    fn default() -> Self {
        Self {
            width: 0,
            cells: Vec::new(),
            placement: DoorPlacement::Absent,
            haze: Haze::Absent,
            displayed: Mode7::default(),
            view: View::default(),
        }
    }
}

fn room_cell(block: Block) -> Option<RoomCell> {
    let kind = match block.kind {
        BlockKind::Air(_) => CellKind::Air,
        BlockKind::Door(_) => CellKind::Door,
        BlockKind::Solid(_) => CellKind::Solid,
        other @ (BlockKind::Slope(_)
        | BlockKind::SpikeAir(_)
        | BlockKind::SpecialAir(_)
        | BlockKind::ShootableAir(_)
        | BlockKind::HorizontalExtension(_)
        | BlockKind::UnusedAir(_)
        | BlockKind::BombableAir(_)
        | BlockKind::Spike(_)
        | BlockKind::Special(_)
        | BlockKind::Shootable(_)
        | BlockKind::VerticalExtension(_)
        | BlockKind::Grapple(_)
        | BlockKind::Bombable(_)) => CellKind::Other(OtherCellKind(other.nybble().into())),
    };
    let flip = match (block.tile.x_flip, block.tile.y_flip) {
        (false, false) => Flip::None,
        (true, false) => Flip::Across,
        (false, true) => Flip::Down,
        (true, true) => Flip::Both,
    };
    Some(RoomCell {
        kind,
        look: Look {
            picture: Picture::new(block.tile.number.0)?,
            flip,
        },
        mark: CellMark(block.kind.bts()),
    })
}

fn block(cell: RoomCell) -> Option<Block> {
    let nybble = match cell.kind {
        CellKind::Air => BlockKind::Air(data::level::Bts(0)).nybble(),
        CellKind::Door => BlockKind::Door(data::level::DoorIndex(0)).nybble(),
        CellKind::Solid => BlockKind::Solid(data::level::Bts(0)).nybble(),
        CellKind::Other(OtherCellKind(kind)) => u8::try_from(kind).ok()?,
    };
    Some(Block {
        kind: BlockKind::new(nybble, cell.mark.0),
        tile: data::level::Tile {
            number: data::level::TileNumber(cell.look.picture.index()),
            x_flip: matches!(cell.look.flip, Flip::Across | Flip::Both),
            y_flip: matches!(cell.look.flip, Flip::Down | Flip::Both),
        },
    })
}

impl State {
    fn index(&self, at: types::Cell) -> Option<usize> {
        (at.x < self.width).then_some(())?;
        let index = usize::from(at.y)
            .checked_mul(usize::from(self.width))?
            .checked_add(usize::from(at.x))?;
        (index < self.cells.len()).then_some(index)
    }

    pub const fn run_blocks(&mut self) {
        self.placement = door::block_script_turn(self.placement);
    }

    pub fn fetch(
        &mut self,
        setup: Setup,
    ) -> Result<Vec<types::Cell>, super::room_loading::LoadFault> {
        let geometry = super::room_loading::LoadFault::Geometry;
        let sealed = match setup.room {
            RoomSetup::CeresHazeDoorShut { top: [x, y] } => match door::start_room_setup(
                ShaftVersion::Escape,
                Pair { x, y },
                self,
                FirstBlockScriptTurn::Later,
            ) {
                door::RoomSetup::Sealed {
                    cells,
                    placement,
                    haze: PlaceHaze,
                } => Some((cells, placement)),
                door::RoomSetup::Unchanged => None,
            },
            RoomSetup::Nothing | RoomSetup::CeresHaze | RoomSetup::CeresRidleyHaze => None,
        };
        let mut cells = self.cells.clone();
        let mut closed = Vec::new();
        if let Some((changes, pending)) = sealed {
            for change in changes {
                let index = self.index(change.at).ok_or(geometry)?;
                let slot = cells.get_mut(index).ok_or(geometry)?;
                *slot = block(change.cell).ok_or(geometry)?;
                closed.push(change.at);
            }
            self.placement = pending;
        }
        self.cells = cells;
        let haze_placed = sealed.is_some()
            || matches!(
                setup.room,
                RoomSetup::CeresHaze | RoomSetup::CeresRidleyHaze
            );
        self.haze = match (haze_placed, setup.ridley_beaten) {
            (false, _) => Haze::Absent,
            (true, true) => Haze::Red,
            (true, false) => Haze::Ordinary,
        };
        match setup.door {
            DoorRule::ToCeresElevatorShaft => {
                self.view.step(ViewStep::ShaftEntrySetup);
                self.view.rotation = Rotation::seeded(self.view.room.rotation)?;
            }
            DoorRule::FromCeresElevatorShaft => self.view.step(ViewStep::ShaftExitSetup),
            DoorRule::Nothing => {}
        }
        Ok(closed)
    }
}

impl RoomGrid for State {
    fn cell(&self, at: types::Cell) -> RoomCell {
        self.index(at)
            .and_then(|index| self.cells.get(index))
            .copied()
            .and_then(room_cell)
            .unwrap_or_else(|| RoomCell {
                kind: CellKind::Air,
                look: Look::default(),
                mark: CellMark(0),
            })
    }
}

#[cfg(test)]
mod tests;
