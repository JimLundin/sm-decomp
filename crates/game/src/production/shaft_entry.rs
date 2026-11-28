//! Room loading's wiring of the shaft entry model (`world_shaft_entry`): the room's view, the
//! four closing cells and their placement, carried through the passage.

use crate::state::video::{BgMode, Mode7, Mode7Select};
use canonical::Canonical;
use canonical::model::{Model, Pinned};
use data::assets::world::{DoorRule, RoomSetup};
use data::level::{Block, BlockKind};
use types::ceres_shaft::ShaftView;
use types::shaft_entry::{
    AffineView, CellKind, CellMark, DoorPlacement, HoldTurns, OtherCellKind, PlaceHaze, RoomCell,
    RoomView, RotationDirection, RotationSample, RotationSeed, ScreenMode, ViewSplit,
};
use types::{Flip, Look, Pair, Picture};
use world_shaft_entry::door::{self, FirstBlockScriptTurn, RoomGrid, ShaftVersion};
use world_shaft_entry::view::ViewStep;

/// The model's view of the room, held whole.
pub struct ViewPin;
impl Pinned for ViewPin {
    type State = RoomView;
    const NAME: &'static str = "production-shaft-entry-view";
    const SHAPE: u64 = 0x4301_D615_C8B0_68B0;
}

/// The model's closing placement, held whole.
pub struct PlacementPin;
impl Pinned for PlacementPin {
    type State = DoorPlacement;
    const NAME: &'static str = "production-shaft-entry-placement";
    const SHAPE: u64 = 0xA19A_F65A_1C5F_B313;
}

/// The view before any room setup. No reader tells it apart from another view until the
/// first setup or room build.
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

/// Which haze program the room placed. Its later intensity belongs to world haze.
#[derive(Canonical, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Haze {
    /// The room has not placed a haze program.
    #[default]
    Absent,
    /// The ordinary Ceres haze program.
    Ordinary,
    /// The red escape haze program.
    Red,
}

/// What the incoming doorway and the selected room version install.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    /// The incoming doorway's display rule.
    pub door: DoorRule,
    /// The selected version's setup.
    pub room: RoomSetup,
    /// Ceres Ridley is defeated when the setup selects its haze.
    pub ridley_beaten: bool,
}

/// Residual (#995): the shaft rotation's track position, direction and wait.
///
/// The rotation writes it back as it turns, and the model's seed sets it at the entry setup. A
/// boss-ceres-ridley delta is to own it.
#[derive(Canonical, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rotation {
    /// Signed distance from the centred sample.
    pub sample: i16,
    /// The next sample is toward counterclockwise rotation.
    pub reverse: bool,
    /// Turns held before sampling.
    pub hold: u16,
}

impl Rotation {
    /// Residual (#995): the rotation's track position, direction and wait from the model's
    /// seed.
    ///
    /// Game's bridge: the centred sample is signed distance 0 from the track's centre,
    /// clockwise is the track's forward direction (`reverse` clear) and counterclockwise its
    /// backward one, and the hold passes through.
    ///
    /// # Errors
    /// A seed off the centre, which the bridge doesn't place on the track.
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

/// The room's view: the model's, with the display's HUD mode and affine settings beside it.
#[derive(Canonical, Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    /// The display's usual HUD mode, which the model leaves as it was.
    pub hud: BgMode,
    /// The display's affine outside and mirror settings, which the model leaves as they were.
    pub select: Mode7Select,
    /// The model's view.
    pub room: Model<ViewPin>,
    /// The rotation's own position, seeded by the model.
    pub rotation: Rotation,
}

impl Default for View {
    fn default() -> Self {
        Self {
            hud: BgMode::default(),
            select: Mode7Select::default(),
            room: Model(BEFORE_SETUP),
            rotation: Rotation::default(),
        }
    }
}

impl View {
    /// Whether the display draws the room through its affine transform.
    #[must_use]
    pub fn affine(&self) -> bool {
        self.room.0.affine == AffineView::Enabled
    }

    /// The room mode request, as BGMODE holds it.
    #[must_use]
    pub const fn mode(&self) -> BgMode {
        match self.room.0.mode {
            ScreenMode::Tiled => BgMode::TILED,
            ScreenMode::Affine => BgMode::AFFINE,
        }
    }

    /// The transform the room requests, with the display's settings.
    #[must_use]
    pub fn transform(&self) -> Mode7 {
        let ShaftView { pivot, matrix } = self.room.0.transform;
        Mode7 {
            select: self.select,
            matrix,
            centre: [pivot.x.0, pivot.y.0].map(u16::cast_signed),
        }
    }

    /// Take a room loading step.
    pub const fn step(&mut self, step: ViewStep) {
        self.room.0 = step.apply(self.room.0);
    }
}

/// The built level and entry effects, carried through the passage.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// Width of the built level in cells.
    pub width: u16,
    /// Layer one, row major, including each tile, flip, collision kind and mark.
    pub cells: Vec<Block>,
    /// The pending closing placement.
    pub placement: Model<PlacementPin>,
    /// The room's placed haze program.
    pub haze: Haze,
    /// The affine registers published to the display; before entry they can retain an older transform.
    pub displayed: Mode7,
    /// The room's display request and rotation seed.
    pub view: View,
}

impl Default for State {
    fn default() -> Self {
        Self {
            width: 0,
            cells: Vec::new(),
            placement: Model(DoorPlacement::Absent),
            haze: Haze::Absent,
            displayed: Mode7::default(),
            view: View::default(),
        }
    }
}

/// The cell of a level block.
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

/// The level block of a cell.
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
    /// The place of a cell in the level, if it is in it.
    fn index(&self, at: types::Cell) -> Option<usize> {
        (at.x < self.width).then_some(())?;
        let index = usize::from(at.y)
            .checked_mul(usize::from(self.width))?
            .checked_add(usize::from(at.x))?;
        (index < self.cells.len()).then_some(index)
    }

    /// The block scripts take a turn: the closing placement retires on its first.
    pub const fn run_blocks(&mut self) {
        self.placement.0 = door::block_script_turn(self.placement.0);
    }

    /// The passage fetches the contents: the doorway's view setup and the version's room
    /// setup. Returns the cells the setup closed.
    ///
    /// # Errors
    /// The four closing cells must lie within the destination level; a misplaced anchor leaves
    /// the state intact.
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
            self.placement.0 = pending;
        }
        self.cells = cells;
        let haze_placed = sealed.is_some()
            || matches!(
                setup.room,
                RoomSetup::CeresHaze | RoomSetup::CeresRidleyHaze
            );
        // Residual (#995): the haze the other Ceres rooms place, and its colour by Ridley's
        // defeat, are world haze's.
        self.haze = match (haze_placed, setup.ridley_beaten) {
            (false, _) => Haze::Absent,
            (true, true) => Haze::Red,
            (true, false) => Haze::Ordinary,
        };
        match setup.door {
            DoorRule::ToCeresElevatorShaft => {
                self.view.step(ViewStep::ShaftEntrySetup);
                self.view.rotation = Rotation::seeded(self.view.room.0.rotation)?;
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
mod tests {
    use super::*;

    #[test]
    fn the_escape_setup_closes_four_cells_and_keeps_the_display_settings() {
        let block = Block::new(0x9d12, 19);
        let mut entry = State {
            width: 3,
            cells: vec![block; 18],
            ..State::default()
        };
        entry.view.hud = BgMode(5);
        entry.view.select = Mode7Select(65);
        let setup = Setup {
            door: DoorRule::ToCeresElevatorShaft,
            room: RoomSetup::CeresHazeDoorShut { top: [2, 1] },
            ridley_beaten: true,
        };
        let invalid = Setup {
            room: RoomSetup::CeresHazeDoorShut { top: [2, 3] },
            ..setup
        };
        let before = entry.clone();
        assert!(entry.fetch(invalid).is_err());
        assert_eq!(entry, before);
        let closed = entry.fetch(setup).unwrap();
        assert_eq!(closed.len(), 4);
        assert_eq!(entry.view.hud, BgMode(5));
        assert_eq!(entry.view.transform().select, Mode7Select(65));
        assert_eq!(entry.view.mode(), BgMode::AFFINE);
        assert_eq!(entry.haze, Haze::Red);
        assert_eq!(
            entry.placement.0,
            DoorPlacement::Pending(Pair { x: 2, y: 1 })
        );
        entry.run_blocks();
        assert_eq!(entry.placement.0, DoorPlacement::Absent);
        for (index, actual) in entry.cells.iter().enumerate() {
            assert_eq!(actual.tile, block.tile);
            let sealed = [5, 8, 11, 14].contains(&index);
            assert_eq!(
                actual.kind,
                if sealed {
                    BlockKind::Solid(data::level::Bts(19))
                } else {
                    block.kind
                }
            );
        }
    }

    #[test]
    fn the_pins_hold() {
        assert_eq!(canonical::model::pin_holds::<ViewPin>(), Ok(()));
        assert_eq!(canonical::model::pin_holds::<PlacementPin>(), Ok(()));
    }
}
