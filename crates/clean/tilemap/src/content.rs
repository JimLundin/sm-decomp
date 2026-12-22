use std::collections::BTreeMap;

use core::num;

use crate::block_program::Reaction;
use crate::cells::RoomCells;
use types::room_cell::{
    CellKind, DoorPlace, Mark, ReactionName, RoomCell, RoomMarkFlag, ShapeNumber, SlopeMark,
    TerrainGeometry,
};
use types::serde::{Deserialize, Serialize};
use types::{Cell, DoorwayId, Flip, Quarter, Slope, SlopeFaces, SlopeFactor, bounded_quantity};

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
    Square([[Quarter; 2]; 2]),
    Surface {
        depths: [SurfaceDepth; 16],
        factor: SlopeFactor,
    },
}

bounded_quantity! {
    pub struct SurfaceDepth(Bounded<u8, 0, 31>) as u8;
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
    pub flag: RoomMarkFlag,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde")]
pub struct PackedSlopes(pub Vec<PackedSlope>);

impl SlopeShapes {
    pub fn place_packed(
        &self,
        cells: &mut RoomCells,
        slopes: &PackedSlopes,
    ) -> Result<(), SlopeRefusal> {
        let marks = slopes
            .0
            .iter()
            .map(|slope| {
                let _ = cells.get(slope.at).ok_or(SlopeRefusal::Outside(slope.at))?;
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
        flag: RoomMarkFlag,
    ) -> Result<SlopeMark, MissingShape> {
        let found = self.0.get(&shape).ok_or(MissingShape(shape))?;
        Ok(SlopeMark {
            geometry: found.oriented(flip),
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
        let (depths, factor) = match self {
            Self::Square(quarters) => {
                return TerrainGeometry::Quarters(orient_quarters(quarters, flip));
            }
            Self::Surface { depths, factor } => (depths, factor),
        };
        let mut depth = depths.map(|depth| num::Wrapping(u16::from(depth.get().min(FAR_PAST))));
        if across {
            depth.reverse();
        }
        TerrainGeometry::Surface(Slope {
            faces: if down {
                SlopeFaces::Ceiling
            } else {
                SlopeFaces::Floor
            },
            depth,
            factor,
        })
    }
}

const fn orient_quarters(
    [[top_left, top_right], [bottom_left, bottom_right]]: [[Quarter; 2]; 2],
    flip: Flip,
) -> [[Quarter; 2]; 2] {
    match flip {
        Flip::None => [[top_left, top_right], [bottom_left, bottom_right]],
        Flip::Across => [[top_right, top_left], [bottom_right, bottom_left]],
        Flip::Down => [[bottom_left, bottom_right], [top_left, top_right]],
        Flip::Both => [[bottom_right, bottom_left], [top_right, top_left]],
    }
}
