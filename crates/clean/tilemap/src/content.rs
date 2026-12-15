use std::collections::BTreeMap;

use core::num;

use crate::block_program::Reaction;
use crate::cells::RoomCells;
use types::room_cell::{
    CellKind, DoorPlace, Mark, ReactionName, RoomCell, ShapeNumber, SlopeMark, TerrainGeometry,
};
use types::serde::{Deserialize, Serialize};
use types::{Cell, DoorwayId, Flip, Slope, SlopeFaces, SlopeFactor};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct RoomContent {
    pub reactions: BTreeMap<ReactionName, Reaction>,
    pub doors: Vec<DoorExit>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum DoorLeads {
    ToAnotherRoom(DoorwayId),
    Nowhere,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct DoorExit {
    pub key: DoorPlace,
    pub exit: DoorLeads,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct SlopeShapes(pub BTreeMap<ShapeNumber, SlopeShape>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum SlopeShape {
    Square([[bool; 2]; 2]),
    Surface {
        depths: [SurfaceDepth; 16],
        factor: SlopeFactor,
    },
}

const DEEPEST: u8 = 31;

#[derive(Deserialize)]
#[serde(crate = "types::serde", rename = "SurfaceDepth")]
struct SavedSurfaceDepth(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde", try_from = "SavedSurfaceDepth")]
pub struct SurfaceDepth(u8);

impl SurfaceDepth {
    #[must_use]
    pub const fn new(pixels: u8) -> Option<Self> {
        if pixels <= DEEPEST {
            Some(Self(pixels))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<SavedSurfaceDepth> for SurfaceDepth {
    type Error = &'static str;

    fn try_from(saved: SavedSurfaceDepth) -> Result<Self, Self::Error> {
        Self::new(saved.0).ok_or("a surface column's depth is 0 to 31 pixels")
    }
}

impl RoomContent {
    #[must_use]
    pub fn reaction(&self, name: &ReactionName) -> Option<&Reaction> {
        self.reactions.get(name)
    }

    #[must_use]
    pub fn door(&self, place: DoorPlace) -> Option<DoorLeads> {
        self.doors
            .iter()
            .find(|door| door.key == place)
            .map(|door| door.exit)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct MissingShape(pub ShapeNumber);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub enum SlopeRefusal {
    MissingShape(MissingShape),
    Outside(Cell),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct PackedSlope {
    pub at: Cell,
    pub shape: ShapeNumber,
    pub flip: Flip,
    pub flag: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct PackedSlopes(pub Vec<PackedSlope>);

impl SlopeShapes {
    pub fn place(
        &self,
        cell: &mut RoomCell,
        shape: ShapeNumber,
        flip: Flip,
        flag: bool,
    ) -> Result<(), MissingShape> {
        stamp(cell, self.resolve(shape, flip, flag)?);
        Ok(())
    }

    pub fn place_packed(
        &self,
        cells: &mut RoomCells,
        slopes: &PackedSlopes,
    ) -> Result<(), SlopeRefusal> {
        let marks = slopes
            .0
            .iter()
            .map(|slope| {
                cells.get(slope.at).ok_or(SlopeRefusal::Outside(slope.at))?;
                let mark = self
                    .resolve(slope.shape, slope.flip, slope.flag)
                    .map_err(SlopeRefusal::MissingShape)?;
                Ok((slope.at, mark))
            })
            .collect::<Result<Vec<_>, SlopeRefusal>>()?;
        stamp_all(cells, marks);
        Ok(())
    }

    pub fn resolve(
        &self,
        shape: ShapeNumber,
        flip: Flip,
        flag: bool,
    ) -> Result<SlopeMark, MissingShape> {
        let shape = self.0.get(&shape).ok_or(MissingShape(shape))?;
        Ok(SlopeMark {
            geometry: shape.oriented(flip),
            flag,
        })
    }
}

fn stamp(cell: &mut RoomCell, mark: SlopeMark) {
    cell.kind = CellKind::Slope;
    cell.mark = Mark::Slope(mark);
}

fn stamp_all(cells: &mut RoomCells, marks: Vec<(Cell, SlopeMark)>) {
    for (at, mark) in marks {
        if let Some(cell) = cells.get_mut(at) {
            stamp(cell, mark);
        }
    }
}

const FAR_PAST: u8 = 17;

impl SlopeShape {
    #[must_use]
    pub fn oriented(self, flip: Flip) -> TerrainGeometry {
        let across = matches!(flip, Flip::Across | Flip::Both);
        let down = matches!(flip, Flip::Down | Flip::Both);
        match self {
            Self::Square(quarters) => {
                TerrainGeometry::Quarters(mirrored(quarters, down).map(|row| mirrored(row, across)))
            }
            Self::Surface { depths, factor } => TerrainGeometry::Surface(Slope {
                faces: if down {
                    SlopeFaces::Ceiling
                } else {
                    SlopeFaces::Floor
                },
                depth: surface_depth(depths, across),
                factor,
            }),
        }
    }
}

fn surface_depth<const COLUMNS: usize>(
    depths: [SurfaceDepth; COLUMNS],
    across: bool,
) -> [num::Wrapping<u16>; COLUMNS] {
    let mut depth = depths.map(|depth| num::Wrapping(u16::from(depth.get().min(FAR_PAST))));
    if across {
        depth.reverse();
    }
    depth
}

const fn mirrored<T: Copy>([first, second]: [T; 2], flipped: bool) -> [T; 2] {
    if flipped {
        [second, first]
    } else {
        [first, second]
    }
}
