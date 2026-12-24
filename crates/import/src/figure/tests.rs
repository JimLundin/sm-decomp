use super::{
    BODY_SHOT, ContactBoxOffsets, ContactFamily, FigureContactReactions, FigureShotReaction,
    FigureTouchReaction, PLACED_SHOT, PLACED_TOUCH, PUFF, PUFF_SHOT, PUFF_TOUCH, Place, Reader,
    Why,
};
use crate::rom::Lorom;

const AT: Place = Place::new(0x80, 0x8000);

fn boxes(family: &mut ContactFamily, rows: &[[u16; 6]]) -> Result<Vec<[i16; 4]>, Why> {
    let count = u16::try_from(rows.len()).unwrap();
    let bytes: Vec<u8> = std::iter::once(count)
        .chain(rows.iter().flatten().copied())
        .flat_map(u16::to_le_bytes)
        .collect();
    let read = Reader::new(Lorom::new(&bytes), "constructed contacts");
    family
        .boxes(read, AT)
        .map(|boxes| boxes.into_iter().map(Into::into).collect())
        .map_err(|error| error.why)
}

const LEFT: [u16; 6] = [1, 1, 3, 3, PUFF_TOUCH, PUFF_SHOT];
const RIGHT: [u16; 6] = [
    (-3_i16).cast_unsigned(),
    1,
    u16::MAX,
    3,
    PUFF_TOUCH,
    PUFF_SHOT,
];
const POINT: [u16; 6] = [0, 0, 0, 0, PUFF_TOUCH, PUFF_SHOT];

#[test]
fn ordered_boxes_and_point_contacts_share_only_their_family_reactions() {
    let mut family = ContactFamily::default();
    assert_eq!(boxes(&mut family, &[]), Ok(vec![]));
    assert_eq!(family.reactions, None);
    assert_eq!(
        boxes(&mut family, &[LEFT, POINT]),
        Ok(vec![[1, 1, 3, 3], [0; 4]])
    );
    assert_eq!(boxes(&mut family, &[RIGHT]), Ok(vec![[-3, 1, -1, 3]]));
    assert_eq!(boxes(&mut family, &[]), Ok(vec![]));
    assert_eq!(
        family.reactions,
        Some(FigureContactReactions {
            touch: FigureTouchReaction(PUFF),
            shot: FigureShotReaction(PUFF),
        })
    );

    let placed = [0, 0, 0, 0, PLACED_TOUCH, PUFF_SHOT];
    let mut other = ContactFamily::default();
    assert_eq!(boxes(&mut other, &[placed]), Ok(vec![[0; 4]]));
    assert_ne!(other.reactions, family.reactions);
    assert_eq!(boxes(&mut family, &[placed]), Err(Why::Layout));
    let changed_shot = [0, 0, 0, 0, PUFF_TOUCH, BODY_SHOT];
    assert_eq!(boxes(&mut family, &[changed_shot]), Err(Why::Layout));
}

#[test]
fn each_contact_requires_known_reactions_and_ordered_bounds() {
    for index in [4, 5] {
        let mut row = POINT;
        row[index] = 0;
        assert_eq!(
            boxes(&mut ContactFamily::default(), &[row]),
            Err(Why::Unknown)
        );
    }
    for index in [0, 1] {
        let mut row = POINT;
        row[index] = 1;
        assert_eq!(
            boxes(&mut ContactFamily::default(), &[row]),
            Err(Why::Range)
        );
    }
}

#[test]
fn a_contact_list_cannot_finish_in_the_next_bank() {
    let mut bytes = vec![0; 0x1_0000];
    let row = [1, 0, 0, 0, 0, PLACED_TOUCH, PLACED_SHOT];
    let data: Vec<u8> = row.into_iter().flat_map(u16::to_le_bytes).collect();
    crate::rom::write_test_bytes(&mut bytes, 0x7ff4, &data);
    let read = Reader::new(Lorom::new(&bytes), "contact overflow");
    assert_eq!(
        ContactFamily::default().boxes(read, Place::new(0x80, 0xfff4)),
        Err(read.refused(Why::Outside))
    );
}

#[test]
fn invisible_parts_keep_their_point_and_recoloured_art_requires_a_blank_row() {
    let mut bytes = vec![0; 64];
    let part = [1_u16, 0, 0, 0x8010, 0x8020];
    let contact = [1_u16, 0, 0, 0, 0, PLACED_TOUCH, PLACED_SHOT];
    bytes[..10].copy_from_slice(
        &part
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<u8>>(),
    );
    bytes[32..46].copy_from_slice(
        &contact
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<u8>>(),
    );
    let read = Reader::new(Lorom::new(&bytes), "placed");
    let (_, art) = ContactFamily::default().part(read, AT, 0).unwrap();
    assert_eq!(art.pieces().len(), 0);
    assert_eq!(
        art.contact_boxes(),
        &[ContactBoxOffsets::try_from([0; 4]).unwrap()]
    );

    bytes[16..23].copy_from_slice(&[1, 0, 255, 1, 255, 1, 2]);
    let nonzero = Reader::new(Lorom::new(&bytes), "nonzero colour");
    let authored = nonzero
        .spritemap(Place::new(0x80, 0x8010))
        .unwrap()
        .figure()
        .unwrap();
    assert_eq!(authored.pieces()[0].look.colour_row.get(), 1);
    assert_eq!(
        ContactFamily::default().part(nonzero, AT, 0),
        Err(nonzero.refused(Why::Layout))
    );
    bytes[8..10].copy_from_slice(&0x7fff_u16.to_le_bytes());
    let unmapped = Reader::new(Lorom::new(&bytes), "unmapped");
    assert_eq!(
        ContactFamily::default().part(unmapped, AT, 0),
        Err(unmapped.refused(Why::Unknown))
    );
}
