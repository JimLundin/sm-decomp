use super::*;

#[test]
fn rejects_invalid_arrival_preparation_atomically() {
    let mut uploads = EnemyUploads::Waiting(vec![
        EnemyTilePatch {
            offset: 0,
            bytes: vec![0x12, 0x34],
        },
        EnemyTilePatch {
            offset: ENEMY_SHEET_BYTES - 1,
            bytes: vec![0x56, 0x78],
        },
    ]);
    let before = uploads.clone();
    assert_eq!(uploads.prepare(), None);
    assert_eq!(uploads, before);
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
    let mut vram = [0; 4];
    let tiles = [
        DoorEnemyTiles {
            to: 1,
            words: vec![0x0102],
        },
        DoorEnemyTiles {
            to: 3,
            words: vec![0x0304, 0x0506],
        },
    ];
    assert_eq!(
        install_tiles(
            &mut vram,
            &tiles,
            super::super::encode::display::RoomDisplay::Encode
        ),
        None
    );
    assert_eq!(vram, [0; 4]);
    assert_eq!(
        install_tiles(
            &mut vram,
            &tiles[..1],
            super::super::encode::display::RoomDisplay::Encode
        ),
        Some(())
    );
    assert_eq!(vram, [0, 0x0102, 0, 0]);
}
