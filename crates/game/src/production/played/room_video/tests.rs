use super::*;
use crate::exact::enemy_tiles::{ENEMY_SHEET_BYTES, ENEMY_UPLOAD_BYTES};
use crate::exact::vram_map::index;
use crate::state::video::Scroll;
use data::assets::art::{TILE_SIDE, Tile};
use data::assets::landing_site::Fills;

fn restore(room: RoomVideo) -> RoomVideo {
    let bytes = canonical::try_to_bytes(&room).unwrap();
    drop(room);
    canonical::from_bytes(&bytes).unwrap()
}

#[test]
fn room_video_restore_continues_the_selected_standard_object_read() {
    let graphics = StandardGraphics {
        background: vec![1; room_region(RoomRegion::StandardBg3).len()],
        sprites: vec![2, 3, 4, 5],
        sprite_source: BusAddress::default().advanced(2),
        sprite_length: 4,
        fills: Fills {
            top_band: 0,
            first_blank: 0,
            second_blank: 0,
        },
    };
    let mut room = RoomVideo::default();
    room.standard_graphics(&graphics, 2).unwrap();
    let mut room = restore(room);
    let transfer = room.standard_objects().unwrap();
    assert_eq!(transfer.selected, Some(graphics.sprite_source.advanced(2)));
    assert_eq!(transfer.pending.unwrap().value, 3);
    assert_eq!(room.standard_bg3().unwrap(), graphics.background);
    room.finish_standard_objects(&graphics.sprites).unwrap();
    let start = index(Room(RoomTarget::SpritePage));
    assert_eq!(&room.video.memory.vram[start..][..2], &[0x0302, 0x0504]);
    assert_eq!(room.standard_objects().unwrap().committed, 4);
}

#[test]
fn room_video_restore_stages_then_services_the_original_enemy_bytes() {
    let mut room = RoomVideo::default();
    room.offer_enemy_tiles(
        Some(EnemyStaging::Cleared),
        vec![
            EnemyTilePatch {
                offset: 0,
                bytes: vec![0x12, 0x34],
            },
            EnemyTilePatch {
                offset: ENEMY_SHEET_BYTES - 2,
                bytes: vec![0x56, 0x78],
            },
        ],
    );
    let mut room = restore(room);
    assert!(room.staged_enemy_tiles().is_none());
    room.prepare_enemy_tiles().unwrap();
    room.queue_enemy_tiles().unwrap();

    let mut room = restore(room);
    assert_eq!(room.uploaded_enemy_tiles().unwrap()[0], 0);
    assert_eq!(room.video.batch.vram.len(), 1);
    assert_eq!(&room.staged_enemy_tiles().unwrap()[..2], &[0x12, 0x34]);
    for _ in 1..ENEMY_SHEET_BYTES / ENEMY_UPLOAD_BYTES {
        room.queue_enemy_tiles().unwrap();
    }

    let mut room = restore(room);
    assert!(room.staged_enemy_tiles().is_none());
    assert!(room.queue_enemy_tiles().is_none());
    let sheet = room.uploaded_enemy_tiles().unwrap();
    assert!(sheet.iter().all(|&word| word == 0));
    let serviced = room
        .publish_room(None, super::super::RoomDisplay::Encode)
        .unwrap();
    assert_eq!(serviced.len(), ENEMY_SHEET_BYTES / ENEMY_UPLOAD_BYTES);
    let sheet = room.uploaded_enemy_tiles().unwrap();
    assert_eq!(sheet[0], 0x3412);
    assert_eq!(sheet.last(), Some(&0x7856));
    assert_eq!(room.video.batch.vram, Vec::<VramTransfer>::new());
}

#[test]
fn room_video_restore_keeps_shaft_shadow_and_pending_publication() {
    let shadow = room_region(RoomRegion::ShaftBg2Staging);
    let platform = place(Room(RoomTarget::ShaftPlatform));
    let enemy_sheet = index(Room(RoomTarget::EnemySheet));
    let mut room = RoomVideo::default();
    room.tileset(
        &TileSheet(vec![Tile([[1; TILE_SIDE]; TILE_SIDE]); 192]),
        super::super::RoomDisplay::Encode,
    )
    .unwrap();
    room.room_loaded(vec![DoorEnemyTiles {
        to: enemy_sheet,
        words: vec![0x4567],
    }]);
    room.initialize_effects();
    room.shaft_raster = ShaftRaster::Installed;
    room.picture = BackgroundPicture {
        alignment: render::level_lines::FrontAlignment(Scroll { x: 1, y: 2 }.pixels()),
        anchor: Some(render::level_lines::ShaftAnchor(
            Scroll { x: 3, y: 4 }.pixels(),
        )),
        prepared: Scroll { x: 5, y: 6 }.pixels(),
    };
    let picture = room.picture;
    room.video.batch.registers.scroll[1] = Scroll { x: 5, y: 6 };
    room.pending_platform = Some(Platform {
        start: platform,
        tiles: [7, 8, 9, 10],
    });
    room.begin_ordinary_sprites();
    room.video.batch.oam.low[0].x = 12;
    room.video.memory.vram[shadow.clone()].fill(0);

    let mut room = restore(room);
    assert!(room.shaft_raster_finished());
    assert!(room.idle_hdma().is_some());
    assert_eq!(room.picture, picture);
    assert_eq!(room.shaft_bg2_shadow().unwrap()[0], 0x00ff);
    assert_eq!(room.video.memory.vram[shadow.start], 0);
    assert_eq!(room.video.memory.oam.low[0].x, 0);
    assert_eq!(room.video.committed.scroll[1], Scroll::default());

    room.install_door_enemy_tiles(super::super::RoomDisplay::Encode)
        .unwrap();
    room.publish_room(None, super::super::RoomDisplay::Encode)
        .unwrap();
    room.back_scroll(
        BackScroll {
            prepared: None,
            publishable: Some(room.picture.prepared),
        },
        PassagePublication::Publishes,
    );
    room.publish_sprites().unwrap();
    assert_eq!(room.video.memory.vram[enemy_sheet], 0x4567);
    assert_eq!(room.video.memory.vram[shadow.start], 0);
    assert_eq!(room.shaft_bg2_shadow().unwrap()[0], 0x00ff);
    assert_eq!(room.video.committed.scroll[1], Scroll { x: 5, y: 6 });
    assert!(room.pending_platform().is_none());
    assert_eq!(
        &room.video.memory.vram[usize::from(platform.0)..][..4],
        &[7, 8, 9, 10]
    );
    assert_eq!(room.video.memory.oam.low[0].x, 12);
}

#[test]
fn discarded_tileset_keeps_its_staging_source_for_later_shaft_work() {
    use super::super::RoomDisplay;

    let sheet = TileSheet(vec![Tile([[1; TILE_SIDE]; TILE_SIDE]); 192]);
    let mut encoded = RoomVideo::default();
    let mut discarded = encoded.clone();
    encoded.tileset(&sheet, RoomDisplay::Encode).unwrap();
    discarded.tileset(&sheet, RoomDisplay::Discard).unwrap();

    assert!(encoded.shaft_bg2_shadow().is_some());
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
    room.video.batch.oam.low[0].x = 17;
    room.video.batch.sprites = SlotsUsed(reach.strict_add(1));
    let before = room.clone();
    let invalid = canonical::try_to_bytes(&room).unwrap();
    assert!(canonical::from_bytes::<RoomVideo>(&invalid).is_err());
    assert!(!room.video.valid_image());
    assert_eq!(
        room.publish_sprites(),
        Err(Fault::Sprites(Refusal::InvalidCursor))
    );
    assert_eq!(room, before);

    room.video.batch.sprites = SlotsUsed(reach);
    let mut room = restore(room);
    assert!(room.video.valid_image());
    room.publish_sprites().unwrap();
    assert_eq!(room.video.batch.sprites, SlotsUsed::NONE);
    assert_eq!(room.video.memory.oam.low[0].x, 17);
    room.video.batch.oam.low[0].x = 21;
    room.publish_sprites().unwrap();
    assert_eq!(room.video.memory.oam.low[0].x, 17);
}
