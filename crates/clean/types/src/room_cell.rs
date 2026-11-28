//! The room's cell, shared by every domain that reads or writes the room's grid.
//!
//! A cell has its kind, its mark and its look (blocks' spec §1 and §9.1). What a kind or a mark
//! does is each domain's; this module only holds them, every kind and every detail of a mark
//! kept as the room gives it.

use serde::{Deserialize, Serialize};

use crate::{Flip, Look, MetAs};

/// One 16 px cell of the room: its kind, its mark and the picture it shows.
///
/// A step that changes a cell changes its kind and look, never its mark, so a cell may carry a
/// mark its kind doesn't read (a block that has crumbled into air still carries its block's mark).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomCell {
    /// Its kind.
    pub kind: CellKind,
    /// Its mark, kept as the room gives it.
    pub mark: Mark,
    /// The picture it shows.
    pub look: Look,
}

/// Every kind of cell the room holds (blocks' spec §9.1). Listed alphabetically; the order means
/// nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellKind {
    /// Open air.
    Air,
    /// Air with spikes in it.
    AirWithSpikes,
    /// A door's cell; its mark names its door.
    Door,
    /// A block her grapple holds.
    GrappleBlock,
    /// A second kind of open air, which nothing in the game tells from `Air`.
    PlainAir,
    /// A reacting cell: `BombAir`, `BombBlock`, `ShotAir`, `ShotBlock`, `TouchAir` or
    /// `TouchBlock`; its mark says how it reacts.
    Reacting(ReactingKind),
    /// A sloped or stepped cell; its mark names its shape and its flips.
    Slope,
    /// A plain solid block.
    Solid,
    /// A solid block with spikes.
    Spikes,
    /// `StandInAcross` or `StandInDown`: a cell that stands for another; its mark is its reach.
    StandIn(StandInWay),
}

/// One of the six reacting kinds: what acts on it, and its body. `BombBlock` is a block her bombs
/// act on, `TouchAir` air her touches act on, and so on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactingKind {
    /// What acts on it.
    pub reacts_to: ReactsTo,
    /// Whether she and her shots pass it.
    pub body: ReactingBody,
}

/// What acts on a reacting cell, by the first word of its kind's name. Listed alphabetically.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReactsTo {
    /// Her bombs: `BombAir`, `BombBlock`.
    Bombs,
    /// Her shots: `ShotAir`, `ShotBlock` (a door's cap among them).
    Shots,
    /// Her touches: `TouchAir` (the scroll cells, the plants, quicksand), `TouchBlock` (the
    /// crumble and speed blocks, the stations' cells, the items' cells).
    Touches,
}

/// A reacting cell's body. Listed alphabetically; the order means nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReactingBody {
    /// Reacting air: she and her shots pass it.
    Air,
    /// A block: solid by its body.
    Block,
}

/// The way a stand-in stands for another cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StandInWay {
    /// `StandInAcross`: along the room's rows, in its reading order.
    Across,
    /// `StandInDown`: along its column.
    Down,
}

/// A cell's mark, in the form the kind the room gave it with reads it (blocks' spec §1, Marks).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mark {
    /// The mark of `Air`, `PlainAir` and `Solid`, which nothing reads, and of `AirWithSpikes`,
    /// `GrappleBlock` and `Spikes`, which their part reads: a number, 0 to 255.
    Number(u8),
    /// A door's cell's mark.
    Door(DoorMark),
    /// A slope cell's mark.
    Slope(SlopeMark),
    /// A stand-in's reach, −128 to 127 cells.
    Reach(i8),
    /// A reacting cell's mark.
    Reacting(ReactingMark),
}

/// A door's cell's mark: which door it is, and a yes-or-no the blocks never read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoorMark {
    /// Which of the room's doors it is, by its place among them.
    pub door: DoorPlace,
    /// A yes-or-no that this spec never reads; kept as the room gives it.
    pub flag: bool,
}

/// The most places a door's mark can name: 0 to 127.
const LAST_DOOR_PLACE: u8 = 127;

/// Where a door stands among the room's doors, from 0 to 127.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct DoorPlace(u8);

impl DoorPlace {
    /// The place `place`, if a mark can name it (0 to 127).
    #[must_use]
    pub const fn new(place: u8) -> Option<Self> {
        if place <= LAST_DOOR_PLACE {
            Some(Self(place))
        } else {
            None
        }
    }

    /// Its number in the room's doors, from 0.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for DoorPlace {
    type Error = &'static str;

    fn try_from(place: u8) -> Result<Self, Self::Error> {
        Self::new(place).ok_or("a door's place is 0 to 127")
    }
}

impl From<DoorPlace> for u8 {
    fn from(place: DoorPlace) -> Self {
        place.get()
    }
}

/// A slope cell's mark: its shape, its flips, and a flag nothing reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlopeMark {
    /// Its shape among the room's slope shapes.
    pub shape: ShapeNumber,
    /// Whether it is flipped across, down, both or neither.
    pub flip: Flip,
    /// A flag nothing reads; kept.
    pub flag: bool,
}

/// The last shape a slope cell's mark can name: shapes are numbered 0 to 31.
const LAST_SHAPE: u8 = 31;

/// How many shapes a slope cell's mark can name: 32, numbered 0 to 31.
pub const SHAPE_COUNT: usize = 32;

/// A slope shape's number, 0 to 31.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct ShapeNumber(u8);

impl ShapeNumber {
    /// The shape `number`, if a mark can name it (0 to 31).
    #[must_use]
    pub const fn new(number: u8) -> Option<Self> {
        if number <= LAST_SHAPE {
            Some(Self(number))
        } else {
            None
        }
    }

    /// Its number.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for ShapeNumber {
    type Error = &'static str;

    fn try_from(number: u8) -> Result<Self, Self::Error> {
        Self::new(number).ok_or("a slope's shape is 0 to 31")
    }
}

impl From<ShapeNumber> for u8 {
    fn from(number: ShapeNumber) -> Self {
        number.get()
    }
}

/// A reacting cell's mark: the room's number for it, what it means, and whether she holds a place
/// when she is inside it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactingMark {
    /// The room's number for the mark, 0 to 255; kept.
    pub number: u8,
    /// What the mark is, which the room's loading gives with it.
    pub means: MarkMeaning,
    /// Whether she holds a place when she is inside the cell.
    pub inside: Inside,
}

/// What a reacting cell's mark is (blocks' spec §1, Marks).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MarkMeaning {
    /// One of the room's imported reactions, by its name.
    Reaction(ReactionName),
    /// A scroll cell.
    Scroll,
    /// A cell that reacts to nothing but holds a place, met as this family's blocks.
    Nothing(MetAs),
    /// A cell that reacts to nothing and takes no place.
    Inert,
    /// A cell of another part (a door's cap, an item, a station, quicksand), with what the hits
    /// meet it as.
    Other(OtherMetAs),
}

/// The name of one of the room's imported reactions.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ReactionName(pub String);

/// What the hits meet a cell marked `Other` as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OtherMetAs {
    /// No family's blocks: only its part answers it.
    NoFamily,
    /// Crumble blocks, as a station's access cells and a save station are.
    Crumble,
}

/// Whether she holds a place when she is inside a reacting cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Inside {
    /// Her being inside it holds no place.
    HoldsNoPlace,
    /// While it is reacting air, each of her points inside it holds a place until the run.
    HoldsPlace,
}
