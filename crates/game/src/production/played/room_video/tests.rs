use super::{
    BackScroll, BackgroundPicture, DoorEnemyTiles, EnemySheets, EnemyStaging, EnemyTilePatch,
    Fault, PassagePublication, Platform, Room, RoomRegion, RoomTarget, RoomVideo, StandardObjects,
    TileSheet, VramTransfer, place, room_region,
};
use crate::exact::art::VideoFault;
use crate::exact::enemy_tiles::{ENEMY_SHEET_BYTES, ENEMY_UPLOAD_BYTES};
use crate::exact::vram_map::index;
use crate::state::video::{Scroll, VramStep, VramWord};
use data::assets::actors::EnemyTileSource;
use data::assets::art::{TILE_SIDE, Tile, TileRef};
use data::assets::landing_site::{BACKGROUND_TILES, Fills, OBJECT_TILES};

fn sprites_with_first(first: Tile) -> TileSheet {
    TileSheet(
        std::iter::once(first)
            .chain(std::iter::repeat_n(Tile::default(), OBJECT_TILES - 1))
            .collect(),
    )
}

fn solid_sheet(tiles: usize) -> TileSheet {
    let row = [1; TILE_SIDE];
    let tile = Tile([row, row, row, row, row, row, row, row]);
    TileSheet(Vec::from_iter(std::iter::repeat_n(tile, tiles)))
}

const fn top_row_tile(pixels: [u8; TILE_SIDE]) -> Tile {
    let blank = [0; TILE_SIDE];
    Tile([pixels, blank, blank, blank, blank, blank, blank, blank])
}

const fn bottom_row_tile(pixels: [u8; TILE_SIDE]) -> Tile {
    let blank = [0; TILE_SIDE];
    Tile([blank, blank, blank, blank, blank, blank, blank, pixels])
}

fn restore(room: RoomVideo) -> RoomVideo {
    let bytes = canonical::try_to_bytes(&room).unwrap();
    drop(room);
    canonical::from_bytes(&bytes).unwrap()
}

#[test]
fn restored_arrival_publishes_the_sprite_sheet_once() {
    let first_sprite = first_arrival_sprite();
    let graphics = arrival_graphics(first_sprite);
    let mut room = RoomVideo::default();
    room.video.memory.vram.write_word(0x4800, 0x4567);
    let start = index(Room(RoomTarget::SpritePage));
    room.video.memory.vram.write_word(start, 0xbeef);
    let stray_background = with_stray_background(&graphics);
    let before = room.clone();
    assert_eq!(
        room.standard_graphics(&stray_background),
        Err(VideoFault::ArtRejected),
        "room.standard_graphics(&stray_background) must be rejected"
    );
    assert_eq!(room, before);
    let stray_sprites = with_stray_sprites(&graphics, first_sprite);
    assert_eq!(
        room.standard_graphics(&stray_sprites),
        Err(VideoFault::ArtRejected),
        "room.standard_graphics(&stray_sprites) must be rejected"
    );
    assert_eq!(room, before);
    room.standard_graphics(&graphics).unwrap();
    let mut restored_room = restore(room);
    assert_eq!(
        restored_room.standard_objects(),
        Some(StandardObjects::Loading)
    );
    assert_eq!(
        restored_room.video.memory.vram.as_slice().get(start),
        Some(&0xbeef)
    );
    assert_eq!(restored_room.standard_bg3().unwrap(), vec![0x00ff; 0x800]);
    assert_eq!(
        restored_room.video.memory.vram.as_slice().get(0x4800),
        Some(&0x4567)
    );
    finish_sheet_once(&mut restored_room, start, &graphics.sprites);
}

fn finish_sheet_once(restored_room: &mut RoomVideo, start: usize, sprites: &TileSheet) {
    restored_room.finish_standard_objects(sprites).unwrap();
    let sprite_words = restored_room.video.memory.vram.as_slice();
    let sprite_page = sprite_words.get(start..).expect("sprite page origin");
    let low_plane_rows = sprite_page
        .first_chunk::<2>()
        .expect("first sprite tile rows");
    assert_eq!(low_plane_rows, &[0x4080, 0x8040]);
    assert_eq!(
        restored_room.standard_objects(),
        Some(StandardObjects::Published)
    );
    let previous = restored_room.clone();
    assert_eq!(
        restored_room.finish_standard_objects(sprites),
        Err(VideoFault::OutOfOrder)
    );
    assert_eq!(restored_room, &previous);
}

const fn first_arrival_sprite() -> Tile {
    Tile([
        [1, 2, 0, 0, 0, 0, 0, 0],
        [2, 1, 0, 0, 0, 0, 0, 0],
        [0; TILE_SIDE],
        [0; TILE_SIDE],
        [0; TILE_SIDE],
        [0; TILE_SIDE],
        [0; TILE_SIDE],
        [0; TILE_SIDE],
    ])
}

fn arrival_graphics(first_sprite: Tile) -> data::assets::landing_site::Graphics {
    data::assets::landing_site::Graphics {
        background: solid_sheet(BACKGROUND_TILES),
        sprites: sprites_with_first(first_sprite),
        fills: Fills {
            top_band: types::Picture::default(),
            first_blank: types::Picture::default(),
            second_blank: types::Picture::default(),
        },
    }
}

fn with_stray_background(
    graphics: &data::assets::landing_site::Graphics,
) -> data::assets::landing_site::Graphics {
    let row = [1; TILE_SIDE];
    let stray = Tile([row, row, [1, 1, 1, 4, 1, 1, 1, 1], row, row, row, row, row]);
    let TileSheet(solid) = solid_sheet(BACKGROUND_TILES);
    data::assets::landing_site::Graphics {
        background: TileSheet(Vec::from_iter(
            solid
                .iter()
                .take(1)
                .chain(std::iter::once(&stray))
                .chain(solid.iter().skip(2))
                .copied(),
        )),
        ..graphics.clone()
    }
}

fn with_stray_sprites(
    graphics: &data::assets::landing_site::Graphics,
    first_sprite: Tile,
) -> data::assets::landing_site::Graphics {
    data::assets::landing_site::Graphics {
        sprites: TileSheet(Vec::from_iter(
            std::iter::once(first_sprite)
                .chain(std::iter::repeat_n(Tile::default(), OBJECT_TILES - 2))
                .chain(std::iter::once(bottom_row_tile([0, 0, 0, 0, 0, 0, 0, 16]))),
        )),
        ..graphics.clone()
    }
}

struct ArrivalTile {
    patch: EnemyTilePatch,
    tile: Tile,
}

fn arrival_tiles() -> [ArrivalTile; 2] {
    [
        ArrivalTile {
            patch: EnemyTilePatch {
                first_sheet_tile: TileRef(0),
                source: EnemyTileSource::Common,
            },
            tile: top_row_tile([1, 2, 3, 0, 1, 2, 3, 0]),
        },
        ArrivalTile {
            patch: EnemyTilePatch {
                first_sheet_tile: TileRef(319),
                source: EnemyTileSource::Species(data::assets::actors::CERES_DOOR),
            },
            tile: bottom_row_tile([4, 8, 12, 0, 4, 8, 12, 0]),
        },
    ]
}

fn arrival_sheets(tiles: &[ArrivalTile; 2]) -> EnemySheets {
    tiles
        .iter()
        .map(|row| (row.patch.source, TileSheet(Vec::from([row.tile]))))
        .collect()
}

fn check_published_cuts(serviced: &[VramTransfer], uploaded: &[u16]) {
    const UPLOAD_WORDS: usize = ENEMY_UPLOAD_BYTES / size_of::<u16>();
    let (published_cuts, _) = uploaded.as_chunks::<UPLOAD_WORDS>();
    for (cut, transfer) in serviced.iter().enumerate() {
        let step = u16::try_from(cut).unwrap().strict_mul(0x400);
        assert_eq!(transfer.to, VramWord(0x6c00_u16.strict_add(step)));
        assert_eq!(transfer.step, VramStep::Row);
        assert_eq!(transfer.words.len(), UPLOAD_WORDS);
        let published = published_cuts.get(cut).expect("full published enemy cut");
        assert_eq!(transfer.words, published.as_slice());
    }
}

fn check_edge_words(uploaded: &[u16]) {
    let (&first_word, remaining) = uploaded.split_first().unwrap();
    assert_eq!(first_word, 0x66aa);
    let (&last_word, interior) = remaining.split_last().unwrap();
    assert_eq!(interior.iter().position(|&word| word != 0), None);
    assert_eq!(last_word, 0x66aa);
}

#[test]
fn room_video_restore_stages_then_services_the_original_enemy_bytes() {
    let tiles = arrival_tiles();
    let sheets = arrival_sheets(&tiles);
    let mut room = RoomVideo::default();
    let patches = Vec::from(tiles.map(|row| row.patch));
    room.offer_enemy_tiles(Some(EnemyStaging::Cleared), patches);
    let mut restored_room = restore(room);
    assert_eq!(restored_room.staged_enemy_tiles().map(<[u8]>::len), None);
    restored_room.prepare_enemy_tiles(&sheets).unwrap();
    restored_room.queue_enemy_tiles().unwrap();

    let mut resumed_room = restore(restored_room);
    let unpublished = resumed_room.uploaded_enemy_tiles().unwrap();
    assert_eq!(unpublished.first(), Some(&0));
    assert_eq!(resumed_room.video.batch.vram.len(), 1);
    let staged = resumed_room.staged_enemy_tiles().unwrap();
    assert_eq!(staged.first_chunk::<2>(), Some(&[0xaa, 0x66]));
    for _ in 1..ENEMY_SHEET_BYTES / ENEMY_UPLOAD_BYTES {
        resumed_room.queue_enemy_tiles().unwrap();
    }

    let mut uploading_room = restore(resumed_room);
    assert_eq!(uploading_room.staged_enemy_tiles().map(<[u8]>::len), None);
    assert_eq!(
        uploading_room.queue_enemy_tiles(),
        Err(VideoFault::OutOfOrder),
        "uploading_room.queue_enemy_tiles() must be refused"
    );
    let sheet = uploading_room.uploaded_enemy_tiles().unwrap();
    assert_eq!(sheet.iter().position(|&word| word != 0), None);
    let serviced = uploading_room
        .publish_room(None, super::super::RoomDisplay::Encode)
        .unwrap();
    assert_eq!(serviced.len(), ENEMY_SHEET_BYTES / ENEMY_UPLOAD_BYTES);
    let uploaded = uploading_room.uploaded_enemy_tiles().unwrap();
    check_published_cuts(&serviced, uploaded);
    check_edge_words(uploaded);
    assert_eq!(uploading_room.video.batch.vram, Vec::<VramTransfer>::new());
}

#[test]
fn room_video_restore_keeps_shaft_shadow_and_pending_publication() {
    let shadow = room_region(RoomRegion::ShaftBg2Staging);
    let platform = place(Room(RoomTarget::ShaftPlatform));
    let VramWord(platform_address) = platform;
    let platform_origin = usize::from(platform_address);
    let enemy_sheet = index(Room(RoomTarget::EnemySheet));
    let source = EnemyTileSource::Species(data::assets::actors::CERES_DOOR);
    let picture = staged_back_picture();
    let mut staged = staged_shaft_room(source, picture, platform);
    platform_window(&mut staged, platform_origin)
        .copy_from_slice(&[0x1400, 0x3901, 0x9a02, 0xe403]);
    staged.begin_ordinary_sprites();
    move_first_sprite(&mut staged.video.batch, 12);
    staged.video.memory.vram.fill_words(shadow.clone(), 0);

    let mut restored_room = restore(staged);
    assert_eq!(restored_room.picture, picture);
    keeps_shadow(&restored_room, shadow.start);
    assert_eq!(restored_room.video.memory.oam.low[0].x, 0);
    assert_eq!(restored_room.video.committed.scroll[1], Scroll::default());

    publish_restored_shaft(&mut restored_room, source);
    let published = restored_room.video.memory.vram.as_slice();
    assert_eq!(published.get(enemy_sheet), Some(&0x4888));
    assert_eq!(published.get(enemy_sheet + TILE_SIDE), Some(&0x1424));
    keeps_shadow(&restored_room, shadow.start);
    assert_eq!(restored_room.video.committed.scroll[1], STAGED_BACK_SCROLL);
    assert_eq!(
        restored_room.pending_platform(),
        None,
        "restored_room.pending_platform() must be None"
    );
    assert_eq!(
        published_platform(&restored_room, platform_origin),
        &[0x1407, 0x3908, 0x9a09, 0xe40a]
    );
    assert_eq!(restored_room.video.memory.oam.low[0].x, 12);
}

fn keeps_shadow(room: &RoomVideo, shadow_start: usize) {
    assert_eq!(room.shaft_bg2_shadow().unwrap().first(), Some(&0x00ff));
    assert_eq!(
        room.video.memory.vram.as_slice().get(shadow_start),
        Some(&0)
    );
}

const PLATFORM_WORDS: usize = 4;
const STAGED_BACK_SCROLL: Scroll = Scroll { x: 5, y: 6 };

fn staged_back_picture() -> BackgroundPicture {
    BackgroundPicture {
        alignment: render::level_lines::FrontAlignment(Scroll { x: 1, y: 2 }.pixels()),
        anchor: Some(render::level_lines::ShaftAnchor(
            Scroll { x: 3, y: 4 }.pixels(),
        )),
        prepared_front: Scroll { x: 5, y: 6 }.pixels(),
        prepared: STAGED_BACK_SCROLL.pixels(),
    }
}

fn staged_shaft_room(
    source: EnemyTileSource,
    picture: BackgroundPicture,
    platform: VramWord,
) -> RoomVideo {
    let mut room = RoomVideo::default();
    room.tileset(&solid_sheet(192), super::super::RoomDisplay::Encode)
        .unwrap();
    room.room_loaded(::std::vec::Vec::from([DoorEnemyTiles {
        first_sprite_tile: TileRef(192),
        source,
    }]));
    room.video
        .batch
        .registers
        .set_back_scroll(STAGED_BACK_SCROLL);
    RoomVideo {
        picture,
        pending_platform: Some(Platform {
            start: platform,
            tiles: [7, 8, 9, 10].map(data::assets::shaft::PlatformTile),
        }),
        ..room
    }
}

fn platform_window(room: &mut RoomVideo, origin: usize) -> &mut [u16; PLATFORM_WORDS] {
    room.video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(origin..)
        .expect("shaft platform origin")
        .first_chunk_mut::<PLATFORM_WORDS>()
        .expect("shaft platform width")
}

fn published_platform(room: &RoomVideo, origin: usize) -> &[u16; PLATFORM_WORDS] {
    room.video
        .memory
        .vram
        .as_slice()
        .get(origin..)
        .expect("shaft platform origin")
        .first_chunk::<PLATFORM_WORDS>()
        .expect("shaft platform width")
}

fn publish_restored_shaft(restored_room: &mut RoomVideo, source: EnemyTileSource) {
    let tile = top_row_tile([1, 2, 4, 8, 3, 12, 0, 0]);
    let sheets: EnemySheets = std::iter::once(TileSheet(::std::vec::Vec::from([tile])))
        .map(|sheet| (source, sheet))
        .collect();
    restored_room
        .install_door_tiles(&sheets, super::super::RoomDisplay::Encode)
        .unwrap();
    let _ = restored_room
        .publish_room(None, super::super::RoomDisplay::Encode)
        .unwrap();
    restored_room.back_scroll(
        BackScroll {
            prepared: None,
            publishable: Some(restored_room.picture.prepared),
        },
        PassagePublication::Publishes,
        super::super::RoomDisplay::Encode,
    );
    restored_room.publish_sprites().unwrap();
}

#[test]
fn discarded_tileset_keeps_its_staging_source_for_later_shaft_work() {
    use super::super::RoomDisplay;

    let sheet = solid_sheet(192);
    let mut encoded = RoomVideo::default();
    let mut discarded = encoded.clone();
    encoded.tileset(&sheet, RoomDisplay::Encode).unwrap();
    discarded.tileset(&sheet, RoomDisplay::Discard).unwrap();

    assert_ne!(
        encoded.shaft_bg2_shadow(),
        None,
        "encoded.shaft_bg2_shadow() must not be None"
    );
    assert_eq!(encoded.shaft_bg2_shadow(), discarded.shaft_bg2_shadow());
    assert_ne!(encoded.video.memory.vram, discarded.video.memory.vram);
    assert_eq!(
        restore(discarded.clone()).shaft_bg2_shadow(),
        discarded.shaft_bg2_shadow()
    );
}

#[test]
fn restoring_and_finishing_a_pending_picture_share_the_physical_reach() {
    use crate::production::sprite_budget::Refusal;
    use render::budget::{Rules, SlotsUsed};

    let mut room = RoomVideo::default();
    room.begin_ordinary_sprites();
    let reach = Rules::REFERENCE.slots.reach();
    move_first_sprite(&mut room.video.batch, 17);
    let before = room.clone();
    let extended = Rules {
        slots: render::budget::TableSize::new(256).unwrap(),
    };
    let invalid = SlotsUsed::restore(extended, reach.strict_add(1)).unwrap();
    assert_eq!(admitted_cursor(invalid), None);
    assert_eq!(
        room.video.batch.reserve_sprites(invalid),
        Err(Refusal::InvalidCursor)
    );
    assert_eq!(room, before);
    room.video
        .batch
        .reserve_sprites(SlotsUsed::restore(Rules::REFERENCE, reach).unwrap())
        .unwrap();
    let mut restored_room = restore(room);
    let admitted = restored_room.video.batch.sprites.used();
    assert_eq!(admitted_cursor(admitted), Some(admitted));
    restored_room.publish_sprites().unwrap();
    assert_eq!(restored_room.video.batch.sprites.used(), SlotsUsed::NONE);
    assert_eq!(restored_room.video.memory.oam.low[0].x, 17);
    move_first_sprite(&mut restored_room.video.batch, 21);
    restored_room.publish_sprites().unwrap();
    assert_eq!(restored_room.video.memory.oam.low[0].x, 17);
}

fn admitted_cursor(sprites: render::budget::SlotsUsed) -> Option<render::budget::SlotsUsed> {
    render::budget::SlotsUsed::restore(render::budget::Rules::REFERENCE, sprites.count()).ok()
}

fn one_patch_art() -> data::assets::ridley_flyby::Art {
    use data::assets::art::AffineTileIndex;
    use data::assets::ridley_flyby::{Art, MapPatch};
    Art {
        baby: [
            Vec::from([MapPatch {
                first: types::Pair { x: 3, y: 2 },
                tiles: Vec::from([AffineTileIndex(0x56)]),
            }]),
            Vec::new(),
            Vec::new(),
        ],
        wings: [Vec::new(), Vec::new()],
    }
}

fn tilted_flyby() -> actors::bosses::ridley::flyby::GetawayView {
    use actors::bosses::ridley::flyby::{FlybyTransform, FlybyZoom, GetawayView};
    use types::Pair;
    GetawayView::Flyby {
        transform: FlybyTransform {
            scroll: Pair { x: -1, y: 20 },
            pivot: Pair { x: 64, y: 64 },
            matrix: [12, 3, -3, 12],
        },
        zoom: FlybyZoom::new(0).unwrap(),
        body_colours: std::array::repeat(render::Colour::BLACK),
        baby_look: types::Picture::new(0),
        wing_look: None,
    }
}

fn check_room_return(restored: &mut RoomVideo, art: &data::assets::ridley_flyby::Art, cell: usize) {
    use actors::bosses::ridley::flyby::GetawayView;
    restored
        .prepare_flyby(GetawayView::Room, Some(art))
        .unwrap();
    restored.publish_flyby().unwrap();
    let restored_video = &restored.video;
    assert_eq!(
        restored_video.memory.vram.as_slice().get(cell),
        Some(&0x3456)
    );
    assert_eq!(
        restored_video.committed.mode,
        crate::state::video::BgMode::TILED
    );
    assert_eq!(restored_video.batch.registers.mode7.matrix, [0; 4]);
    assert_eq!(restored_video.published.mode7.matrix, [12, 3, -3, 12]);
}

#[test]
fn flyby_holds_pending_affine_patches_in_a_checkpoint() {
    let art = one_patch_art();
    let mut room = RoomVideo::default();
    let cell = 0x0103;
    room.video.memory.vram.write_word(cell, 0x3412);
    room.prepare_flyby(tilted_flyby(), Some(&art)).unwrap();
    assert_eq!(room.video.memory.vram.as_slice().get(cell), Some(&0x3412));
    let mut restored: RoomVideo =
        canonical::from_bytes(&canonical::try_to_bytes(&room).unwrap()).unwrap();
    restored
        .video
        .batch
        .registers
        .set_front_scroll(crate::state::video::Scroll::default());
    restored.publish_flyby().unwrap();
    room.publish_flyby().unwrap();
    assert_eq!(restored, room);
    let video = &restored.video;
    assert_eq!(video.memory.vram.as_slice().get(cell), Some(&0x3456));
    assert_eq!(video.committed.mode, crate::state::video::BgMode::AFFINE);
    assert_eq!(video.published.mode, crate::state::video::BgMode::TILED);
    assert_eq!(
        video.published.scroll[0],
        crate::state::video::Scroll { x: 1023, y: 20 }
    );
    check_room_return(&mut restored, &art, cell);
}

fn move_first_sprite(batch: &mut crate::state::video::NmiBatch, x: u8) {
    let mut low = batch.oam.low;
    let first = low[0];
    low[0] = crate::state::video::OamEntry { x, ..first };
    batch.stage_oam(&crate::state::video::Oam { low, ..batch.oam });
}

#[test]
fn restored_expanded_cursor_refuses_exact_publication_without_touching_the_picture() {
    use crate::exact::sprites::Unencodable;
    use crate::production::sprite_budget::Refusal;
    use render::budget::{Rules, SlotsUsed, TableSize};

    let mut room = RoomVideo::default();
    room.video.batch.begin_sprite_table(Rules {
        slots: TableSize::new(256).unwrap(),
    });
    room.begin_ordinary_sprites();
    move_first_sprite(&mut room.video.batch, 49);
    room.video
        .batch
        .reserve_sprites(SlotsUsed::restore(room.video.batch.sprites.rules(), 137).unwrap())
        .unwrap();
    let mut restored = restore(room.clone());
    assert_eq!(restored, room);
    let refusal = Refusal::Unencodable(Unencodable::OutsideTheTable);
    assert_eq!(restored.publish_sprites(), Err(Fault::Sprites(refusal)));
    assert_eq!(restored, room);
    assert_eq!(restored.video.batch.write_puff_x(7), Err(refusal));
    assert_eq!(restored, room);
}

#[test]
fn a_pending_short_table_resumes_with_its_own_reach_and_cleans_the_rest() {
    use render::budget::{Rules, SlotsUsed, TableSize};
    let mut room = RoomVideo::default();
    let rules = Rules {
        slots: TableSize::new(16).unwrap(),
    };
    room.video.batch.begin_sprite_table(rules);
    room.begin_ordinary_sprites();
    move_first_sprite(&mut room.video.batch, 9);
    let prior = room.clone();
    let foreign = SlotsUsed::restore(Rules::REFERENCE, 18).unwrap();
    assert_eq!(
        room.video.batch.reserve_sprites(foreign),
        Err(crate::production::sprite_budget::Refusal::InvalidCursor)
    );
    assert_eq!(room, prior);
    room.video
        .batch
        .reserve_sprites(SlotsUsed::restore(rules, 17).unwrap())
        .unwrap();
    let mut restored = restore(room.clone());
    assert_eq!(restored.video.memory.oam, room.video.memory.oam);
    assert_ne!(restored.video.memory.oam, restored.video.batch.oam);
    restored.publish_sprites().unwrap();
    room.publish_sprites().unwrap();
    assert_eq!(restored, room);
    assert_eq!(
        restored.video.batch.sprites,
        render::budget::Cursor::start(rules)
    );
    let low = restored.video.memory.oam.low;
    assert_eq!(low.first().unwrap().x, 9);
    assert_eq!(
        low.iter()
            .skip(16)
            .find(|entry| entry.y != crate::exact::sprites::HIDDEN_Y),
        None
    );
}

mod deferred;

#[test]
fn a_new_receiver_cannot_supply_missing_room_light_from_its_registers() {
    use render::light::ScreenLight;
    let mut room = restore(RoomVideo::default());
    crate::exact::light::publish(&mut room.video, ScreenLight::FULL);
    assert_eq!(room.published_light(), None);
    crate::exact::light::publish(&mut room.video, ScreenLight::BLACK);
    assert_eq!(room.published_light(), None);
}

#[test]
fn restoring_a_held_back_scroll_keeps_the_displayed_offset_until_release() {
    use super::super::RoomDisplay::{Discard, Encode};
    use PassagePublication::{Held, Publishes};
    let mut room = RoomVideo::default();
    let shown = Scroll { x: 18, y: 91 };
    let update = |offset: Scroll| BackScroll {
        prepared: Some(offset.pixels()),
        publishable: Some(offset.pixels()),
    };
    room.back_scroll(update(shown), Publishes, Discard);
    room.back_scroll(update(STAGED_BACK_SCROLL), Held, Discard);
    assert_eq!(room.video.committed.scroll[1], Scroll::default());
    assert_eq!(room.video.batch.registers.scroll[1], Scroll::default());
    let mut resumed = restore(room);
    let carried = BackScroll {
        prepared: None,
        publishable: Some(STAGED_BACK_SCROLL.pixels()),
    };
    resumed.back_scroll(carried, Held, Encode);
    assert_eq!(resumed.video.batch.registers.scroll[1], STAGED_BACK_SCROLL);
    assert_eq!(resumed.video.committed.scroll[1], shown);
    resumed.back_scroll(carried, Publishes, Encode);
    assert_eq!(resumed.video.committed.scroll[1], STAGED_BACK_SCROLL);
}
