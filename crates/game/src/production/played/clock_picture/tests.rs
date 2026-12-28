use super::{ClockPicture, CountdownPicture, Figures};

fn numbered_figures() -> Figures {
    use data::spritemap::{Spritemap, SpritemapEntry};
    let digit = |tile| Spritemap {
        entries: Vec::from([SpritemapEntry {
            attributes: data::spritemap::SpriteAttributes {
                tile,
                ..Default::default()
            },
            ..Default::default()
        }]),
    };
    Figures {
        frame: digit(11),
        digits: core::array::from_fn(|i| digit(u16::try_from(i).unwrap())),
    }
}

#[test]
fn a_saved_ready_picture_publishes_without_drawing_it_again() {
    use hud::TimeLeft;
    use types::Pair;

    let figures = numbered_figures();
    let picture = |seconds| CountdownPicture::Shown {
        place: hud::PicturePlace::new(Pair { x: 128, y: 48 }).unwrap(),
        time: TimeLeft::new(0, seconds, 0).unwrap(),
    };
    let mut direct = ClockPicture::default();
    direct.prepare(&figures, picture(59)).unwrap();
    direct.publish();
    direct.prepare(&figures, picture(58)).unwrap();
    assert_ne!(direct.prepared, direct.published);
    let saved = canonical::try_to_bytes(&direct).unwrap();
    let mut restored: ClockPicture = canonical::from_bytes(&saved).unwrap();
    direct.publish();
    restored.publish();
    assert_eq!(restored, direct);
    assert_eq!(restored.prepared, restored.published);
    restored
        .prepare(&figures, CountdownPicture::Absent)
        .unwrap();
    assert_eq!(restored.prepared, Vec::<[u8; 5]>::new());
    assert_ne!(restored.published, Vec::<[u8; 5]>::new());
    restored.publish();
    assert_eq!(restored.published, Vec::<[u8; 5]>::new());
}

#[test]
fn the_clock_encodes_signed_offsets_and_replaces_the_colour_row() {
    use data::spritemap::{SpriteAttributes, SpriteSize, Spritemap, SpritemapEntry};
    let figures = Figures {
        frame: Spritemap {
            entries: Vec::from([SpritemapEntry {
                x: 511,
                y: 255,
                size: SpriteSize::Large,
                attributes: SpriteAttributes {
                    tile: 1025,
                    palette: 7,
                    priority: 7,
                    flip: types::Flip::Both,
                },
            }]),
        },
        digits: Default::default(),
    };
    let mut clock = ClockPicture::default();
    clock.prepare(&figures, zero()).unwrap();
    assert_eq!(clock.prepared, [[127, 47, 1, 0xfa, 2]]);
    assert_eq!(clock.published, Vec::<[u8; 5]>::new());
}

fn zero() -> CountdownPicture {
    CountdownPicture::Shown {
        place: hud::PicturePlace::new(types::Pair { x: 128, y: 48 }).unwrap(),
        time: hud::TimeLeft::new(0, 0, 0).unwrap(),
    }
}

#[test]
fn only_a_kept_clock_skips_art_checks_and_refusals_preserve_both_pictures() {
    use data::spritemap::{Spritemap, SpritemapEntry};
    let pieces = |n| Spritemap {
        entries: Vec::from_iter(core::iter::repeat_n(SpritemapEntry::default(), n)),
    };
    let art = Figures {
        frame: pieces(1),
        digits: core::array::from_fn(|digit| pieces(if digit == 9 { 65_536 } else { 1 })),
    };
    let mut clock = ClockPicture {
        prepared: Vec::from([[1; 5]]),
        published: Vec::from([[2; 5]]),
    };
    let before = clock.clone();
    assert_eq!(
        clock.prepare(&art, CountdownPicture::Absent),
        Err(super::Fault::Hud)
    );
    assert_eq!(clock, before);
    clock.prepare(&art, CountdownPicture::Kept).unwrap();
    assert_eq!(clock, before);
    clock.publish();
    assert_eq!(clock.published, before.prepared);

    let framed = Figures {
        frame: pieces(65_530),
        digits: std::array::repeat(pieces(1)),
    };
    let mut restored_clock = before.clone();
    assert_eq!(
        restored_clock.prepare(&framed, zero()),
        Err(super::Fault::Hud)
    );
    assert_eq!(restored_clock, before);
}
