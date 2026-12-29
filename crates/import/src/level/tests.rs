use super::{
    Layer2Block, Lorom, Refused, RomAddress, SCROLL_TABLE_BYTES, Screens, ScrollArea, Why, decode,
    scroll_areas,
};
use crate::rom::{TestPatch, blank_image};
use data::level::{BlockKind, Bts, Tile};

fn level(blocks: u16, word: u16, bts: u8, layer2: Option<u16>) -> Vec<u8> {
    let count = usize::from(blocks);
    blocks
        .wrapping_mul(2)
        .to_le_bytes()
        .into_iter()
        .chain(std::iter::repeat_n(word, count).flat_map(u16::to_le_bytes))
        .chain(std::iter::repeat_n(bts, count))
        .chain(
            layer2
                .into_iter()
                .flat_map(|layer| std::iter::repeat_n(layer, count))
                .flat_map(u16::to_le_bytes),
        )
        .collect()
}

#[test]
fn the_length_says_whether_layer_2_is_there() {
    let without = decode(&level(3, 0x8123, 0, None)).unwrap();
    assert_eq!(without.layer1.len(), 3);
    let foreground_kind = BlockKind::Solid(Bts(0));
    assert_eq!(
        without
            .layer1
            .iter()
            .position(|block| block.kind != foreground_kind),
        None,
        "foreground block kinds differ from the authored sequence"
    );
    assert_eq!(without.layer2, None);

    let with = decode(&level(3, 0x8123, 0, Some(0x7c45))).unwrap();
    let layer2 = with.layer2.unwrap();
    assert_eq!(layer2.len(), 3);
    let background_block = Layer2Block {
        tile: Tile::from_word(0x0c45),
        unread: 7,
    };
    assert_eq!(
        layer2.iter().position(|&block| block != background_block),
        None,
        "background blocks differ from the authored sequence"
    );
}

#[test]
fn level_data_of_another_length_is_an_error() {
    assert_eq!(decode(&[4]), Err(Refused::new("level size", Why::Layout)));
    assert_eq!(
        decode(&[3, 0, 0, 0, 0]),
        Err(Refused::new("level size", Why::Range))
    );
    let mut long = level(2, 0, 0, None);
    long.push(0);
    assert_eq!(
        decode(&long),
        Err(Refused::new("level blocks", Why::Layout))
    );
    assert_eq!(
        decode(&[4, 0, 0, 0]),
        Err(Refused::new("level blocks", Why::Layout))
    );
}

#[test]
fn scroll_tables_give_an_area_a_screen() {
    let image = blank_image(0x8000, &[TestPatch::bytes(0x10, &[0, 1, 2, 2, 1, 0, 0x1f])]);
    let size = Screens {
        width: 3,
        height: 2,
    };
    let table = scroll_areas(Lorom::new(&image), RomAddress::new(0x80, 0x8010), size).unwrap();
    let (screens, run) = table.split_at_checked(6).unwrap();
    assert_eq!(
        screens,
        [
            ScrollArea::Red,
            ScrollArea::Blue,
            ScrollArea::Green,
            ScrollArea::Green,
            ScrollArea::Blue,
            ScrollArea::Red
        ]
    );
    assert_eq!(table.len(), SCROLL_TABLE_BYTES);
    assert_eq!(run.first(), Some(&ScrollArea::Unknown(0x1f)));
    assert_eq!(
        run.iter().skip(1).position(|&area| area != ScrollArea::Red),
        None
    );
}

#[test]
fn a_pointer_below_8000_generates_the_areas() {
    let image = blank_image(0x8000, &[]);
    let rom = Lorom::new(&image);
    let size = Screens {
        width: 2,
        height: 2,
    };
    let generated = |offset| scroll_areas(rom, RomAddress::new(0x8f, offset), size);
    let green = ScrollArea::Green;
    let blue = ScrollArea::Blue;
    assert_eq!(generated(0), Ok(Vec::from([green, green, blue, blue])));
    assert_eq!(generated(1), Ok(vec![green; 4]));
    let unknown = ScrollArea::Unknown(3);
    assert_eq!(
        generated(2),
        Ok(Vec::from([green, green, unknown, unknown]))
    );
}
