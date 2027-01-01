#![cfg(not(doctest))]

use core::num::Wrapping;

use enum_map::{Enum, EnumMap};

pub use serde;

pub mod bounded;
pub mod ceres_shaft;
mod contact_box_offsets;
pub use contact_box_offsets::ContactBoxOffsets;
pub mod file_select;
pub mod item_controls;
pub mod keyed;
pub mod motion;
pub mod options;
pub mod program;
pub mod quake;
pub mod room_cell;
pub mod save_files;
mod shape_fault;
pub use shape_fault::ShapeError;
pub mod suit;
pub mod supplies;
pub mod weapons;

pub type Fixed = Wrapping<u32>;

pub type Px = Wrapping<u16>;

#[must_use]
pub fn fixed(pixel: Px, sub: u16) -> Fixed {
    let Wrapping(whole) = pixel;
    Wrapping(u32::from(whole) << PIXEL_BITS | u32::from(sub))
}

#[must_use]
pub fn px(pixel: Px) -> Fixed {
    fixed(pixel, 0)
}

const PIXEL_BITS: u32 = 16;
const BYTE: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedWords {
    pub pixel: u16,
    pub sub: u16,
}

pub trait Parts {
    fn words(self) -> FixedWords;
    fn pixel(self) -> Px;
    fn sub(self) -> u16;
    fn to_8_8(self) -> Px;
    fn with_sub(self, sub: u16) -> Fixed;
    fn is_negative(&self) -> bool;
    fn size(self) -> Fixed;
}

impl Parts for Fixed {
    fn words(self) -> FixedWords {
        let [a, b, c, d] = self.0.to_be_bytes();
        FixedWords {
            pixel: u16::from_be_bytes([a, b]),
            sub: u16::from_be_bytes([c, d]),
        }
    }
    fn pixel(self) -> Px {
        Wrapping(self.words().pixel)
    }
    fn sub(self) -> u16 {
        self.words().sub
    }
    fn to_8_8(self) -> Px {
        let FixedWords { pixel, sub } = self.words();
        Wrapping(pixel << BYTE | sub >> BYTE)
    }
    fn with_sub(self, sub: u16) -> Fixed {
        fixed(self.pixel(), sub)
    }
    fn is_negative(&self) -> bool {
        self.0.cast_signed() < 0
    }
    fn size(self) -> Fixed {
        if self.is_negative() { -self } else { self }
    }
}

pub const ZERO: Fixed = Wrapping(0);

pub const PIXEL: Fixed = Wrapping(1 << PIXEL_BITS);

#[must_use]
pub const fn is_part_below(a: u16, b: u16) -> bool {
    bounded::subtract_words(a, b).cast_signed() < 0
}

#[must_use]
pub const fn is_pixel_below(Wrapping(a): Px, Wrapping(b): Px) -> bool {
    is_part_below(a, b)
}

#[must_use]
pub const fn shifted_pixel(Wrapping(position): Px, offset: i16) -> Px {
    let bounded::Sum {
        value: low_word,
        carry: _,
    } = bounded::add_words(position, offset.cast_unsigned());
    Wrapping(low_word.get())
}

#[must_use]
pub const fn pixel_displacement(position: Px, origin: Px) -> i16 {
    let Wrapping(position_word) = position;
    let Wrapping(origin_word) = origin;
    bounded::subtract_words(position_word, origin_word).cast_signed()
}

#[must_use]
pub const fn pixel_distance(a: Px, b: Px) -> u16 {
    pixel_displacement(a, b).unsigned_abs()
}

#[must_use]
pub const fn is_below(a: u16, b: u16) -> bool {
    is_part_below(a, b)
}

mod play_time;
pub use play_time::{PlayFrames, PlayHours, PlayMinutes, PlaySeconds, PlayTime};

mod whole_energy;
pub use whole_energy::WholeEnergy;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pair<T> {
    pub x: T,
    pub y: T,
}

impl Pair<Px> {
    #[must_use]
    pub const fn shifted(self, offset: Pair<i16>) -> Self {
        Self {
            x: shifted_pixel(self.x, offset.x),
            y: shifted_pixel(self.y, offset.y),
        }
    }
}

impl<T: Copy> Pair<T> {
    #[must_use]
    pub const fn along(self, h: Heading) -> Oriented<T> {
        if h.is_vertical() {
            Oriented {
                along: self.y,
                across: self.x,
            }
        } else {
            Oriented {
                along: self.x,
                across: self.y,
            }
        }
    }

    #[must_use]
    pub const fn from_along(h: Heading, along: T, across: T) -> Self {
        if h.is_vertical() {
            Self {
                x: across,
                y: along,
            }
        } else {
            Self {
                x: along,
                y: across,
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Oriented<T> {
    pub along: T,
    pub across: T,
}

pub type Position = Pair<Fixed>;

pub type Radius = Pair<Px>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum Heading {
    Down,
    Left,
    Right,
    Up,
}

impl Heading {
    #[must_use]
    pub const fn is_vertical(self) -> bool {
        matches!(self, Self::Up | Self::Down)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    #[must_use]
    pub const fn of(facing: Facing) -> Self {
        if matches!(facing, Facing::Left) {
            Self::Left
        } else {
            Self::Right
        }
    }

    #[must_use]
    pub const fn heading(self) -> Heading {
        match self {
            Self::Left => Heading::Left,
            Self::Right => Heading::Right,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Facing {
    Left,
    Right,
    Screen,
}

impl Facing {
    #[must_use]
    pub const fn back(self) -> Self {
        if matches!(self, Self::Left) {
            Self::Right
        } else {
            Self::Left
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct VerticalSpeed(pub Fixed);

const LONGEST_PUSH: u16 = 45;

bounded_quantity! {
    pub struct PushFrames(Bounded<u8, 0, LONGEST_PUSH>) as u8;
}

impl PushFrames {
    pub const NONE: Self = Self(bounded::Bounded::LOWEST);

    #[must_use]
    pub const fn less_one(self) -> Self {
        Self(self.0.saturating_predecessor())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Hit {
    pub side: Side,
    pub push: PushFrames,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Buttons(pub u16);

pub mod button {
    use super::Buttons;
    pub const RUN: Buttons = Buttons(1);
    pub const JUMP: Buttons = Buttons(2);
    pub const SHOOT: Buttons = Buttons(4);
    pub const LEFT: Buttons = Buttons(8);
    pub const RIGHT: Buttons = Buttons(16);
    pub const UP: Buttons = Buttons(32);
    pub const DOWN: Buttons = Buttons(64);
    pub const AIM_UP: Buttons = Buttons(128);
    pub const AIM_DOWN: Buttons = Buttons(256);
}

impl Buttons {
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        let Self(bits) = other;
        Self(self.0 | bits)
    }

    #[must_use]
    pub const fn intersection(self, other: Self) -> Self {
        let Self(bits) = other;
        Self(self.0 & bits)
    }

    #[must_use]
    pub const fn has_any(self, these: Self) -> bool {
        let Self(shared) = self.intersection(these);
        shared != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum ControllerButton {
    A,
    B,
    X,
    Y,
    L,
    R,
    Start,
    Select,
    Up,
    Down,
    Left,
    Right,
}

impl ControllerButton {
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "A" => Some(Self::A),
            "B" => Some(Self::B),
            "X" => Some(Self::X),
            "Y" => Some(Self::Y),
            "L" => Some(Self::L),
            "R" => Some(Self::R),
            "Start" => Some(Self::Start),
            "Select" => Some(Self::Select),
            "Up" => Some(Self::Up),
            "Down" => Some(Self::Down),
            "Left" => Some(Self::Left),
            "Right" => Some(Self::Right),
            _ => None,
        }
    }
}

pub type Cell = Pair<u16>;

const CELL_BITS: u32 = 4;

const IN_CELL: u16 = 15;

const LAST_CELL: u16 = 4_095;

const MOST_CELLS: u16 = LAST_CELL + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "Cell", into = "Cell")]
pub struct GridCell {
    x: u16,
    y: u16,
}

impl GridCell {
    #[must_use]
    pub const fn new(x: u16, y: u16) -> Option<Self> {
        if x <= LAST_CELL && y <= LAST_CELL {
            Some(Self { x, y })
        } else {
            None
        }
    }

    #[must_use]
    pub const fn holding(at: Pair<Px>) -> Self {
        let Pair {
            x: Wrapping(x),
            y: Wrapping(y),
        } = at;
        Self {
            x: x >> CELL_BITS,
            y: y >> CELL_BITS,
        }
    }

    #[must_use]
    pub const fn x(self) -> u16 {
        self.x
    }

    #[must_use]
    pub const fn y(self) -> u16 {
        self.y
    }
}

impl TryFrom<Cell> for GridCell {
    type Error = ShapeError;

    fn try_from(cell: Cell) -> Result<Self, Self::Error> {
        Self::new(cell.x, cell.y).ok_or(ShapeError::OutsideGrid)
    }
}

impl From<GridCell> for Cell {
    fn from(cell: GridCell) -> Self {
        Self {
            x: cell.x,
            y: cell.y,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SpanWay {
    Down,
    Left,
    Right,
}

bounded_quantity! {
    #[derive(Hash)]
    pub struct SpanLength(Bounded<u16, 1, MOST_CELLS>) as u16;
}

impl SpanLength {
    pub const ONE: Self = Self(bounded::Bounded::LOWEST);

    #[must_use]
    pub const fn across(near: Px, far: Px) -> Self {
        let Wrapping(near_pixels) = near;
        let Wrapping(far_pixels) = far;
        let aligned_near = near_pixels & !IN_CELL;
        let cells = bounded::subtract_words(far_pixels, aligned_near) >> CELL_BITS;
        Self(bounded::Bounded::clamped(cells.wrapping_add(1)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Span {
    pub first: GridCell,
    pub way: SpanWay,
    pub length: SpanLength,
}

impl Span {
    #[must_use]
    pub const fn one(cell: GridCell) -> Self {
        Self {
            first: cell,
            way: SpanWay::Right,
            length: SpanLength::ONE,
        }
    }

    pub fn geometric_cells(self) -> impl Iterator<Item = GridCell> {
        core::iter::successors(Some(self.first), move |&at| {
            Some(match self.way {
                SpanWay::Down => GridCell {
                    y: at.y.wrapping_add(1) & LAST_CELL,
                    ..at
                },
                SpanWay::Left => GridCell {
                    x: at.x.wrapping_sub(1) & LAST_CELL,
                    ..at
                },
                SpanWay::Right => GridCell {
                    x: at.x.wrapping_add(1) & LAST_CELL,
                    ..at
                },
            })
        })
        .take(usize::from(self.length.get()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Way {
    Move(Heading),
    Look,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Touch {
    pub cell: Cell,
    pub way: Way,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ReachedTouch {
    pub touch: Touch,
    pub room_cell: Cell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum InsidePoint {
    Top,
    Centre,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InsideTouch {
    pub cell: Cell,
    pub room_cell: Cell,
    pub point: InsidePoint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Quarter {
    Open,
    Solid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Block {
    Air,
    Solid,
    Answered,
    Slope(Slope),
    Stepped([[Quarter; 2]; 2]),
    StandsFor(Option<GridCell>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpanCell {
    pub cell: Cell,
    pub block: Block,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Parity {
    Even,
    Odd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SlopeFaces {
    Ceiling,
    Floor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SlopeFactor(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Slope {
    pub faces: SlopeFaces,
    pub depth: [Px; 16],
    pub factor: SlopeFactor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Hitbox {
    pub centre: Pair<Px>,
    pub radius: Radius,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPassage {
    Blocked,
    Open,
}

pub trait World {
    type Reason;
    fn span_cell(&self, span: Span, number: usize) -> Result<SpanCell, Self::Reason>;

    fn inside_sample(&self, cell: GridCell) -> Result<SpanCell, Self::Reason> {
        self.span_cell(Span::one(cell), 0)
    }

    fn lets_through(&self, cell: Cell, way: Way) -> Result<TouchPassage, Self::Reason>;
    fn solid_enemies(&self) -> &[Hitbox];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum RoomPreparation {
    Ready,
    Preparing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum RoomLock {
    Open,
    Locked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum PadHold {
    Released,
    Holding,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize,
)]
pub enum Membership {
    #[default]
    Absent,
    Present,
}

#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Set<K: Enum>(EnumMap<K, Membership>);

impl<K: Enum> Default for Set<K> {
    fn default() -> Self {
        Self(EnumMap::default())
    }
}

impl<K: Enum> Clone for Set<K> {
    fn clone(&self) -> Self {
        Self(EnumMap::from_fn(|member| self.0[member]))
    }
}

impl<K: Enum> Copy for Set<K> where K::Array<Membership>: Copy {}

fn membership<K>(member: K, includes: &mut impl FnMut(K) -> bool) -> Membership {
    if includes(member) {
        Membership::Present
    } else {
        Membership::Absent
    }
}

impl<K: Enum> Set<K> {
    pub fn from_fn(mut includes: impl FnMut(K) -> bool) -> Self {
        Self(EnumMap::from_fn(|member| membership(member, &mut includes)))
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.values().all(|&member| member == Membership::Absent)
    }

    #[must_use]
    pub fn contains(&self, member: K) -> bool {
        self.0[member] == Membership::Present
    }

    #[must_use]
    pub fn membership(&self, member: K) -> Membership {
        self.0[member]
    }

    pub fn insert(&mut self, member: K) {
        self.0[member] = Membership::Present;
    }

    fn with(mut self, member: K) -> Self {
        self.insert(member);
        self
    }

    pub fn remove(&mut self, member: K) {
        self.0[member] = Membership::Absent;
    }

    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        self.members().any(|member| other.contains(member))
    }

    #[must_use]
    pub fn count(&self) -> Wrapping<u16> {
        self.0
            .values()
            .filter(|&&member| member == Membership::Present)
            .map(|_| Wrapping(1))
            .sum()
    }

    pub fn members(&self) -> impl Iterator<Item = K> {
        self.0.iter().filter_map(|(key, &member)| match member {
            Membership::Present => Some(key),
            Membership::Absent => None,
        })
    }
}

impl<K: Enum> FromIterator<K> for Set<K> {
    fn from_iter<T: IntoIterator<Item = K>>(members: T) -> Self {
        members
            .into_iter()
            .fold(Self(EnumMap::default()), Self::with)
    }
}

#[must_use]
pub fn set_of<K: Enum, const N: usize>(members: [K; N]) -> Set<K> {
    members.into_iter().collect()
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Enum,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Area {
    Brinstar,
    Ceres,
    Crateria,
    Maridia,
    Norfair,
    Tourian,
    WreckedShip,
}

impl Area {
    pub const ALL: &[Self] = &[
        Self::Brinstar,
        Self::Ceres,
        Self::Crateria,
        Self::Maridia,
        Self::Norfair,
        Self::Tourian,
        Self::WreckedShip,
    ];
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Enum,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Item {
    Bombs,
    GrappleBeam,
    GravitySuit,
    HiJumpBoots,
    MorphBall,
    ScrewAttack,
    SpaceJump,
    SpeedBooster,
    SpringBall,
    VariaSuit,
    XRayScope,
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Enum,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Beam {
    Charge,
    Ice,
    Plasma,
    Spazer,
    Wave,
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Enum,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Event {
    AcidReceded,
    AnimalsFreed,
    DraygonStatueGrey,
    GlassTunnelBroken,
    KraidStatueGrey,
    LavaQuakeOutrun,
    MetroidRoom1Empty,
    MetroidRoom2Empty,
    MetroidRoom3Empty,
    MetroidRoom4Empty,
    BrainTankBroken,
    PhantoonStatueGrey,
    PlanetAwake,
    RidleyStatueGrey,
    ShaktoolPath,
    TimeBombSet,
    TourianOpen,
    TourianRoomsUnset,
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Enum,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum BossKind {
    MainBoss,
    MiniBoss,
    Torizo,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct DoorwayId(pub u16);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct StationId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum NamedStart {
    LandingSite,
    StationStart,
    Elsewhere,
}

const LAST_PICTURE: u16 = 0x3FF;

bounded_quantity! {
    pub struct Picture(Bounded<u16, 0, LAST_PICTURE>) as u16;
}

impl Default for Picture {
    fn default() -> Self {
        Self(bounded::Bounded::LOWEST)
    }
}

impl Picture {
    #[must_use]
    pub const fn index(self) -> u16 {
        self.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Flip {
    None,
    Across,
    Down,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Look {
    pub picture: Picture,
    pub flip: Flip,
}

impl Default for Look {
    fn default() -> Self {
        Self::unflipped(Picture::default())
    }
}

impl Look {
    #[must_use]
    pub const fn unflipped(picture: Picture) -> Self {
        Self {
            picture,
            flip: Flip::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ScreenKind {
    Closed,
    Open,
    Short,
}

pub type Screen = Pair<u16>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum MetAs {
    Bomb,
    Crumble,
    Shot,
}
