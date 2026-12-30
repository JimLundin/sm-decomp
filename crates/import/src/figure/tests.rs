use std::slice::from_ref;

use super::{
    BODY_SHOT, ContactBoxOffsets, ContactFamily, FigureContactReactions, FigureShotReaction,
    FigureTouchReaction, PLACED_SHOT, PLACED_TOUCH, PUFF, PUFF_SHOT, PUFF_TOUCH, Reader,
    RomAddress, Why,
};
use crate::rom::{Lorom, TestPatch, blank_image, patched_image};

const AT: RomAddress = RomAddress::new(0x80, 0x8000);

struct ContactRow {
    left: u16,
    top: u16,
    right: u16,
    bottom: u16,
    touch: u16,
    shot: u16,
}

impl ContactRow {
    const fn words(&self) -> [u16; 6] {
        [
            self.left,
            self.top,
            self.right,
            self.bottom,
            self.touch,
            self.shot,
        ]
    }
}

fn boxes(family: &mut ContactFamily, rows: &[ContactRow]) -> Result<Vec<[i16; 4]>, Why> {
    let count = u16::try_from(rows.len()).unwrap();
    let bytes: Vec<u8> = std::iter::once(count)
        .chain(rows.iter().flat_map(ContactRow::words))
        .flat_map(u16::to_le_bytes)
        .collect();
    let read = Reader::new(Lorom::new(&bytes), "constructed contacts");
    family
        .boxes(read, AT)
        .map(|boxes| boxes.into_iter().map(Into::into).collect())
        .map_err(|error| error.why)
}

const LEFT: ContactRow = ContactRow {
    left: 1,
    top: 1,
    right: 3,
    bottom: 3,
    touch: PUFF_TOUCH,
    shot: PUFF_SHOT,
};
const RIGHT: ContactRow = ContactRow {
    left: (-3_i16).cast_unsigned(),
    top: 1,
    right: u16::MAX,
    bottom: 3,
    touch: PUFF_TOUCH,
    shot: PUFF_SHOT,
};
const POINT: ContactRow = ContactRow {
    left: 0,
    top: 0,
    right: 0,
    bottom: 0,
    touch: PUFF_TOUCH,
    shot: PUFF_SHOT,
};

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

    let placed = ContactRow {
        touch: PLACED_TOUCH,
        ..POINT
    };
    let mut other = ContactFamily::default();
    assert_eq!(boxes(&mut other, from_ref(&placed)), Ok(vec![[0; 4]]));
    assert_ne!(other.reactions, family.reactions);
    assert_eq!(boxes(&mut family, from_ref(&placed)), Err(Why::Layout));
    let changed_shot = ContactRow {
        shot: BODY_SHOT,
        ..POINT
    };
    assert_eq!(boxes(&mut family, &[changed_shot]), Err(Why::Layout));
}

#[test]
fn each_contact_requires_known_reactions_and_ordered_bounds() {
    let unknown = 0;
    for row in [
        ContactRow {
            touch: unknown,
            ..POINT
        },
        ContactRow {
            shot: unknown,
            ..POINT
        },
    ] {
        assert_eq!(
            boxes(&mut ContactFamily::default(), &[row]),
            Err(Why::Unknown)
        );
    }
    let inverted = 1;
    for row in [
        ContactRow {
            left: inverted,
            ..POINT
        },
        ContactRow {
            top: inverted,
            ..POINT
        },
    ] {
        assert_eq!(
            boxes(&mut ContactFamily::default(), &[row]),
            Err(Why::Range)
        );
    }
}

#[test]
fn a_contact_list_cannot_finish_in_the_next_bank() {
    let row = [1, 0, 0, 0, 0, PLACED_TOUCH, PLACED_SHOT];
    let bytes = blank_image(
        0x1_0000,
        &[TestPatch::words(RomAddress::new(0x80, 0xfff4), &row)],
    );
    let read = Reader::new(Lorom::new(&bytes), "contact overflow");
    assert_eq!(
        ContactFamily::default().boxes(read, RomAddress::new(0x80, 0xfff4)),
        Err(read.refused(Why::Outside))
    );
}

#[test]
fn invisible_parts_keep_their_point_and_recoloured_art_requires_a_blank_row() {
    let part = [1_u16, 0, 0, 0x8010, 0x8020];
    let contact = [1_u16, 0, 0, 0, 0, PLACED_TOUCH, PLACED_SHOT];
    let bytes = blank_image(
        64,
        &[
            TestPatch::words(RomAddress::new(0x80, 0x8000), &part),
            TestPatch::words(RomAddress::new(0x80, 0x8020), &contact),
        ],
    );
    let read = Reader::new(Lorom::new(&bytes), "placed");
    let art = ContactFamily::default().part(read, AT, 0).unwrap().figure;
    assert_eq!(art.pieces().len(), 0);
    assert_eq!(
        art.contact_boxes(),
        &[ContactBoxOffsets::try_from([0; 4]).unwrap()]
    );
    check_recoloured_art(&bytes);
}

fn check_recoloured_art(bytes: &[u8]) {
    let coloured = patched_image(bytes, &[TestPatch::bytes(16, &[1, 0, 255, 1, 255, 1, 2])]);
    let nonzero = Reader::new(Lorom::new(&coloured), "nonzero colour");
    let authored = nonzero
        .spritemap(RomAddress::new(0x80, 0x8010))
        .unwrap()
        .figure()
        .unwrap();
    assert_eq!(
        authored
            .pieces()
            .first()
            .map(|piece| piece.look.colour_row.get()),
        Some(1)
    );
    assert_eq!(
        ContactFamily::default().part(nonzero, AT, 0),
        Err(nonzero.refused(Why::Layout))
    );
    let outside = patched_image(&coloured, &[TestPatch::bytes(8, &0x7fff_u16.to_le_bytes())]);
    let unmapped = Reader::new(Lorom::new(&outside), "unmapped");
    assert_eq!(
        ContactFamily::default().part(unmapped, AT, 0),
        Err(unmapped.refused(Why::Unknown))
    );
}
