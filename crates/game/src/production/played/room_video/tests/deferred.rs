use super::{RoomVideo, move_first_sprite, restore};
use crate::production::played::{
    Content, PictureSinks, RoomDisplay, ShaftPictureSink, State, tests,
};
use crate::state::video::{SamusTileUploads, StandingStrips};
use data::assets::art::{TILE_SIDE, Tile, TileSheet};
use data::assets::samus::body::{Standing, StandingStripId};
use data::assets::samus::{TileStrip, TileUpload, TilesId};
use player::appearance::{ArtDisplacement, ElevatorArt, StandingPoseArt};
use render::budget::{Rules, SlotsUsed, TableSize};

const DISCARD: PictureSinks = PictureSinks {
    display: RoomDisplay::Discard,
    shaft: ShaftPictureSink::Discard,
    ..PictureSinks::ENCODE
};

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
    x: u8,
    art: TilesId,
) -> Result<Option<super::Platform>, super::Fault> {
    batch.check_sprite_table().map_err(super::Fault::Sprites)?;
    move_first_sprite(batch, x);
    batch.reserve_sprites(SlotsUsed(1));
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

fn prepare(room: &mut RoomVideo, sink: ShaftPictureSink, x: u8, art: TilesId) {
    room.sprite_pending
        .prepare(
            sink,
            (&mut room.video.batch, &mut room.pending_platform),
            |batch| draw(batch, x, art),
        )
        .unwrap();
    room.video.batch.queue_samus_tiles(SamusTileUploads {
        top: Some(art),
        bottom: Some(art),
    });
}

fn show(room: &mut RoomVideo, content: &Content) {
    State::publish_sprites(room, content).unwrap();
    let _ = room
        .publish_room(content.standing.as_ref(), RoomDisplay::Encode)
        .unwrap();
}

#[test]
fn restoring_discarded_sprites_retains_the_shown_art_and_pending_draw_separately() {
    let content = content();
    let mut live = RoomVideo::default();
    let mut hidden = live.clone();
    hidden.route_shaft_sprites(Some(DISCARD));
    for (x, art) in [(12, TilesId(0)), (19, TilesId(1))] {
        prepare(&mut live, ShaftPictureSink::Encode, x, art);
        show(&mut live, &content);
        prepare(&mut hidden, ShaftPictureSink::Discard, x, art);
        hidden.publish_deferred_shaft(&content).unwrap();
    }
    prepare(&mut live, ShaftPictureSink::Encode, 24, TilesId(2));
    prepare(&mut hidden, ShaftPictureSink::Discard, 24, TilesId(2));
    let initial = RoomVideo::default();
    assert_eq!(hidden.video.memory, initial.video.memory);
    assert_eq!(hidden.video.batch.oam, initial.video.batch.oam);
    assert_eq!(hidden.video.batch.sprites, initial.video.batch.sprites);
    let mut resumed = restore(hidden);
    resumed.route_shaft_sprites(Some(PictureSinks::ENCODE));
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
    room.route_shaft_sprites(Some(DISCARD));
    prepare(&mut room, ShaftPictureSink::Discard, 17, TilesId(0));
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
    prepare(&mut live, ShaftPictureSink::Encode, 33, TilesId(1));
    let mut hidden = live.clone();
    hidden.route_shaft_sprites(Some(DISCARD));
    hidden.publish_deferred_shaft(&content).unwrap();
    assert_eq!(hidden.video.memory, live.video.memory);
    show(&mut live, &content);
    let mut resumed = restore(hidden);
    resumed.route_shaft_sprites(Some(PictureSinks::ENCODE));
    assert_eq!(resumed, live);
}

#[test]
fn leaving_the_shaft_stops_deferring_ordinary_uploads() {
    let content = content();
    let mut hidden = RoomVideo::default();
    hidden.route_shaft_sprites(Some(DISCARD));
    prepare(&mut hidden, ShaftPictureSink::Discard, 33, TilesId(1));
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
