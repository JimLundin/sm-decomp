use super::{CountdownPicture, Figures, NmiBatch, TimerSprite, draw};
use data::spritemap::{SpriteAttributes, Spritemap, SpritemapEntry};
use render::budget::{Cursor, Rules, TableSize};

fn piece(word: u16) -> SpritemapEntry {
    SpritemapEntry {
        attributes: SpriteAttributes::from_word(word),
        ..SpritemapEntry::default()
    }
}

fn figures(border: usize) -> Figures {
    Figures {
        frame: Spritemap {
            entries: std::iter::repeat_n(piece(0x6101), border).collect(),
        },
        digits: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9].map(|digit| Spritemap {
            entries: Vec::from([piece(digit)]),
        }),
    }
}

#[test]
fn the_carried_timer_keeps_only_admitted_pieces_in_draw_order() {
    let picture = CountdownPicture::Shown {
        place: hud::PicturePlace::new(types::Pair { x: 128, y: 48 }).unwrap(),
        time: hud::TimeLeft::new(1, 23, 45).unwrap(),
    };
    for (slots, border, digits) in [(16, 9, 6), (16, 10, 6), (16, 11, 5), (128, 11, 6)] {
        let rules = Rules {
            slots: TableSize::new(slots).unwrap(),
        };
        let mut batch = NmiBatch {
            sprites: Cursor::start(rules),
            ..NmiBatch::default()
        };
        let mut cursor = batch.sprites;
        let mut table = crate::exact::sprites::table::admit(rules, &batch.oam).unwrap();
        let carried = draw(
            &mut batch,
            &mut table,
            &mut cursor,
            &figures(border),
            picture,
        )
        .unwrap();
        let expected = std::iter::repeat_n(TimerSprite(0x6b01), border)
            .chain((0x0a00..=0x0a05).take(digits).map(TimerSprite))
            .collect::<Vec<_>>();
        assert_eq!(carried, expected);
        assert_eq!(usize::from(batch.sprites.used.count()), expected.len());
        let written = batch
            .oam
            .low
            .iter()
            .take(expected.len())
            .map(|entry| TimerSprite(u16::from_le_bytes([entry.tile, entry.attributes])))
            .collect::<Vec<_>>();
        assert_eq!(written, expected);
    }
}
