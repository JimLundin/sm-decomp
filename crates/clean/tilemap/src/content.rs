use std::collections::BTreeMap;

use core::num;

use crate::block_program::Reaction;
use crate::cells::RoomCells;
use serde::{Deserialize, Serialize};
use types::room_cell::{
    CellKind, DoorPlace, Mark, ReactionName, RoomMarkFlag, ShapeNumber, SlopeMark, TerrainGeometry,
};
use types::{Cell, DoorwayId, Flip, Quarter, Slope, SlopeFaces, SlopeFactor, bounded_quantity};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomContent {
    pub reactions: BTreeMap<ReactionName, Reaction>,
    pub doors: DoorExits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoorLeads {
    ToAnotherRoom(DoorwayId),
    Nowhere,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoorExit {
    pub key: DoorPlace,
    pub exit: DoorLeads,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuplicateDoor(pub DoorPlace);

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct DoorExits {
    rows: Vec<DoorExit>,
    #[serde(skip)]
    by_place: BTreeMap<DoorPlace, DoorLeads>,
}

impl DoorExits {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            rows: Vec::new(),
            by_place: BTreeMap::new(),
        }
    }

    pub fn new(rows: impl IntoIterator<Item = DoorExit>) -> Result<Self, DuplicateDoor> {
        let mut exits = Self::empty();
        for row in rows {
            exits.declare(row)?;
        }
        Ok(exits)
    }

    fn declare(&mut self, row: DoorExit) -> Result<(), DuplicateDoor> {
        let std::collections::btree_map::Entry::Vacant(entry) = self.by_place.entry(row.key) else {
            return Err(DuplicateDoor(row.key));
        };
        let _ = entry.insert(row.exit);
        self.rows.push(row);
        Ok(())
    }

    pub fn iter(&self) -> impl Iterator<Item = &DoorExit> {
        self.rows.iter()
    }
}

impl<'de> Deserialize<'de> for DoorExits {
    fn deserialize<D: serde::Deserializer<'de>>(reader: D) -> Result<Self, D::Error> {
        let rows = Vec::<DoorExit>::deserialize(reader)?;
        Self::new(rows).map_err(|DuplicateDoor(place)| {
            serde::de::Error::custom(format!("duplicate door declaration for {}", place.0))
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlopeShapes(pub BTreeMap<ShapeNumber, SlopeShape>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
        self.doors.by_place.get(&place).copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingShape(pub ShapeNumber);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlopeRefusal {
    MissingShape(MissingShape),
    Outside(Cell),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedSlope {
    pub at: Cell,
    pub shape: ShapeNumber,
    pub flip: Flip,
    pub flag: RoomMarkFlag,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedSlopes(pub Vec<PackedSlope>);

impl PackedSlopes {
    fn slopes(&self) -> &[PackedSlope] {
        &self.0
    }

    #[must_use]
    pub fn at(&self, at: Cell) -> Option<&PackedSlope> {
        self.0.iter().find(|slope| slope.at == at)
    }
}

impl SlopeShapes {
    pub fn place_packed(
        &self,
        cells: &mut RoomCells,
        slopes: &PackedSlopes,
    ) -> Result<(), SlopeRefusal> {
        let marks = slopes
            .slopes()
            .iter()
            .map(|&slope| self.placed(cells, slope))
            .collect::<Result<Vec<PlacedSlope>, SlopeRefusal>>()?;
        stamp_all(cells, marks);
        Ok(())
    }

    fn placed(&self, cells: &RoomCells, slope: PackedSlope) -> Result<PlacedSlope, SlopeRefusal> {
        let _ = cells.get(slope.at).ok_or(SlopeRefusal::Outside(slope.at))?;
        let mark = self
            .resolve(slope.shape, slope.flip, slope.flag)
            .map_err(SlopeRefusal::MissingShape)?;
        Ok(PlacedSlope { at: slope.at, mark })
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

struct PlacedSlope {
    at: Cell,
    mark: SlopeMark,
}

impl PlacedSlope {
    fn stamp(self, cells: &mut RoomCells) {
        if let Some(cell) = cells.get_mut(self.at) {
            cell.kind = CellKind::Slope;
            cell.mark = Mark::Slope(self.mark);
        }
    }
}

fn stamp_all(cells: &mut RoomCells, marks: Vec<PlacedSlope>) {
    for slope in marks {
        slope.stamp(cells);
    }
}

const FAR_PAST: u8 = 17;

impl SlopeShape {
    #[must_use]
    pub fn oriented(self, flip: Flip) -> TerrainGeometry {
        match self {
            Self::Square(quarters) => TerrainGeometry::Quarters(orient_quarters(quarters, flip)),
            Self::Surface { depths, factor } => orient_surface(depths, factor, flip),
        }
    }
}

fn orient_surface(depths: [SurfaceDepth; 16], factor: SlopeFactor, flip: Flip) -> TerrainGeometry {
    let across = matches!(flip, Flip::Across | Flip::Both);
    let down = matches!(flip, Flip::Down | Flip::Both);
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
