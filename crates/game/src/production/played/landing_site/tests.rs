use super::{
    Area, AreaMaps, Bytes, Graphics, LoadPhase, Loader, RandomSequence, ShadowTilemaps, State,
    Video, Work,
};
use crate::state::video::{ColourWrite, FixedColour};
use data::assets::art::{Tile, TileSheet};
use data::assets::landing_site::{BACKGROUND_TILES, OBJECT_TILES};
use rooms::landing_load::{ColourRow, SpriteProgress};

fn opening_video(queued: [ColourWrite; 3]) -> Video {
    let blank = Video::default();
    let committed = blank.committed;
    let colour_math = committed.colour_math;
    let batch = blank.batch;
    let mut video = Video {
        committed: crate::state::video::Registers {
            colour_math: crate::state::video::ColourMath {
                fixed: FixedColour {
                    red: 2,
                    green: 3,
                    blue: 4,
                },
                ..colour_math
            },
            mode: crate::state::video::BgMode(0x17),
            ..committed
        },
        batch: crate::state::video::NmiBatch {
            fixed_colour: queued,
            ..batch
        },
        ..blank
    };
    video
        .batch
        .registers
        .main_screen
        .insert(crate::state::video::Layer::Bg4);
    video
}

fn ceres_loader() -> State {
    State::new(
        Area::Ceres,
        AreaMaps::default(),
        ShadowTilemaps {
            bg1: Vec::from([0; 1024]),
            bg2: Vec::from([0; 1024]),
        },
    )
}

fn blank_graphics() -> Graphics {
    Graphics {
        background: TileSheet(Vec::from_iter(core::iter::repeat_n(
            Tile::default(),
            BACKGROUND_TILES,
        ))),
        sprites: TileSheet(Vec::from_iter(core::iter::repeat_n(
            Tile::default(),
            OBJECT_TILES,
        ))),
        fills: data::assets::landing_site::Fills {
            top_band: types::Picture::new(0x00f).unwrap(),
            first_blank: types::Picture::new(0x06f).unwrap(),
            second_blank: types::Picture::new(0).unwrap(),
        },
    }
}

#[test]
fn opening_landing_publishes_background_and_keeps_queued_colour_writes() {
    let queued = [ColourWrite(0x25), ColourWrite(0x4c), ColourWrite(0x91)];
    let mut video = opening_video(queued);
    let mut loader = ceres_loader();
    let mut graphics = blank_graphics();
    let mut random = RandomSequence {
        number: shared_random::RandomNumber(0),
    };
    let last_tile = graphics.background.0.last_mut().unwrap();
    let first_pixel = last_tile
        .0
        .last_mut()
        .expect("a tile row")
        .first_mut()
        .expect("a tile pixel");
    *first_pixel = 2;
    video.memory.vram.write_word(0x5000, 0xbeef);
    loader
        .advance(
            types::NamedStart::LandingSite,
            Loader {
                random: &mut random,
                video: &mut video,
                content: &graphics,
            },
            Work::Open(Bytes(0)),
        )
        .unwrap();
    assert_eq!(video.committed.colour_math.fixed, FixedColour::default());
    assert_eq!(video.batch.fixed_colour, queued);
    assert_eq!(
        video.memory.vram.as_slice().get(0x4fff..=0x5000),
        Some([0x8000, 0xbeef].as_slice())
    );
    video.commit_registers();
    assert_eq!(
        video.committed.colour_math.fixed,
        FixedColour {
            red: 5,
            green: 12,
            blue: 17
        }
    );
}

#[derive(serde::Serialize)]
struct ProgressWire {
    length: Bytes,
    accepted: Bytes,
}

#[test]
fn the_landing_checkpoint_checks_sprite_progress_and_colour_rows() {
    let length = Bytes(6);
    for accepted in [Bytes(2), length] {
        let phase = LoadPhase::Sprites(SpriteProgress::new(length, accepted).unwrap());
        let saved = canonical::try_to_bytes(&phase).unwrap();
        assert_eq!(canonical::from_bytes::<LoadPhase>(&saved).unwrap(), phase);
    }
    let invalid = canonical::try_to_bytes(&ProgressWire {
        length,
        accepted: Bytes(7),
    })
    .unwrap();
    assert_eq!(
        canonical::from_bytes::<SpriteProgress>(&invalid),
        Err(canonical::DecodeError::Refused)
    );

    for row in 0..=7 {
        let colour_row = ColourRow::new(row).unwrap();
        let saved = canonical::try_to_bytes(&colour_row).unwrap();
        assert_eq!(
            canonical::from_bytes::<ColourRow>(&saved).unwrap(),
            colour_row
        );
    }
    let bad_row = canonical::try_to_bytes(&8_u8).unwrap();
    assert_eq!(
        canonical::from_bytes::<ColourRow>(&bad_row),
        Err(canonical::DecodeError::Refused)
    );
}
