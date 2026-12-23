use super::{Area, BlockKind, Inside, Mark, OtherMetAs, Reactions, Tables, past_table};

#[test]
fn a_cell_past_its_tables_is_refused_by_its_kind() {
    assert!(past_table(0x3, 0x50));
    assert!(!past_table(0x3, 0x46));
    assert!(past_table(0xb, 0x1a));
    assert!(!past_table(0x3, 0x1a));
    assert!(past_table(0xc, 0x88));
    assert!(!past_table(0x4, 0x88));
    assert!(past_table(0xf, 0x10));
    assert!(!past_table(0x8, 0x50));
}

#[test]
fn special_blast_fallback_is_for_blocks_and_keeps_named_marks() {
    let mut special = [None; 256];
    special[0x83] = Some(Mark::Scroll);
    let mut bombed = [OtherMetAs::NoFamily; 256];
    bombed[0x82..=0x83].fill(OtherMetAs::Crumble);
    let reactions = Reactions::new(
        Vec::new(),
        Tables {
            special: vec![special],
            special_bombed: vec![bombed],
            ..Tables::default()
        },
    );

    for (kind, bts, area, expected) in [
        (0xb, 0x82, Area::Crateria, Mark::Other(OtherMetAs::Crumble)),
        (0xb, 0x83, Area::Crateria, Mark::Scroll),
        (0x3, 0x82, Area::Crateria, Mark::Other(OtherMetAs::NoFamily)),
        (0xb, 0x82, Area::Brinstar, Mark::Other(OtherMetAs::NoFamily)),
    ] {
        assert_eq!(
            reactions.mark(BlockKind::new(kind, bts), area),
            Ok(Some(expected))
        );
    }
}

#[test]
fn inside_places_are_for_special_air_with_an_area_mark() {
    let mut inside = [Inside::HoldsNoPlace; 256];
    inside[0x02] = Inside::HoldsPlace;
    inside[0x82] = Inside::HoldsPlace;
    let reactions = Reactions::new(
        Vec::new(),
        Tables {
            inside: vec![inside],
            ..Tables::default()
        },
    );

    for (word, bts, area, expected) in [
        (0x3000, 0x82, Area::Crateria, Inside::HoldsPlace),
        (0x3000, 0x02, Area::Crateria, Inside::HoldsNoPlace),
        (0x3000, 0x82, Area::Brinstar, Inside::HoldsNoPlace),
        (0xb000, 0x82, Area::Crateria, Inside::HoldsNoPlace),
    ] {
        let block = crate::level::Block::new(word, bts);
        let loaded = reactions.room_cell(block, area, None).unwrap();
        let types::room_cell::Mark::Reacting(mark) = loaded.mark else {
            panic!("a special cell has a reacting mark");
        };
        assert_eq!(mark.inside, expected);
    }
}
