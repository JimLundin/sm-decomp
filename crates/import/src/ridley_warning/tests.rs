use super::*;

#[test]
fn patch_checks_alignment_capacity_and_complete_tiles() {
    let bytes = [0; 32];
    let read = Reader::new(Lorom::new(&bytes), "test patch");
    assert_eq!(
        patch(read, 0x1820, &bytes, (FOREGROUND_BASE, 1024))
            .unwrap()
            .first,
        TileRef(898)
    );
    assert_eq!(
        patch(read, 0x1821, &bytes, (FOREGROUND_BASE, 1024)),
        Err(read.refused(Why::Layout))
    );
    assert_eq!(
        patch(read, 0x1820, &bytes[..31], (FOREGROUND_BASE, 1024)),
        Err(read.refused(Why::Layout))
    );
    assert_eq!(
        patch(read, 0x1820, &bytes, (FOREGROUND_BASE, 898)),
        Err(read.refused(Why::Layout))
    );
}

#[test]
fn checked_warning_imports_from_the_cartridge() {
    let Some(path) = std::env::var_os("SM_ROM") else {
        return;
    };
    let rom = std::fs::read(path).unwrap();
    let art = import(Lorom::new(&rom)).unwrap();
    assert_eq!(
        art.sprites
            .iter()
            .map(|batch| batch.tiles.0.len())
            .sum::<usize>(),
        97
    );
    assert_eq!(art.foreground.len(), 8);
    assert_eq!(art.english.len(), 58);
    assert_eq!(
        art.english
            .iter()
            .filter(|slot| slot.glyph.is_some())
            .count(),
        54
    );
    assert_eq!(art.english[0].rest, 0);
    assert!(art.english[1..].iter().all(|slot| slot.rest == 2));

    let mut malformed = rom;
    let dest = Lorom::new(&malformed)
        .file_offset(RomAddress::new(BANK, SPRITE_LIST.wrapping_add(5)))
        .unwrap();
    malformed[dest] ^= 1;
    assert_eq!(
        import(Lorom::new(&malformed)),
        Err(Refused::new("Ceres warning sprite transfers", Why::Layout))
    );
}
