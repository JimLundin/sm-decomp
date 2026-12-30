use super::{
    DoorEnemyTiles, ENEMY_SHEET_BYTES, EnemySheets, EnemyTilePatch, EnemyUploads, NmiBatch,
    TileRef, TileSheet, VideoFault, VramTransfer, install_tiles,
};
use crate::exact::encode::display::RoomDisplay;
use crate::state::video::{VRAM_WORDS, Vram};
use data::assets::actors::{CERES_DOOR, EnemyTileSource};
use data::assets::art::Tile;
use std::array::repeat;

const COMMON: EnemyTileSource = EnemyTileSource::Common;
const DOORS: EnemyTileSource = EnemyTileSource::Species(CERES_DOOR);

#[derive(Clone, Copy)]
enum DoorSheet {
    Valid,
    InvalidPixel,
    Missing,
}

const fn door_row(pixel: u8, row: u8) -> [u8; 8] {
    match row {
        0 => [pixel, 0, 0, 0, 0, 0, 0, 0],
        7 => [4, 8, 12, 0, 4, 8, 12, 0],
        _ => [0; 8],
    }
}

fn door_tile(pixel: u8) -> Tile {
    Tile([0, 1, 2, 3, 4, 5, 6, 7].map(|row| door_row(pixel, row)))
}

fn sheets(door: DoorSheet) -> EnemySheets {
    let rows = [0, 1, 2, 3, 4, 5, 6, 7];
    let common_pixels = [1, 2, 4, 8, 3, 12, 0, 0];
    let common = Tile(rows.map(|row| if row == 0 { common_pixels } else { [0; 8] }));
    let first_pixel = match door {
        DoorSheet::Valid => Some(0),
        DoorSheet::InvalidPixel => Some(16),
        DoorSheet::Missing => None,
    };
    let doors = first_pixel.map(|pixel| SheetRow {
        source: DOORS,
        tile: door_tile(pixel),
    });
    one_tile_sheets(
        std::iter::once(SheetRow {
            source: COMMON,
            tile: common,
        })
        .chain(doors)
        .collect(),
    )
}

struct SheetRow {
    source: EnemyTileSource,
    tile: Tile,
}

fn one_tile_sheets(rows: Vec<SheetRow>) -> EnemySheets {
    rows.into_iter()
        .map(|row| (row.source, TileSheet(Vec::from([row.tile]))))
        .collect()
}

const fn requests(common_tile: TileRef, door_tile: TileRef) -> [RequestedSheet; 2] {
    [
        RequestedSheet {
            source: COMMON,
            tile: common_tile,
        },
        RequestedSheet {
            source: DOORS,
            tile: door_tile,
        },
    ]
}

#[test]
fn rejects_invalid_arrival_preparation_atomically() {
    let mut uploads = staged(requests(TileRef(0), TileRef(320)));
    let before = uploads.clone();
    assert_eq!(
        uploads.prepare(&sheets(DoorSheet::Valid)),
        Err(VideoFault::OutsideVram)
    );
    assert_eq!(uploads, before);

    let mut invalid_uploads = staged(requests(TileRef(0), TileRef(319)));
    let original = invalid_uploads.clone();
    assert_eq!(
        invalid_uploads.prepare(&sheets(DoorSheet::InvalidPixel)),
        Err(VideoFault::ArtRejected)
    );
    assert_eq!(invalid_uploads, original);
    assert_eq!(
        invalid_uploads.prepare(&sheets(DoorSheet::Missing)),
        Err(VideoFault::ArtMissing)
    );
    assert_eq!(invalid_uploads, original);
}

#[test]
fn rejects_an_invalid_restored_transfer_cursor_without_queueing() {
    let uploads = EnemyUploads::Staged {
        source: std::iter::repeat_n(0, ENEMY_SHEET_BYTES).collect(),
        queued: 1,
    };
    let mut restored: EnemyUploads =
        canonical::from_bytes(&canonical::try_to_bytes(&uploads).unwrap()).unwrap();
    let mut batch = NmiBatch::default();
    assert_eq!(restored.queue(&mut batch), Err(VideoFault::OutsideVram));
    assert_eq!(batch.vram, Vec::<VramTransfer>::new());
    assert_eq!(restored, uploads);
}

const UNTOUCHED: u16 = 0x9876;

fn check_untouched(words: &[u16], stage: &str) {
    let first_write = words.iter().copied().position(|word| word != UNTOUCHED);
    assert_eq!(
        first_write, None,
        "{stage} first unexpected VRAM word index"
    );
}

fn untouched_vram() -> Vec<u16> {
    std::iter::repeat_n(UNTOUCHED, 0x6020).collect()
}

#[test]
fn refuses_out_of_range_door_tiles_without_writing() {
    let mut vram = untouched_vram();
    let valid = sheets(DoorSheet::Valid);
    let outside = direct(requests(TileRef(1), TileRef(2)));
    for (stage, display) in [
        ("out-of-range encode", RoomDisplay::Encode),
        ("out-of-range discard", RoomDisplay::Discard),
    ] {
        assert_eq!(
            install_tiles(&mut vram, &outside, &valid, display),
            Err(VideoFault::OutsideVram),
            "{stage}"
        );
        check_untouched(&vram, stage);
    }
}

#[test]
fn refuses_invalid_or_missing_door_sheets_without_writing() {
    let mut vram = untouched_vram();
    let inside = direct(requests(TileRef(1), TileRef(0)));
    let invalid = sheets(DoorSheet::InvalidPixel);
    let missing = sheets(DoorSheet::Missing);
    for (stage, rejected, fault) in [
        ("invalid pixel", &invalid, VideoFault::ArtRejected),
        ("missing sheet", &missing, VideoFault::ArtMissing),
    ] {
        assert_eq!(
            install_tiles(&mut vram, &inside, rejected, RoomDisplay::Encode),
            Err(fault),
            "{stage}"
        );
        check_untouched(&vram, stage);
    }
}

#[test]
fn installs_the_in_range_door_tile_only_when_encoding() {
    let mut vram = untouched_vram();
    let [first, _] = direct(requests(TileRef(1), TileRef(0)));
    let missing = sheets(DoorSheet::Missing);
    assert_eq!(
        install_tiles(&mut vram, &[first], &missing, RoomDisplay::Discard),
        Ok(())
    );
    check_untouched(&vram, "discard");
    assert_eq!(
        install_tiles(&mut vram, &[first], &missing, RoomDisplay::Encode),
        Ok(())
    );
    let (prefix, encoded) = vram.split_at_checked(0x6010).unwrap();
    check_untouched(prefix, "encode prefix");
    assert_eq!(
        encoded,
        [0x4888, 0, 0, 0, 0, 0, 0, 0, 0x1424, 0, 0, 0, 0, 0, 0, 0]
    );
}

const COPPER: EnemyTileSource = EnemyTileSource::Species(data::id::SpeciesId(173));
const INDIGO: EnemyTileSource = EnemyTileSource::Species(data::id::SpeciesId(197));

#[derive(Clone, Copy)]
struct RequestedSheet {
    source: EnemyTileSource,
    tile: TileRef,
}

fn trial_sheets(indigo: Tile) -> EnemySheets {
    one_tile_sheets(Vec::from([
        SheetRow {
            source: COPPER,
            tile: Tile(repeat([5; 8])),
        },
        SheetRow {
            source: INDIGO,
            tile: indigo,
        },
    ]))
}

fn staged(requests: [RequestedSheet; 2]) -> EnemyUploads {
    EnemyUploads::Waiting(Vec::from(requests.map(|request| EnemyTilePatch {
        source: request.source,
        first_sheet_tile: request.tile,
    })))
}

fn direct(requests: [RequestedSheet; 2]) -> [DoorEnemyTiles; 2] {
    requests.map(|request| DoorEnemyTiles {
        source: request.source,
        first_sprite_tile: request.tile,
    })
}

struct ExpectedPlacement {
    byte_at: usize,
    bytes: [u8; 6],
    word_at: usize,
    words: [u16; 3],
}

fn check_placement(
    sheets: &EnemySheets,
    requests: [RequestedSheet; 2],
    expected: [ExpectedPlacement; 2],
) {
    let page = super::index(super::Room(super::RoomTarget::SpritePage));
    let mut staged = staged(requests);
    let mut vram = Vram::try_from(Vec::from_iter(std::iter::repeat_n(0x369c, VRAM_WORDS))).unwrap();
    assert_eq!(staged.prepare(sheets), Ok(()));
    assert_eq!(
        install_tiles(
            vram.as_mut_slice(),
            &direct(requests),
            sheets,
            RoomDisplay::Encode
        ),
        Ok(())
    );
    let bytes = staged.staged().unwrap();
    let written = vram.as_slice().get(page..).unwrap();
    for ExpectedPlacement {
        byte_at,
        bytes: expected_bytes,
        word_at,
        words: expected_words,
    } in expected
    {
        assert_eq!(
            bytes.get(byte_at..).and_then(<[u8]>::first_chunk),
            Some(&expected_bytes)
        );
        assert_eq!(
            written.get(word_at..).and_then(<[u16]>::first_chunk),
            Some(&expected_words)
        );
    }
}

#[test]
fn configured_enemy_sheets_keep_offsets_and_word_order() {
    check_placement(
        &trial_sheets(Tile(repeat([10; 8]))),
        [
            RequestedSheet {
                source: COPPER,
                tile: TileRef(1),
            },
            RequestedSheet {
                source: INDIGO,
                tile: TileRef(3),
            },
        ],
        [
            ExpectedPlacement {
                byte_at: 30,
                bytes: [0, 0, 255, 0, 255, 0],
                word_at: 15,
                words: [0x369c, 0x00ff, 0x00ff],
            },
            ExpectedPlacement {
                byte_at: 94,
                bytes: [0, 0, 0, 255, 0, 255],
                word_at: 47,
                words: [0x369c, 0xff00, 0xff00],
            },
        ],
    );
}

#[test]
fn configured_enemy_sheets_overwrite_a_shared_tile() {
    check_placement(
        &trial_sheets(Tile(repeat([6; 8]))),
        [
            RequestedSheet {
                source: COPPER,
                tile: TileRef(2),
            },
            RequestedSheet {
                source: INDIGO,
                tile: TileRef(2),
            },
        ],
        [
            ExpectedPlacement {
                byte_at: 62,
                bytes: [0, 0, 0, 255, 0, 255],
                word_at: 31,
                words: [0x369c, 0xff00, 0xff00],
            },
            ExpectedPlacement {
                byte_at: 78,
                bytes: [0, 255, 255, 0, 255, 0],
                word_at: 39,
                words: [0xff00, 0x00ff, 0x00ff],
            },
        ],
    );
}

fn check_late_refusal(sheets: &EnemySheets, last: TileRef, prior: &Vram, fault: VideoFault) {
    let requests = [
        RequestedSheet {
            source: COPPER,
            tile: TileRef(1),
        },
        RequestedSheet {
            source: INDIGO,
            tile: last,
        },
    ];
    let mut uploads = staged(requests);
    assert_eq!(uploads.prepare(sheets), Err(fault));
    assert_eq!(uploads, staged(requests));
    for display in [RoomDisplay::Encode, RoomDisplay::Discard] {
        let mut actual = prior.clone();
        assert_eq!(
            install_tiles(actual.as_mut_slice(), &direct(requests), sheets, display),
            Err(fault)
        );
        assert_eq!(&actual, prior);
    }
}

#[test]
fn late_sheet_refusal_preserves_waiting_plan_and_direct_memory() {
    let prior = Vram::try_from(Vec::from_iter(std::iter::repeat_n(0x1734, VRAM_WORDS))).unwrap();
    check_late_refusal(
        &trial_sheets(Tile(repeat([19; 8]))),
        TileRef(3),
        &prior,
        VideoFault::ArtRejected,
    );
    check_late_refusal(
        &trial_sheets(Tile(repeat([6; 8]))),
        TileRef(u16::MAX),
        &prior,
        VideoFault::OutsideVram,
    );
    let absent = one_tile_sheets(Vec::from([SheetRow {
        source: COPPER,
        tile: Tile(repeat([5; 8])),
    }]));
    check_late_refusal(&absent, TileRef(3), &prior, VideoFault::ArtMissing);
}
