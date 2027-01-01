use super::{RoomVideo, restore};
use crate::production::played::{Content, RoomDisplay, State, tests};
use crate::state::video::{SamusTileUploads, StandingStrips};
use data::assets::art::{TILE_SIDE, Tile, TileSheet};
use data::assets::samus::body::{Standing, StandingStripId};
use data::assets::samus::{TileStrip, TileUpload, TilesId};
use player::appearance::{ArtDisplacement, ElevatorArt, StandingPoseArt};
use render::budget::{Rules, SlotsUsed, TableSize};

fn strip(inks: &[u8]) -> TileStrip {
    let tiles = inks.iter().map(|&ink| solid(ink)).collect();
    TileStrip::new(TileSheet(tiles)).unwrap()
}

const fn solid(ink: u8) -> Tile {
    let row = [ink; TILE_SIDE];
    Tile([row; TILE_SIDE])
}

fn content() -> Content {
    let pose = StandingPoseArt {
        displacement: ArtDisplacement(0),
        steps: std::collections::BTreeMap::new(),
    };
    let standing = Standing {
        pictures: ElevatorArt {
            left: pose.clone(),
            right: pose,
        },
        uploads: [StandingStripId(0), StandingStripId(1)]
            .into_iter()
            .zip([strip(&[6]), strip(&[7, 8])])
            .collect(),
    };
    let old = TileUpload {
        first: strip(&[1, 2, 3]),
        second: Some(strip(&[4, 5, 6])),
    };
    let shorter = TileUpload {
        first: strip(&[9, 10]),
        second: None,
    };
    let next = TileUpload {
        first: strip(&[11, 12, 13]),
        second: Some(strip(&[14])),
    };
    Content {
        samus_uploads: Some(Vec::from([old, shorter, next])),
        standing: Some(standing),
        ..tests::content()
    }
}

fn draw(
    batch: &mut crate::state::video::NmiBatch,
    art: TilesId,
    sink: RoomDisplay,
    table: &render::sprite::SpriteTable,
) -> Result<Option<super::Platform>, super::Fault> {
    batch.check_sprite_table().map_err(super::Fault::Sprites)?;

    sink.stage(|| batch.stage_oam(&crate::exact::sprites::table::encode(table, &batch.oam)));
    batch
        .reserve_sprites(SlotsUsed::restore(batch.sprites.rules(), 1).unwrap())
        .unwrap();
    if art == TilesId(1) {
        batch.queue_standing_strips(StandingStrips {
            upper_first: Some(StandingStripId(0)),
            lower_first: Some(StandingStripId(0)),
            lower_second: Some(StandingStripId(1)),
            ..StandingStrips::default()
        });
    }
    Ok(None)
}

fn prepare(room: &mut RoomVideo, sink: RoomDisplay, x: u8, art: TilesId) {
    let mut history = room.next_tables().unwrap();
    history.prepared.horizontal(SlotsUsed::NONE, x).unwrap();
    history
        .prepared
        .finish(SlotsUsed::restore(history.prepared.rules(), 1).unwrap())
        .unwrap();
    room.sprite_pending
        .prepare(
            sink,
            (&mut room.video.batch, &mut room.pending_platform),
            |batch| draw(batch, art, sink, &history.prepared),
        )
        .unwrap();
    let _ = room.sprite_tables.insert(history);
    room.video.batch.queue_samus_tiles(SamusTileUploads {
        top: Some(art),
        bottom: Some(art),
    });
}

fn show(room: &mut RoomVideo, content: &Content) {
    room.publish_deferred_shaft(content).unwrap();
    State::publish_sprites(room, content).unwrap();
    let _ = room
        .publish_room(content.standing.as_ref(), RoomDisplay::Encode)
        .unwrap();
}

#[test]
fn an_empty_discard_resumes_before_the_first_draw() {
    let fresh = RoomVideo::default();
    let mut hidden = fresh.clone();
    hidden.route_shaft_sprites(Some(RoomDisplay::Discard));
    let mut resumed = restore(hidden);
    resumed.route_shaft_sprites(Some(RoomDisplay::Encode));
    assert_eq!(resumed, fresh);
}

#[test]
fn restoring_discarded_sprites_retains_the_shown_art_and_pending_draw_separately() {
    let content = content();
    let mut live = RoomVideo::default();
    let mut hidden = live.clone();
    hidden.route_shaft_sprites(Some(RoomDisplay::Discard));
    for (x, art) in [(12, TilesId(0)), (19, TilesId(1))] {
        prepare(&mut live, RoomDisplay::Encode, x, art);
        show(&mut live, &content);
        prepare(&mut hidden, RoomDisplay::Discard, x, art);
        hidden.publish_deferred_shaft(&content).unwrap();
    }
    prepare(&mut live, RoomDisplay::Encode, 24, TilesId(2));
    prepare(&mut hidden, RoomDisplay::Discard, 24, TilesId(2));
    let initial = RoomVideo::default();
    assert_eq!(hidden.video.memory, initial.video.memory);
    assert_eq!(hidden.video.batch.oam, initial.video.batch.oam);
    assert_eq!(hidden.video.batch.sprites, initial.video.batch.sprites);
    let mut resumed = restore(hidden);
    resumed.route_shaft_sprites(Some(RoomDisplay::Encode));
    assert_eq!(resumed.video.memory.oam.low[0].x, 19);
    assert_eq!(resumed.video.batch.oam.low[0].x, 24);
    assert_eq!(resumed, live);
    show(&mut resumed, &content);
    show(&mut live, &content);
    assert_eq!(resumed.video.memory.oam.low[0].x, 24);
    assert_eq!(resumed, live);
}

#[test]
fn the_discarded_pending_cursor_must_match_the_admitted_table() {
    let mut room = RoomVideo::default();
    let different = Rules {
        slots: TableSize::new(16).unwrap(),
    };
    room.route_shaft_sprites(Some(RoomDisplay::Discard));
    prepare(&mut room, RoomDisplay::Discard, 17, TilesId(0));
    let mut resumed = restore(room);
    assert_eq!(resumed.check_sprites(Rules::REFERENCE), Ok(()));
    resumed.video.batch.begin_sprite_table(different);
    assert_eq!(
        resumed.check_sprites(different),
        Err(super::Fault::VideoMemory)
    );
}

#[test]
fn a_prepared_picture_can_publish_while_discarded_then_resume_without_another_draw() {
    let content = content();
    let mut live = RoomVideo::default();
    prepare(&mut live, RoomDisplay::Encode, 33, TilesId(1));
    let mut hidden = live.clone();
    hidden.route_shaft_sprites(Some(RoomDisplay::Discard));
    hidden.publish_deferred_shaft(&content).unwrap();
    assert_eq!(hidden.video.memory, live.video.memory);
    show(&mut live, &content);
    let mut resumed = restore(hidden);
    resumed.route_shaft_sprites(Some(RoomDisplay::Encode));
    assert_eq!(resumed, live);
}

#[test]
fn leaving_the_shaft_stops_deferring_ordinary_uploads() {
    let content = content();
    let mut hidden = RoomVideo::default();
    hidden.route_shaft_sprites(Some(RoomDisplay::Discard));
    prepare(&mut hidden, RoomDisplay::Discard, 33, TilesId(1));
    hidden.publish_deferred_shaft(&content).unwrap();
    hidden.route_shaft_sprites(None);
    let queued = SamusTileUploads {
        top: Some(TilesId(2)),
        bottom: None,
    };
    hidden.video.batch.queue_samus_tiles(queued);
    hidden.publish_deferred_shaft(&content).unwrap();
    assert_eq!(hidden.video.batch.samus_tiles, queued);
}
