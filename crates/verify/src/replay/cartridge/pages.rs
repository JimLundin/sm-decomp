#![cfg(test)]

use crate::replay::compare::Observation;
use import::reader::{Reader, RomAddress};

pub(crate) struct CartridgePages {
    pub(crate) station: [Observation; 3],
    pub(crate) flash: [Observation; 2],
    pub(crate) zebes: [Observation; 4],
}

fn part(bytes: &[u8], span: std::ops::Range<usize>) -> &[u8] {
    bytes
        .get(span)
        .expect("the decompressed page holds the span")
}

impl CartridgePages {
    pub(crate) fn read(read: Reader<'_>) -> Self {
        let decompress = |bank, address| read.decompressed(RomAddress::new(bank, address)).unwrap();
        let field = |name: &str, bytes| Observation {
            field: name.into(),
            bytes,
        };
        let maps = decompress(0x96, 0xfe69);
        let page_input = part(&maps, 0x600..0xc00);
        let outside = read.byte(RomAddress::new(0x8b, 0xc1b8)).unwrap();
        let station = page_input
            .iter()
            .copied()
            .chain(std::iter::repeat(outside))
            .take(0x4000)
            .collect();
        let pixels = decompress(0x95, 0xa82f);
        let shared_pixels = part(&pixels, 0..0x4000);
        let common = read.bytes(RomAddress::new(0x9a, 0xd200), 0x1a00).unwrap();
        let space = decompress(0x96, 0xd10a);
        let sprites = [common, part(&space, 0x1a00..0x4000)].concat();
        let flat = decompress(0x97, 0x8adb);
        let graphics = decompress(0x96, 0xec76);
        Self {
            station: [
                field("explosion.map", station),
                field("explosion.plane-tiles", shared_pixels.to_vec()),
                field("explosion.sprite-tiles", sprites),
            ],
            flash: [
                field("explosion.ship-front", part(&maps, 0..0x300).to_vec()),
                field("explosion.empty-lower", part(&maps, 0xc00..0xf00).to_vec()),
            ],
            zebes: [
                field("zebes.pages.ship", part(&maps, 0x300..0x600).to_vec()),
                field("zebes.pages.ship-tiles", shared_pixels.to_vec()),
                field("zebes.pages.flat", part(&flat, 0..0x800).to_vec()),
                field("zebes.pages.tiles", part(&graphics, 0..0x4000).to_vec()),
            ],
        }
    }
}
