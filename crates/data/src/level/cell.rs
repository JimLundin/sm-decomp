use types::room_cell::{
    CellKind, Mark, ReactingBody, ReactingKind, ReactingMark, ReactsTo, RoomCell, StandInWay,
};
use types::{Flip, Look, Picture};

use super::{Block, BlockKind, Tile, TileNumber, door_bts};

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
pub const fn layout_mark(kind: BlockKind) -> Option<Mark> {
    Some(match kind {
        BlockKind::Air(raw)
        | BlockKind::UnusedAir(raw)
        | BlockKind::Solid(raw)
        | BlockKind::SpikeAir(raw)
        | BlockKind::Spike(raw)
        | BlockKind::Grapple(raw) => Mark::Number(raw.0),
        BlockKind::Door(door) => Mark::Door(door),
        BlockKind::HorizontalExtension(offset) | BlockKind::VerticalExtension(offset) => {
            Mark::Reach(offset.0)
        }
        BlockKind::Slope(_)
        | BlockKind::SpecialAir(_)
        | BlockKind::ShootableAir(_)
        | BlockKind::BombableAir(_)
        | BlockKind::Special(_)
        | BlockKind::Shootable(_)
        | BlockKind::Bombable(_) => return None,
    })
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
pub fn block(cell: &RoomCell, source: BlockKind) -> Block {
    let kind = match (cell.kind, &cell.mark, source) {
        (CellKind::Door, Mark::Door(door), _) => BlockKind::Door(*door),
        (CellKind::Slope, Mark::Slope(_), source @ BlockKind::Slope(_)) => source,
        (kind, mark, source) => BlockKind::new(nybble(kind), packed_mark(mark, source)),
    };
    Block {
        kind,
        tile: tile(cell.look),
    }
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
    let (x_flip, y_flip) = flips(look.flip);
    Tile {
        number: TileNumber(look.picture.index()),
        x_flip,
        y_flip,
    }
}

pub fn packed_mark(mark: &Mark, source: BlockKind) -> u8 {
    match mark {
        Mark::Number(number) | Mark::Reacting(ReactingMark { number, .. }) => *number,
        Mark::Door(door) => door_bts(*door).unwrap_or_default(),
        Mark::Slope(_) => source.cartridge_bts().unwrap_or_default(),
        Mark::Reach(reach) => {
            let [byte] = reach.to_le_bytes();
            byte
        }
    }
}

pub(super) const fn flip(across: bool, down: bool) -> Flip {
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
