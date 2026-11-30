use types::room_cell::{
    CellKind, DoorMark, DoorPlace, Mark, ReactingBody, ReactingKind, ReactingMark, ReactsTo,
    RoomCell, ShapeNumber, SlopeMark, StandInWay,
};
use types::{Flip, Look, Picture};

use super::{Block, BlockKind, Slope, Tile, TileNumber};

const DOOR_FLAG: u8 = 0x80;

#[must_use]
pub fn cell_kind(kind: BlockKind) -> CellKind {
    let reacting = |reacts_to, body| CellKind::Reacting(ReactingKind { reacts_to, body });
    match kind {
        BlockKind::Air(_) => CellKind::Air,
        BlockKind::Slope(_) => CellKind::Slope,
        BlockKind::SpikeAir(_) => CellKind::AirWithSpikes,
        BlockKind::SpecialAir(_) => reacting(ReactsTo::Touches, ReactingBody::Air),
        BlockKind::ShootableAir(_) => reacting(ReactsTo::Shots, ReactingBody::Air),
        BlockKind::HorizontalExtension(_) => CellKind::StandIn(StandInWay::Across),
        BlockKind::UnusedAir(_) => CellKind::PlainAir,
        BlockKind::BombableAir(_) => reacting(ReactsTo::Bombs, ReactingBody::Air),
        BlockKind::Solid(_) => CellKind::Solid,
        BlockKind::Door(_) => CellKind::Door,
        BlockKind::Spike(_) => CellKind::Spikes,
        BlockKind::Special(_) => reacting(ReactsTo::Touches, ReactingBody::Block),
        BlockKind::Shootable(_) => reacting(ReactsTo::Shots, ReactingBody::Block),
        BlockKind::VerticalExtension(_) => CellKind::StandIn(StandInWay::Down),
        BlockKind::Grapple(_) => CellKind::GrappleBlock,
        BlockKind::Bombable(_) => reacting(ReactsTo::Bombs, ReactingBody::Block),
    }
}

fn nybble(kind: CellKind) -> u8 {
    let reacting = |reacts_to, body| match (reacts_to, body) {
        (ReactsTo::Touches, ReactingBody::Air) => 0x3,
        (ReactsTo::Shots, ReactingBody::Air) => 0x4,
        (ReactsTo::Bombs, ReactingBody::Air) => 0x7,
        (ReactsTo::Touches, ReactingBody::Block) => 0xb,
        (ReactsTo::Shots, ReactingBody::Block) => 0xc,
        (ReactsTo::Bombs, ReactingBody::Block) => 0xf,
    };
    match kind {
        CellKind::Air => 0x0,
        CellKind::Slope => 0x1,
        CellKind::AirWithSpikes => 0x2,
        CellKind::StandIn(StandInWay::Across) => 0x5,
        CellKind::PlainAir => 0x6,
        CellKind::Solid => 0x8,
        CellKind::Door => 0x9,
        CellKind::Spikes => 0xa,
        CellKind::StandIn(StandInWay::Down) => 0xd,
        CellKind::GrappleBlock => 0xe,
        CellKind::Reacting(ReactingKind { reacts_to, body }) => reacting(reacts_to, body),
    }
}

#[must_use]
pub fn look(tile: Tile) -> Option<Look> {
    Some(Look {
        picture: Picture::new(tile.number.0)?,
        flip: flip(tile.x_flip, tile.y_flip),
    })
}

#[must_use]
pub fn layout_mark(kind: BlockKind) -> Option<Mark> {
    let bts = kind.cartridge_bts()?;
    Some(match kind {
        BlockKind::Air(_)
        | BlockKind::UnusedAir(_)
        | BlockKind::Solid(_)
        | BlockKind::SpikeAir(_)
        | BlockKind::Spike(_)
        | BlockKind::Grapple(_) => Mark::Number(bts),
        BlockKind::Door(door) => Mark::Door(DoorMark {
            door: DoorPlace::new(u8::try_from(door.place()).ok()?)?,
            flag: bts & DOOR_FLAG != 0,
        }),
        BlockKind::Slope(slope) => Mark::Slope(SlopeMark {
            shape: ShapeNumber::new(u8::try_from(slope.shape).ok()?)?,
            flip: flip(slope.x_flip, slope.y_flip),
            flag: slope.bit5,
        }),
        BlockKind::HorizontalExtension(offset) | BlockKind::VerticalExtension(offset) => {
            Mark::Reach(offset.0)
        }
        BlockKind::SpecialAir(_)
        | BlockKind::ShootableAir(_)
        | BlockKind::BombableAir(_)
        | BlockKind::Special(_)
        | BlockKind::Shootable(_)
        | BlockKind::Bombable(_) => return None,
    })
}

#[must_use]
pub fn room_cell(block: Block, reacting: Option<ReactingMark>) -> Option<RoomCell> {
    let mark = match layout_mark(block.kind) {
        Some(mark) => mark,
        None => Mark::Reacting(reacting?),
    };
    Some(RoomCell {
        kind: cell_kind(block.kind),
        mark,
        look: look(block.tile)?,
    })
}

#[must_use]
pub fn block(cell: &RoomCell) -> Block {
    let bts = match &cell.mark {
        Mark::Number(number) | Mark::Reacting(ReactingMark { number, .. }) => *number,
        Mark::Door(door) => door.door.get() | if door.flag { DOOR_FLAG } else { 0 },
        Mark::Slope(slope) => {
            let (x_flip, y_flip) = flips(slope.flip);
            BlockKind::Slope(Slope {
                shape: slope.shape.get().into(),
                bit5: slope.flag,
                x_flip,
                y_flip,
            })
            .cartridge_bts()
            .unwrap_or_default()
        }
        Mark::Reach(reach) => {
            let [byte] = reach.to_le_bytes();
            byte
        }
    };
    Block {
        kind: BlockKind::new(nybble(cell.kind), bts),
        tile: tile(cell.look),
    }
}

#[must_use]
pub const fn tile(look: Look) -> Tile {
    let (x_flip, y_flip) = flips(look.flip);
    Tile {
        number: TileNumber(look.picture.index()),
        x_flip,
        y_flip,
    }
}

const fn flip(across: bool, down: bool) -> Flip {
    match (across, down) {
        (false, false) => Flip::None,
        (true, false) => Flip::Across,
        (false, true) => Flip::Down,
        (true, true) => Flip::Both,
    }
}

const fn flips(flip: Flip) -> (bool, bool) {
    match flip {
        Flip::None => (false, false),
        Flip::Across => (true, false),
        Flip::Down => (false, true),
        Flip::Both => (true, true),
    }
}
