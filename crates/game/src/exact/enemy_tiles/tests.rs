use super::{
    DoorEnemyTiles, ENEMY_SHEET_BYTES, EnemySheets, EnemyTilePatch, EnemyUploads, NmiBatch,
    TileRef, TileSheet, VramTransfer, install_tiles,
};
use crate::exact::encode::display::RoomDisplay;
use data::assets::actors::{CERES_DOOR, EnemyTileSource};
use data::assets::art::Tile;

const COMMON: EnemyTileSource = EnemyTileSource::Common;
const DOORS: EnemyTileSource = EnemyTileSource::Species(CERES_DOOR);

fn sheets() -> EnemySheets {
    let rows = |drawn, pixels| {
        [0, 1, 2, 3, 4, 5, 6, 7].map(|row| if row == drawn { pixels } else { [0; 8] })
    };
    let common = Tile(rows(0, [1, 2, 4, 8, 3, 12, 0, 0]));
    let doors = Tile(rows(7, [4, 8, 12, 0, 4, 8, 12, 0]));
    EnemySheets::from([
        (COMMON, TileSheet(::std::vec::Vec::from([common]))),
        (DOORS, TileSheet(::std::vec::Vec::from([doors]))),
    ])
}

#[test]
fn rejects_invalid_arrival_preparation_atomically() {
    let patches = |first_sheet_tile| {
        EnemyUploads::Waiting(::std::vec::Vec::from([
            EnemyTilePatch {
                first_sheet_tile: TileRef(0),
                source: COMMON,
            },
            EnemyTilePatch {
                first_sheet_tile,
                source: DOORS,
            },
        ]))
    };
    let mut sheets = sheets();
    let mut uploads = patches(TileRef(320));
    let before = uploads.clone();
    assert_eq!(uploads.prepare(&sheets), None);
    assert_eq!(uploads, before);

    let mut invalid_uploads = patches(TileRef(319));
    let original = invalid_uploads.clone();
    sheets.get_mut(&DOORS).unwrap().0[0].0[0][0] = 16;
    assert_eq!(invalid_uploads.prepare(&sheets), None);
    assert_eq!(invalid_uploads, original);
    let _ = sheets.remove(&DOORS);
    assert_eq!(invalid_uploads.prepare(&sheets), None);
    assert_eq!(invalid_uploads, original);
}

#[test]
fn rejects_an_invalid_restored_transfer_cursor_without_queueing() {
    let uploads = EnemyUploads::Staged {
        source: vec![0; ENEMY_SHEET_BYTES].into_boxed_slice(),
        queued: 1,
    };
    let mut restored: EnemyUploads =
        canonical::from_bytes(&canonical::try_to_bytes(&uploads).unwrap()).unwrap();
    let mut batch = NmiBatch::default();
    assert_eq!(restored.queue(&mut batch), None);
    assert_eq!(batch.vram, Vec::<VramTransfer>::new());
    assert_eq!(restored, uploads);
}

#[test]
fn validates_every_door_tile_range_before_installing() {
    let mut vram = vec![0x9876; 0x6020];
    let mut sheets = sheets();
    let mut tiles = [
        DoorEnemyTiles {
            first_sprite_tile: TileRef(1),
            source: COMMON,
        },
        DoorEnemyTiles {
            first_sprite_tile: TileRef(2),
            source: DOORS,
        },
    ];
    for display in [RoomDisplay::Encode, RoomDisplay::Discard] {
        assert_eq!(install_tiles(&mut vram, &tiles, &sheets, display), None);
    }
    tiles[1].first_sprite_tile = TileRef(0);
    sheets.get_mut(&DOORS).unwrap().0[0].0[0][0] = 16;
    assert_eq!(
        install_tiles(&mut vram, &tiles, &sheets, RoomDisplay::Encode),
        None
    );
    let _ = sheets.remove(&DOORS);
    assert_eq!(
        install_tiles(&mut vram, &tiles, &sheets, RoomDisplay::Encode),
        None
    );
    assert!(vram.iter().all(|word| *word == 0x9876));
    assert_eq!(
        install_tiles(&mut vram, &tiles[..1], &sheets, RoomDisplay::Discard),
        Some(())
    );
    assert!(vram.iter().all(|word| *word == 0x9876));
    assert_eq!(
        install_tiles(&mut vram, &tiles[..1], &sheets, RoomDisplay::Encode),
        Some(())
    );
    assert!(vram[..0x6010].iter().all(|word| *word == 0x9876));
    assert_eq!(
        vram[0x6010..],
        [0x4888, 0, 0, 0, 0, 0, 0, 0, 0x1424, 0, 0, 0, 0, 0, 0, 0]
    );
}
