use super::*;
use crate::state::video::{ColourWrite, FixedColour};

#[test]
fn direct_black_preserves_the_next_nmi_colour_writes() {
    let queued = [ColourWrite(0x25), ColourWrite(0x4c), ColourWrite(0x91)];
    let mut video = Video::default();
    video.committed.colour_math.fixed = FixedColour {
        red: 2,
        green: 3,
        blue: 4,
    };
    video.batch.fixed_colour = queued;
    let mut loader = State::new(
        Area::Ceres,
        AreaMaps::default(),
        ShadowTilemaps {
            bg1: vec![0; 1024],
            bg2: vec![0; 1024],
        },
    );
    let graphics = Graphics {
        background: vec![0; 4096],
        sprites: vec![0],
        sprite_source: data::dma::BusAddress::default(),
        sprite_length: 1,
        fills: data::assets::landing_site::Fills {
            top_band: 0x00f,
            first_blank: 0x06f,
            second_blank: 0,
        },
    };
    let mut random = RandomSequence {
        number: shared_random::RandomNumber(0),
    };
    loader
        .advance(
            rooms::NamedStart::LandingSite,
            Loader {
                random: &mut random,
                video: &mut video,
                content: &graphics,
            },
            Work::Open(TransferPosition::BetweenReads(0)),
        )
        .unwrap();
    assert_eq!(video.committed.colour_math.fixed, FixedColour::default());
    assert_eq!(video.batch.fixed_colour, queued);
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

#[test]
fn explored_cells_round_trip_through_squares() {
    let mut explored = MapCells::default();
    explored.0[0] = 1;
    explored.0[3] = 1 << 63 | 1 << 5;
    assert_eq!(cells(&squares(&explored)), Some(explored));
}
