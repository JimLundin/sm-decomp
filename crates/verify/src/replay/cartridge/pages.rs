#![cfg(test)]

use crate::replay::compare::Observation;
use import::reader::{Place, Reader};

pub(crate) struct CartridgePages {
    pub(crate) station: [Observation; 3],
    pub(crate) flash: [Observation; 2],
    pub(crate) zebes: [Observation; 4],
}

impl CartridgePages {
    pub(crate) fn read(read: Reader<'_>) -> Self {
        let decompress = |bank, address| read.decompressed(Place::new(bank, address)).unwrap();
        let field = |name: &str, bytes| Observation {
            field: name.into(),
            bytes,
        };
        let maps = decompress(0x96, 0xfe69);
        let page_input = &maps[0x600..0xc00];
        let outside = read.byte(Place::new(0x8b, 0xc1b8)).unwrap();
        let station = page_input
            .iter()
            .copied()
            .chain(std::iter::repeat(outside))
            .take(0x4000)
            .collect();
        let shared_pixels = &decompress(0x95, 0xa82f)[..0x4000];
        let common = read.bytes(Place::new(0x9a, 0xd200), 0x1a00).unwrap();
        let space = decompress(0x96, 0xd10a);
        let sprites = [common, &space[0x1a00..0x4000]].concat();
        let flat = decompress(0x97, 0x8adb);
        let graphics = decompress(0x96, 0xec76);
        Self {
            station: [
                field("explosion.map", station),
                field("explosion.plane-tiles", shared_pixels.to_vec()),
                field("explosion.sprite-tiles", sprites),
            ],
            flash: [
                field("explosion.ship-front", maps[..0x300].to_vec()),
                field("explosion.empty-lower", maps[0xc00..0xf00].to_vec()),
            ],
            zebes: [
                field("zebes.pages.ship", maps[0x300..0x600].to_vec()),
                field("zebes.pages.ship-tiles", shared_pixels.to_vec()),
                field("zebes.pages.flat", flat[..0x800].to_vec()),
                field("zebes.pages.tiles", graphics[..0x4000].to_vec()),
            ],
        }
    }
}
