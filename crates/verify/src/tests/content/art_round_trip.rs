use std::{collections::BTreeMap, io::Write as _};

use data::assets::Content;
use data::cache;
use import::rom::{Lorom, RomAddress};

mod samus;
mod scenes;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Kind {
    Planar2,
    Planar4,
    TilemapWord,
    AffineMap,
    AffinePixels,
    Palette,
    SpriteDescriptor,
}

impl Kind {
    const ALL: [Self; 7] = [
        Self::Planar2,
        Self::Planar4,
        Self::TilemapWord,
        Self::AffineMap,
        Self::AffinePixels,
        Self::Palette,
        Self::SpriteDescriptor,
    ];
}

struct Check {
    path: &'static str,
    compared: BTreeMap<Kind, usize>,
}

impl Check {
    fn bytes(&mut self, (kind, name): (Kind, &str), mut actual: Vec<u8>, expected: &[u8]) {
        let different_at =
            |candidate: &[u8]| candidate.iter().zip(expected).position(|(a, b)| a != b);
        let path = self.path;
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

        let count = self.compared.entry(kind).or_default();
        if *count == 0 {
            *actual.first_mut().expect("nonempty art fault control") ^= 1;
            assert_eq!(
                different_at(&actual),
                Some(0),
                "{path} {kind:?} {name} fault control byte offset",
            );
        }
        *count = count.saturating_add(actual.len());
    }
}

fn words(bytes: impl IntoIterator<Item = u16>) -> Vec<u8> {
    bytes.into_iter().flat_map(u16::to_le_bytes).collect()
}

fn span(rom: Lorom<'_>, bank: u8, offset: u16, count: usize) -> &[u8] {
    rom.read(RomAddress::new(bank, offset), count)
        .expect("art ROM span")
}

#[test]
#[ignore = "requires the player's ROM"]
fn exact_art_matches_rom_after_import_and_cache_decode() {
    let rom = super::player_rom();
    let (imported, places) = import::content(&rom).unwrap();

    let compare = |path: &'static str, content: &Content| {
        let mut check = Check {
            path,
            compared: BTreeMap::new(),
        };
        scenes::compare(&mut check, rom.lorom(), content);
        samus::compare(&mut check, rom.lorom(), content, &places);
        for kind in Kind::ALL {
            let bytes = check.compared.get(&kind).expect("unwitnessed art kind");
            writeln!(
                std::io::stdout().lock(),
                "{path} {kind:?} {bytes} bytes, fault caught at byte 0"
            )
            .unwrap();
        }
    };
    compare("direct import", &imported);
    let encoded = cache::encode(&imported).unwrap();
    let decoded = cache::decode(&encoded).unwrap();
    compare("cache decode", &decoded);
}
