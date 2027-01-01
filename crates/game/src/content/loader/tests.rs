const LAST_INPUT: usize = render::ROW_COLOURS - 1;
const LAST_VISIBLE: usize = render::SEEN_COLOURS - 1;
const DISTINCT: render::Colour = render::Colour::from_channels([1, 2, 3]);
const LAST: render::Colour = render::Colour::from_channels([3, 4, 5]);

const fn input_colour(position: usize) -> render::Colour {
    match position {
        0 => render::Colour::from_channels([2, 3, 4]),
        1 => DISTINCT,
        LAST_INPUT => LAST,
        _ => render::Colour::BLACK,
    }
}

const fn seen_colour(position: usize) -> render::Colour {
    match position {
        0 => DISTINCT,
        LAST_VISIBLE => LAST,
        _ => render::Colour::BLACK,
    }
}

#[test]
fn charge_keeps_one_beam_palette_and_only_its_visible_colours() {
    use super::{SamusPalettes, samus_colours};
    use data::assets::samus::palettes::BeamPalette;
    use render::{RowColours, SeenColours};
    use types::Beam;

    let wave = std::iter::once(Beam::Wave).collect();
    let beam_loadout = [Beam::Wave, Beam::Charge].into_iter().collect();
    let row = RowColours(core::array::from_fn(input_colour));
    let expected = SeenColours(core::array::from_fn(seen_colour));
    for supplied in [wave, beam_loadout] {
        let palettes = SamusPalettes {
            beams: Vec::from([BeamPalette {
                beams: supplied,
                palette: row,
            }]),
            ..SamusPalettes::default()
        };
        let samus = samus_colours(&palettes, &crate::content::fixtures::actors()).unwrap();
        for equipped in [wave, beam_loadout] {
            assert_eq!(samus.beam(&equipped), Some(&expected));
        }
        assert_eq!(samus.beam(&types::Set::default()), None);
    }
}

#[test]
fn charge_cannot_add_a_second_row_for_a_beam_combination() {
    use super::{ContentFault, DuplicateBeamPalette, SamusPalettes, samus_colours};
    use data::assets::samus::palettes::BeamPalette;
    use types::Beam;

    let wave = std::iter::once(Beam::Wave).collect();
    let beam_loadout = [Beam::Wave, Beam::Charge].into_iter().collect();
    let palettes = SamusPalettes {
        beams: [wave, beam_loadout]
            .into_iter()
            .map(|beams| BeamPalette {
                beams,
                palette: data::assets::art::RowColours::BLACK,
            })
            .collect(),
        ..SamusPalettes::default()
    };
    assert_eq!(
        samus_colours(&palettes, &crate::content::fixtures::actors()),
        Err(ContentFault::BeamPalette(DuplicateBeamPalette(wave)))
    );
}

#[test]
fn sparse_beam_rows_keep_their_order_in_the_content_identity() {
    use super::{BeamColours, BeamPalettes};
    use render::{Colour, SeenColours};
    use types::{Beam, Set};

    let tint = Colour::from_channels([1, 2, 3]);
    let rows = [
        BeamColours {
            switched_on: [Beam::Wave, Beam::Ice].into_iter().collect(),
            colours: SeenColours([
                tint, tint, tint, tint, tint, tint, tint, tint, tint, tint, tint, tint, tint, tint,
                tint,
            ]),
        },
        BeamColours {
            switched_on: Set::default(),
            colours: SeenColours::BLACK,
        },
    ];
    let palettes = BeamPalettes::new(&rows).unwrap();
    assert_eq!(
        canonical::try_identity_bytes(&palettes).unwrap(),
        canonical::try_identity_bytes(rows.as_slice()).unwrap(),
    );
}

#[test]
fn packed_slopes_refuse_zero_width_and_indices_past_u16() {
    use super::{ContentFault, packed_slopes};
    use data::level::{Block, BlockKind, Slope};
    use tilemap::{PackedSlope, PackedSlopes};
    use types::room_cell::{RoomMarkFlag, ShapeNumber};
    use types::{Cell, Flip};

    assert_eq!(packed_slopes(&[], 0), Err(ContentFault::Geometry));
    let slope = Slope::packed(1, Flip::Across, RoomMarkFlag::Set);
    let level: Vec<Block> = std::iter::repeat_n(Block::default(), usize::from(u16::MAX))
        .chain(std::iter::once(Block {
            kind: BlockKind::Slope(slope),
            ..Block::default()
        }))
        .collect();
    assert_eq!(
        packed_slopes(&level, 1),
        Ok(PackedSlopes(vec![PackedSlope {
            at: Cell { x: 0, y: u16::MAX },
            shape: ShapeNumber(slope.shape),
            flip: slope.flip(),
            flag: slope.bit5,
        }]))
    );
    let longer = [level.as_slice(), &[Block::default()]].concat();
    assert_eq!(packed_slopes(&longer, 1), Err(ContentFault::Geometry));
}

#[test]
fn checked_room_geometry_keeps_the_content_and_checkpoint_encoding() {
    use super::RoomCells;
    use types::room_cell::{CellKind, Mark, RoomCell};

    #[derive(serde::Serialize)]
    struct SavedRoomCells {
        width: u8,
        cells: Vec<RoomCell>,
    }

    let cell = RoomCell {
        kind: CellKind::Air,
        mark: Mark::Number(0),
        look: types::Look::default(),
    };
    let saved = SavedRoomCells {
        width: 2,
        cells: std::iter::repeat_n(cell, 4).collect(),
    };
    let checked = RoomCells::new(saved.width, saved.cells.clone()).unwrap();
    let checkpoint = canonical::try_to_bytes(&saved).unwrap();
    assert_eq!(canonical::try_to_bytes(&checked).unwrap(), checkpoint);
    assert_eq!(
        canonical::from_bytes::<RoomCells>(&checkpoint).unwrap(),
        checked
    );
    assert_eq!(
        canonical::try_identity_bytes(&saved).unwrap(),
        canonical::try_identity_bytes(&checked).unwrap()
    );
}

#[test]
fn checked_door_exits_keep_the_content_and_checkpoint_encoding() {
    use super::{DoorExit, DoorExits, DoorLeads, DoorPlace};
    use types::DoorwayId;

    let rows = [
        DoorExit {
            key: DoorPlace(2),
            exit: DoorLeads::Nowhere,
        },
        DoorExit {
            key: DoorPlace(1),
            exit: DoorLeads::ToAnotherRoom(DoorwayId(1)),
        },
    ];
    let exits = DoorExits::new(Vec::from(rows.clone())).unwrap();
    let encoded_exits = canonical::try_to_bytes(rows.as_slice()).unwrap();
    assert_eq!(canonical::try_to_bytes(&exits).unwrap(), encoded_exits);
    assert_eq!(
        canonical::from_bytes::<DoorExits>(&encoded_exits).unwrap(),
        exits
    );
    assert_eq!(
        canonical::try_identity_bytes(rows.as_slice()).unwrap(),
        canonical::try_identity_bytes(&exits).unwrap()
    );
}
