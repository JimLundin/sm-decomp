use super::{
    AxisFlip, Block, BlockKind, BombableBts, Bts, DoorMark, DoorPlace, Offset, PlmChoice,
    RoomMarkFlag, ScrollArea, Slope, Tile, TileNumber, cell,
};

#[test]
fn every_block_word_and_bts_goes_back_out_exact() {
    for word in (0..=u16::MAX).step_by(7) {
        for bts in 0..=u8::MAX {
            let block = Block::new(word, bts);
            assert_eq!(block.word(), word, "{word:04x}");
            assert_eq!(
                block.kind.cartridge_bts(),
                Some(bts),
                "{word:04x} {bts:02x}"
            );
        }
    }
    for nybble in 0..16_u8 {
        assert_eq!(BlockKind::new(nybble, 0).nybble(), nybble);
    }
}

struct BtsCase {
    nybble: u8,
    bts: u8,
    kind: BlockKind,
}

const BTS_CASES: &[BtsCase] = &[
    BtsCase {
        nybble: 0x1,
        bts: 0xc5,
        kind: BlockKind::Slope(Slope {
            shape: 5,
            bit5: RoomMarkFlag::Clear,
            x_flip: AxisFlip::Reversed,
            y_flip: AxisFlip::Reversed,
        }),
    },
    BtsCase {
        nybble: 0x5,
        bts: 0xff,
        kind: BlockKind::HorizontalExtension(Offset(-1)),
    },
    BtsCase {
        nybble: 0xd,
        bts: 0xf0,
        kind: BlockKind::VerticalExtension(Offset(-16)),
    },
    BtsCase {
        nybble: 0x9,
        bts: 3,
        kind: BlockKind::Door(DoorMark {
            door: DoorPlace(3),
            flag: RoomMarkFlag::Clear,
        }),
    },
    BtsCase {
        nybble: 0xc,
        bts: 0x04,
        kind: BlockKind::Shootable(PlmChoice::Common(4)),
    },
    BtsCase {
        nybble: 0xc,
        bts: 0x82,
        kind: BlockKind::Shootable(PlmChoice::Area(2)),
    },
    BtsCase {
        nybble: 0xb,
        bts: 0x0e,
        kind: BlockKind::Special(PlmChoice::Common(0x0e)),
    },
    BtsCase {
        nybble: 0xf,
        bts: 0x01,
        kind: BlockKind::Bombable(BombableBts::Plm(1)),
    },
    BtsCase {
        nybble: 0x7,
        bts: 0x80,
        kind: BlockKind::BombableAir(BombableBts::Inert(0)),
    },
    BtsCase {
        nybble: 0x8,
        bts: 0x12,
        kind: BlockKind::Solid(Bts(0x12)),
    },
];

#[test]
fn each_bts_is_typed_for_its_block_type() {
    for &BtsCase { nybble, bts, kind } in BTS_CASES {
        assert_eq!(BlockKind::new(nybble, bts), kind);
    }
}

#[test]
fn every_block_type_is_its_room_cell_and_back() {
    use types::room_cell::{Inside, Mark, MarkMeaning, ReactingMark};
    for word in [
        0x0000_u16, 0x1c05, 0x2fff, 0x5123, 0x6001, 0x8abc, 0x9400, 0xa001, 0xd002, 0xe003,
    ] {
        for bts in [0x00_u8, 0x01, 0x45, 0x7f, 0x80, 0xff] {
            assert_nonreacting_roundtrip(word, bts);
        }
    }
    for word in [0x3000_u16, 0x4001, 0x7002, 0xb003, 0xc004, 0xf005] {
        let block = Block::new(word, 0x45);
        assert_eq!(
            cell::room_cell(block, None),
            None,
            "a reacting cell's mark is the importer's"
        );
        let mark = ReactingMark {
            number: 0x45,
            means: MarkMeaning::Inert,
            inside: Inside::HoldsNoPlace,
        };
        let cell =
            cell::room_cell(block, Some(types::room_cell::Mark::Reacting(mark.clone()))).unwrap();
        assert_eq!(cell.mark, Mark::Reacting(mark));
        assert_eq!(cell::word(cell.kind, cell.look), word);
        assert_eq!(cell::packed_mark(&cell.mark, None), Some(0x45));
    }
}

fn assert_nonreacting_roundtrip(word: u16, bts: u8) {
    use types::room_cell::{Mark, SlopeMark, TerrainGeometry};
    let block = Block::new(word, bts);
    let (resolved, slope) = match block.kind {
        BlockKind::Slope(slope) => (
            Some(Mark::Slope(SlopeMark {
                geometry: TerrainGeometry::Quarters([[types::Quarter::Open; 2]; 2]),
                flag: if bts & 32 != 0 {
                    RoomMarkFlag::Set
                } else {
                    RoomMarkFlag::Clear
                },
            })),
            Some(slope),
        ),
        BlockKind::Air(_)
        | BlockKind::SpikeAir(_)
        | BlockKind::SpecialAir(_)
        | BlockKind::ShootableAir(_)
        | BlockKind::HorizontalExtension(_)
        | BlockKind::UnusedAir(_)
        | BlockKind::BombableAir(_)
        | BlockKind::Solid(_)
        | BlockKind::Door(_)
        | BlockKind::Spike(_)
        | BlockKind::Special(_)
        | BlockKind::Shootable(_)
        | BlockKind::VerticalExtension(_)
        | BlockKind::Grapple(_)
        | BlockKind::Bombable(_) => (None, None),
    };
    let cell = cell::room_cell(block, resolved).unwrap();
    assert_eq!(cell::word(cell.kind, cell.look), word);
    assert_eq!(cell::packed_mark(&cell.mark, slope), Some(bts));
}

#[test]
fn every_scroll_byte_goes_back_out_exact() {
    for value in 0..=u8::MAX {
        assert_eq!(u8::from(ScrollArea::from(value)), value);
    }
    assert_eq!(ScrollArea::from(3), ScrollArea::Unknown(3));
}

#[test]
fn the_first_authored_place_past_the_cartridge_range_is_kept_as_a_door_key() {
    let authored = Block {
        kind: BlockKind::Door(DoorMark {
            door: DoorPlace(128),
            flag: RoomMarkFlag::Set,
        }),
        ..Block::default()
    };
    assert_eq!(authored.kind.cartridge_bts(), None);
    let room_cell = cell::room_cell(authored, None).unwrap();
    assert_eq!(
        room_cell.mark,
        types::room_cell::Mark::Door(DoorMark {
            door: DoorPlace(128),
            flag: RoomMarkFlag::Set
        })
    );
    assert_eq!(cell::packed_mark(&room_cell.mark, None), None);
}

#[test]
fn the_first_authored_shape_does_not_alias_a_cartridge_mark() {
    let kind = BlockKind::Slope(Slope {
        shape: 32,
        bit5: RoomMarkFlag::Set,
        x_flip: AxisFlip::Reversed,
        y_flip: AxisFlip::Normal,
    });
    assert_eq!(kind.cartridge_bts(), None);
    assert_ne!(BlockKind::new(1, 0x60), kind);
}

#[test]
fn replacing_a_slope_kind_keeps_its_packed_mark() {
    use types::room_cell::{CellKind, Mark, RoomCell, SlopeMark, TerrainGeometry};

    use types::Quarter::{Open, Solid};
    for mark in 0..=u8::MAX {
        let source = Block::new(0x1c05, mark);
        let geometry = TerrainGeometry::Quarters([[Solid, Open], [Open, Solid]]);
        let RoomCell {
            mark: retained_mark,
            look,
            ..
        } = cell::room_cell(
            source,
            Some(Mark::Slope(SlopeMark {
                geometry,
                flag: if mark & 0x20 != 0 {
                    RoomMarkFlag::Set
                } else {
                    RoomMarkFlag::Clear
                },
            })),
        )
        .unwrap();
        let cell = RoomCell {
            kind: CellKind::Solid,
            mark: retained_mark,
            look,
        };
        let BlockKind::Slope(packed) = source.kind else {
            panic!("expected packed slope")
        };
        assert_eq!(cell::word(cell.kind, cell.look), 0x8c05);
        assert_eq!(cell::packed_mark(&cell.mark, Some(packed)), Some(mark));
        assert_eq!(cell::packed_mark(&cell.mark, None), None);
    }
}

#[test]
fn tile_and_slope_encodings_round_trip_named_fields() {
    use AxisFlip::{Normal, Reversed};
    for (x_flip, y_flip, bit5) in [
        (Normal, Reversed, RoomMarkFlag::Clear),
        (Reversed, Normal, RoomMarkFlag::Set),
    ] {
        let tile = Tile {
            number: TileNumber(3),
            x_flip,
            y_flip,
        };
        let bytes = canonical::try_to_bytes(&tile).unwrap();
        assert_eq!(canonical::from_bytes(&bytes), Ok(tile));
        let slope = Slope {
            shape: 400,
            bit5,
            x_flip,
            y_flip,
        };
        let encoded_slope = canonical::try_to_bytes(&slope).unwrap();
        assert_eq!(canonical::from_bytes(&encoded_slope), Ok(slope));
    }
}
