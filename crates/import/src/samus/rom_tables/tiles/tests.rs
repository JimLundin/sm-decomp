use super::{
    FrameTiles, GRAPHICS_BANKS, POSE_COUNT, PoseId, SamusTiles, TileDefinition, decode_definition,
    load,
};
use crate::dma::{Graphics, GraphicsBank};
use crate::rom::RomAddress;
use crate::samus::rom_tables::records::animation::{AnimationDelays, AnimationFrame};
use crate::samus::rom_tables::records::tiles::TileDefinitionId;

#[test]
fn a_definition_is_a_long_source_and_two_sizes() {
    let definition = decode_definition([0x00, 0xE1, 0x9C, 0xC0, 0x00, 0x80, 0x00]);
    assert_eq!(
        definition,
        TileDefinition {
            source: RomAddress {
                bank: 0x9C,
                offset: 0xE100
            },
            first: 0xC0,
            second: 0x80,
        }
    );
    assert_eq!(
        definition.second_source(),
        RomAddress {
            bank: 0x9C,
            offset: 0xE1C0
        }
    );
}

#[test]
fn graphics_resolve_within_a_loaded_bank() {
    let graphics = Graphics::new(Vec::from([GraphicsBank {
        bank: 0x9E,
        bytes: Vec::from([1, 2, 3, 4]),
    }]));
    let at = |offset| RomAddress { bank: 0x9E, offset };
    assert_eq!(graphics.bytes(at(0x8001), 2), Some([2, 3].as_slice()));
    assert_eq!(graphics.bytes(at(0x8003), 2), None);
    assert_eq!(graphics.bytes(at(0x7FFF), 1), None);
    assert_eq!(
        graphics.bytes(
            RomAddress {
                bank: 0x9D,
                offset: 0x8000
            },
            1
        ),
        None
    );
}

#[test]
fn the_parts_constructor_keeps_definitions_seven_bytes_apart() {
    let tiles = SamusTiles::new(
        Vec::from([Vec::from([FrameTiles {
            top: TileDefinitionId(1),
            bottom: None,
        }])]),
        Vec::from([TileDefinition::default(), TileDefinition::default()]),
    )
    .unwrap();
    assert_eq!(
        tiles
            .frame(PoseId(0), AnimationFrame(0))
            .map(|frame| frame.top),
        Some(TileDefinitionId(1))
    );
    assert_eq!(tiles.frame(PoseId(0), AnimationFrame(1)), None);
    assert_eq!(tiles.at_pointer(7), Some(TileDefinitionId(1)));
    assert_eq!(tiles.pointer(TileDefinitionId(1)), Some(7));
    assert_eq!(tiles.at_pointer(8), None);
}

#[test]
fn the_parts_constructor_refuses_a_pointer_past_the_word_range() {
    let count = usize::from(u16::MAX) / 7 + 1;
    let definitions = |total| std::iter::repeat_n(TileDefinition::default(), total).collect();
    assert_eq!(
        SamusTiles::new(Vec::new(), definitions(count)).map(|tables| tables.definition_count()),
        Some(count)
    );
    assert_eq!(SamusTiles::new(Vec::new(), definitions(count + 1)), None);
}

struct TilePointers {
    pose: u16,
    frame: u16,
    top: u16,
    bottom: u16,
}

const EXPECTED_POINTERS: [TilePointers; 4] = [
    TilePointers {
        pose: 0x19,
        frame: 0x0B,
        top: 0xCD92,
        bottom: 0xD270,
    },
    TilePointers {
        pose: 0x1A,
        frame: 0x0B,
        top: 0xCD99,
        bottom: 0xD277,
    },
    TilePointers {
        pose: 0x81,
        frame: 0x1B,
        top: 0xCD92,
        bottom: 0xD270,
    },
    TilePointers {
        pose: 0x82,
        frame: 0x1B,
        top: 0xCD99,
        bottom: 0xD277,
    },
];

#[test]
#[ignore = "requires the player's ROM"]
fn the_tables_decode_as_the_bank_logs_say() {
    let cartridge = crate::rom::required_rom();
    let poses = crate::samus::rom_tables::poses(cartridge.lorom()).unwrap();
    let delays = crate::samus::rom_tables::animation::delays(cartridge.lorom(), &poses).unwrap();
    let tiles = load(cartridge.lorom(), &delays, &poses).unwrap();
    check_known_definitions(&tiles);
    check_listed_pointers(&tiles, &delays);
    let graphics = super::graphics(cartridge.lorom(), GRAPHICS_BANKS).unwrap();
    let selected = &tiles;
    let uploads = (0..POSE_COUNT)
        .flat_map(|pose| {
            (0..).map_while(move |frame| selected.frame(PoseId(pose), AnimationFrame(frame)))
        })
        .flat_map(|found| std::iter::once(found.top).chain(found.bottom));
    for id in uploads {
        let selected_definition = selected.definition(id).unwrap();
        assert_ne!(
            graphics.bytes(
                selected_definition.source,
                usize::from(selected_definition.first)
            ),
            None
        );
        assert_ne!(
            graphics.bytes(
                selected_definition.second_source(),
                usize::from(selected_definition.second)
            ),
            None
        );
    }
}

#[derive(Debug, PartialEq, Eq)]
struct FrameDefinitions {
    top_pointer: Option<u16>,
    top: TileDefinition,
    bottom_pointer: Option<u16>,
    bottom: TileDefinition,
}

fn frame_definitions(tiles: &SamusTiles, pose: u16, frame: u16) -> FrameDefinitions {
    let tile_frame = tiles.frame(PoseId(pose), AnimationFrame(frame)).unwrap();
    let top = tiles.definition(tile_frame.top).copied().unwrap();
    let bottom = tile_frame
        .bottom
        .and_then(|id| tiles.definition(id))
        .copied()
        .unwrap();
    FrameDefinitions {
        top_pointer: tiles.pointer(tile_frame.top),
        top,
        bottom_pointer: tile_frame.bottom.and_then(|id| tiles.pointer(id)),
        bottom,
    }
}

const fn tile(bank: u8, offset: u16, first: u16, second: u16) -> TileDefinition {
    TileDefinition {
        source: RomAddress { bank, offset },
        first,
        second,
    }
}

fn check_known_definitions(tiles: &SamusTiles) {
    assert_eq!(
        frame_definitions(tiles, 1, 0),
        FrameDefinitions {
            top_pointer: Some(0xD0B0),
            top: tile(0x9C, 0xE100, 0xC0, 0x80),
            bottom_pointer: Some(0xD1C8),
            bottom: tile(0x9D, 0x8820, 0xC0, 0xC0),
        }
    );
    assert_eq!(
        frame_definitions(tiles, 0x1D, 0),
        FrameDefinitions {
            top_pointer: Some(0xD613),
            top: tile(0x9C, 0x8000, 0x60, 0x40),
            bottom_pointer: Some(0xD19E),
            bottom: tile(0x9D, 0x8000, 0x80, 0x80),
        }
    );
}

fn check_listed_pointers(tiles: &SamusTiles, delays: &AnimationDelays) {
    for TilePointers {
        pose,
        frame,
        top,
        bottom,
    } in EXPECTED_POINTERS
    {
        let listed = delays.of(PoseId(pose)).unwrap().len();
        assert_eq!(usize::from(frame).cmp(&listed), core::cmp::Ordering::Less);
        let reached = tiles.frame(PoseId(pose), AnimationFrame(frame)).unwrap();
        assert_eq!(tiles.pointer(reached.top), Some(top));
        assert_eq!(
            reached.bottom.and_then(|id| tiles.pointer(id)),
            Some(bottom)
        );
    }
    assert_eq!(
        tiles.definition_count().cmp(&300),
        core::cmp::Ordering::Greater
    );
}
