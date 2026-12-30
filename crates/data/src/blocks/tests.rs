use super::{
    Area, Array, BlockKind, Inside, Mark, OtherMetAs, Reactions, Refused, Tables, is_past_table,
};

#[derive(Clone, Copy)]
struct TableCase {
    kind: u8,
    bts: u8,
    expected: Result<Option<Mark>, Refused>,
}

const fn refused(kind: u8, bts: u8) -> TableCase {
    TableCase {
        kind,
        bts,
        expected: Err(Refused::PastTable { kind, bts }),
    }
}

const fn admitted(kind: u8, bts: u8, mark: Option<Mark>) -> TableCase {
    TableCase {
        kind,
        bts,
        expected: Ok(mark),
    }
}

#[test]
fn a_cell_past_its_tables_is_refused_by_its_kind() {
    let reactions = Reactions::default();
    let no_family = Some(Mark::Other(OtherMetAs::NoFamily));
    let cases = [
        refused(0x3, 0x50),
        admitted(0x3, 0x46, no_family),
        refused(0xb, 0x1a),
        admitted(0x3, 0x1a, no_family),
        refused(0xc, 0x88),
        admitted(0x4, 0x88, Some(Mark::Inert)),
        refused(0xf, 0x10),
        admitted(0x8, 0x50, None),
    ];

    for TableCase {
        kind,
        bts,
        expected,
    } in cases
    {
        assert_eq!(
            is_past_table(kind, bts),
            expected.is_err(),
            "table limit for kind {kind:x}, bts {bts:02x}",
        );
    }
    for TableCase {
        kind,
        bts,
        expected,
    } in cases
    {
        assert_eq!(
            reactions.mark(BlockKind::new(kind, bts), Area::Crateria),
            expected,
            "mark for kind {kind:x}, bts {bts:02x}",
        );
    }
}

#[test]
fn special_blast_fallback_is_for_blocks_and_keeps_named_marks() {
    const fn named_mark(bts: usize) -> Option<Mark> {
        match bts {
            0x83 => Some(Mark::Scroll),
            _ => None,
        }
    }
    const fn blast_fallback(bts: usize) -> OtherMetAs {
        match bts {
            0x82 | 0x83 => OtherMetAs::Crumble,
            _ => OtherMetAs::NoFamily,
        }
    }
    let reactions = Reactions::new(
        Vec::new(),
        Tables {
            special: Vec::from([Array(std::array::from_fn(named_mark))]),
            special_bombed: Vec::from([Array(std::array::from_fn(blast_fallback))]),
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
            Ok(Some(expected)),
            "kind {kind:x}, bts {bts:02x}, area {area:?}",
        );
    }
}

#[test]
fn inside_places_are_for_special_air_with_an_area_mark() {
    use types::room_cell::{self, MarkMeaning, ReactingMark};

    const fn inside_place(bts: usize) -> Inside {
        match bts {
            0x02 | 0x82 => Inside::HoldsPlace,
            _ => Inside::HoldsNoPlace,
        }
    }
    let reactions = Reactions::new(
        Vec::new(),
        Tables {
            inside: Vec::from([Array(std::array::from_fn(inside_place))]),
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
        assert_eq!(
            loaded.mark,
            room_cell::Mark::Reacting(ReactingMark {
                number: bts,
                means: MarkMeaning::Other(room_cell::OtherMetAs::NoFamily),
                inside: expected,
            }),
            "word {word:04x}, bts {bts:02x}, area {area:?}",
        );
    }
}
