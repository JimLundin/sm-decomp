use std::{fmt, io::Write};

use data::assets::Content;
use data::cache;
use import::rom::{Lorom, RomAddress};

mod samus;
mod scenes;

#[derive(Clone, Copy, Debug)]
enum Kind {
    Planar2,
    Planar4,
    TilemapWord,
    AffineMap,
    AffinePixels,
    Palette,
    SpriteDescriptor,
}

#[derive(Clone, Copy)]
enum Origin {
    DirectImport,
    CacheDecode,
}

impl fmt::Display for Origin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::DirectImport => "direct import",
            Self::CacheDecode => "cache decode",
        })
    }
}

struct Check {
    path: Origin,
    planar_2: KindCheck,
    planar_4: KindCheck,
    tilemap_word: KindCheck,
    affine_map: KindCheck,
    affine_pixels: KindCheck,
    palette: KindCheck,
    sprite_descriptor: KindCheck,
}

struct KindCheck {
    path: Origin,
    kind: Kind,
    compared: Option<usize>,
}

impl KindCheck {
    const fn new(path: Origin, kind: Kind) -> Self {
        Self {
            path,
            kind,
            compared: None,
        }
    }

    fn bytes(&mut self, name: &str, actual: Vec<u8>, expected: &[u8]) {
        let different_at =
            |candidate: &[u8]| candidate.iter().zip(expected).position(|(a, b)| a != b);
        let Self { path, kind, .. } = self;
        assert_eq!(
            actual.len(),
            expected.len(),
            "{path} {kind:?} {name} length"
        );
        assert_eq!(
            different_at(&actual),
            None,
            "{path} {kind:?} {name} byte offset"
        );

        let count = self.compared.unwrap_or(0);
        let length = actual.len();
        if count == 0 {
            let mut bytes = actual.into_iter();
            let first = bytes.next().expect("nonempty art fault control");
            let control = Vec::from_iter(core::iter::once(first ^ 1).chain(bytes));
            assert_eq!(
                different_at(&control),
                Some(0),
                "{path} {kind:?} {name} fault control byte offset",
            );
        }
        self.compared = Some(count.saturating_add(length));
    }
}

fn words(bytes: &[u16]) -> Vec<u8> {
    bytes.iter().copied().flat_map(u16::to_le_bytes).collect()
}

fn span(rom: Lorom<'_>, bank: u8, offset: u16, count: usize) -> &[u8] {
    rom.read(RomAddress::new(bank, offset), count)
        .expect("art ROM span")
}

#[test]
#[ignore = "requires the player's ROM"]
fn exact_art_matches_rom_after_import_and_cache_decode() {
    let rom = super::player_rom();
    let imported = import::content(&rom).unwrap();

    let compare = |path: Origin, content: &Content| {
        let mut check = Check {
            path,
            planar_2: KindCheck::new(path, Kind::Planar2),
            planar_4: KindCheck::new(path, Kind::Planar4),
            tilemap_word: KindCheck::new(path, Kind::TilemapWord),
            affine_map: KindCheck::new(path, Kind::AffineMap),
            affine_pixels: KindCheck::new(path, Kind::AffinePixels),
            palette: KindCheck::new(path, Kind::Palette),
            sprite_descriptor: KindCheck::new(path, Kind::SpriteDescriptor),
        };
        scenes::compare(&mut check, rom.lorom(), content);
        samus::compare(&mut check, rom.lorom(), content, &imported.places);
        for kind_check in [
            check.planar_2,
            check.planar_4,
            check.tilemap_word,
            check.affine_map,
            check.affine_pixels,
            check.palette,
            check.sprite_descriptor,
        ] {
            let kind = kind_check.kind;
            let bytes = kind_check.compared.expect("unwitnessed art kind");
            writeln!(
                std::io::stdout().lock(),
                "{path} {kind:?} {bytes} bytes, fault caught at byte 0"
            )
            .unwrap();
        }
    };
    compare(Origin::DirectImport, &imported.content);
    let encoded = cache::encode(content_cache::CARTRIDGE, &imported.content).unwrap();
    let decoded = cache::decode(content_cache::CARTRIDGE, &encoded).unwrap();
    compare(Origin::CacheDecode, &decoded);
}
