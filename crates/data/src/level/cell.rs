use types::room_cell::{
    CellKind, Mark, ReactingBody, ReactingKind, ReactingMark, ReactsTo, RoomCell, StandInWay,
};
use types::{Flip, Look, Pair, Picture};

use super::{AxisFlip, Block, BlockKind, Bts, Offset, Slope, Tile, TileNumber, door_bts};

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
    let TileNumber(number) = tile.number;
    Some(Look {
        picture: Picture::new(number)?,
        flip: flip(tile.x_flip, tile.y_flip),
    })
}

#[must_use]
pub const fn layout_mark(kind: BlockKind) -> Option<Mark> {
    match kind {
        BlockKind::Air(Bts(raw))
        | BlockKind::UnusedAir(Bts(raw))
        | BlockKind::Solid(Bts(raw))
        | BlockKind::SpikeAir(Bts(raw))
        | BlockKind::Spike(Bts(raw))
        | BlockKind::Grapple(Bts(raw)) => Some(Mark::Number(raw)),
        BlockKind::Door(door) => Some(Mark::Door(door)),
        BlockKind::HorizontalExtension(Offset(offset))
        | BlockKind::VerticalExtension(Offset(offset)) => Some(Mark::Reach(offset)),
        BlockKind::Slope(_)
        | BlockKind::SpecialAir(_)
        | BlockKind::ShootableAir(_)
        | BlockKind::BombableAir(_)
        | BlockKind::Special(_)
        | BlockKind::Shootable(_)
        | BlockKind::Bombable(_) => None,
    }
}

#[must_use]
pub fn room_cell(block: Block, supplied: Option<Mark>) -> Option<RoomCell> {
    let mark = match layout_mark(block.kind) {
        Some(mark) => mark,
        None => supplied?,
    };
    Some(RoomCell {
        kind: cell_kind(block.kind),
        mark,
        look: look(block.tile)?,
    })
}

#[must_use]
pub fn word(kind: CellKind, look: Look) -> u16 {
    Block {
        kind: BlockKind::new(nybble(kind), 0),
        tile: tile(look),
    }
    .word()
}

#[must_use]
pub const fn tile(look: Look) -> Tile {
    let flipped = flips(look.flip);
    Tile {
        number: TileNumber(look.picture.index()),
        x_flip: flipped.x,
        y_flip: flipped.y,
    }
}

#[must_use]
pub fn packed_mark(mark: &Mark, source: Option<Slope>) -> Option<u8> {
    match mark {
        &Mark::Number(number) | &Mark::Reacting(ReactingMark { number, .. }) => Some(number),
        &Mark::Door(door) => door_bts(door),
        Mark::Slope(_) => source?.cartridge_bts(),
        Mark::Reach(reach) => {
            let [byte] = reach.to_le_bytes();
            Some(byte)
        }
    }
}

pub(crate) const fn flip(x: AxisFlip, y: AxisFlip) -> Flip {
    use AxisFlip::{Normal, Reversed};
    match (x, y) {
        (Normal, Normal) => Flip::None,
        (Reversed, Normal) => Flip::Across,
        (Normal, Reversed) => Flip::Down,
        (Reversed, Reversed) => Flip::Both,
    }
}

pub(crate) const fn flips(flip: Flip) -> Pair<AxisFlip> {
    let x = match flip {
        Flip::None | Flip::Down => AxisFlip::Normal,
        Flip::Across | Flip::Both => AxisFlip::Reversed,
    };
    let y = match flip {
        Flip::None | Flip::Across => AxisFlip::Normal,
        Flip::Down | Flip::Both => AxisFlip::Reversed,
    };
    Pair { x, y }
}
