use super::{ClockPicture, CountdownPicture, Figures};
use data::assets::actors::BASE_COLOURS;

fn digit(tile: u16) -> data::spritemap::Spritemap {
    use data::spritemap::{Spritemap, SpritemapEntry};
    Spritemap {
        entries: Vec::from([SpritemapEntry {
            attributes: data::spritemap::SpriteAttributes {
                tile,
                ..Default::default()
            },
            ..Default::default()
        }]),
    }
}

fn pieces(count: usize) -> data::spritemap::Spritemap {
    data::spritemap::Spritemap {
        entries: Vec::from_iter(core::iter::repeat_n(
            data::spritemap::SpritemapEntry::default(),
            count,
        )),
    }
}

fn numbered_figures() -> Figures {
    Figures {
        frame: digit(11),
        digits: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9].map(digit),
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
    direct.install(None, super::PassagePublication::Publishes);
    direct.prepare(&figures, picture(58)).unwrap();
    assert_ne!(direct.prepared, direct.published);
    let saved = canonical::try_to_bytes(&direct).unwrap();
    let mut restored: ClockPicture = canonical::from_bytes(&saved).unwrap();
    direct.install(None, super::PassagePublication::Publishes);
    restored.install(None, super::PassagePublication::Publishes);
    assert_eq!(restored, direct);
    assert_eq!(restored.prepared, restored.published);
    restored
        .prepare(&figures, CountdownPicture::Absent)
        .unwrap();
    assert_eq!(restored.prepared, Vec::<super::ClockPiece>::new());
    assert_ne!(restored.published, Vec::<super::ClockPiece>::new());
    restored.install(None, super::PassagePublication::Publishes);
    assert_eq!(restored.published, Vec::<super::ClockPiece>::new());
}

fn signed_figures() -> Figures {
    use data::spritemap::{SpriteAttributes, SpriteSize, Spritemap, SpritemapEntry};
    Figures {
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
    }
}

#[test]
fn the_clock_encodes_signed_offsets_with_the_room_common_set() {
    let figures = signed_figures();
    let draw = |sets: &render::OwnerSets| {
        ClockPicture::draw(&figures, zero(), sets, super::Rules::REFERENCE)
            .unwrap()
            .unwrap()
    };
    let ordinary = draw(&BASE_COLOURS);
    let [piece]: [super::ClockPiece; 1] = ordinary.try_into().unwrap();
    assert_eq!(
        piece.place,
        render::sprite::SpriteDecodedPlace::Point(types::Pair { x: 127, y: 47 })
    );
    assert_eq!(piece.look.size, render::sprite::SpriteSize::Large);
    assert_eq!(piece.look.picture.get(), 1);
    assert_eq!(piece.look.colour_row, BASE_COLOURS.common);
    let room_colours = render::OwnerSets {
        common: render::SpriteSet::of::<3>(),
        ..BASE_COLOURS
    };
    let changed = draw(&room_colours);
    assert_eq!(
        changed.first().map(|recoloured| recoloured.look.colour_row),
        Some(room_colours.common)
    );
}

pub(in crate::production::played) fn sample(tile: u16) -> Vec<super::ClockPiece> {
    let figures = Figures {
        frame: digit(tile),
        digits: Default::default(),
    };
    ClockPicture::draw(&figures, zero(), &BASE_COLOURS, super::Rules::REFERENCE)
        .unwrap()
        .unwrap()
}

fn zero() -> CountdownPicture {
    CountdownPicture::Shown {
        place: hud::PicturePlace::new(types::Pair { x: 128, y: 48 }).unwrap(),
        time: hud::TimeLeft::new(0, 0, 0).unwrap(),
    }
}

#[test]
fn only_a_kept_clock_skips_art_checks_and_refusals_preserve_both_pictures() {
    let art = Figures {
        frame: pieces(1),
        digits: [1, 1, 1, 1, 1, 1, 1, 1, 1, 65_536].map(pieces),
    };
    let mut clock = ClockPicture {
        prepared: sample(1),
        published: sample(2),
    };
    let before = clock.clone();
    assert_eq!(
        clock.prepare(&art, CountdownPicture::Absent),
        Err(super::Fault::Hud)
    );
    assert_eq!(clock, before);
    clock.prepare(&art, CountdownPicture::Kept).unwrap();
    assert_eq!(clock, before);
    clock.install(None, super::PassagePublication::Publishes);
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

#[test]
fn the_clock_publishes_only_destinations_in_its_fixed_prefix() {
    let figures = numbered_figures();
    let draw = |start| {
        let contribution = zero()
            .sprite_contribution(
                || super::countdown_art(&figures),
                super::SpriteFrameInputs {
                    rules: super::Rules::REFERENCE,
                    sets: &BASE_COLOURS,
                },
                super::SlotsUsed::restore(super::Rules::REFERENCE, start).unwrap(),
            )
            .unwrap();
        super::planned_clock(contribution).unwrap().unwrap()
    };
    let direct = draw(0);
    let shifted = draw(1);
    let (gap, tail) = shifted.split_first().unwrap();
    assert_eq!(gap.place, render::sprite::SpriteDecodedPlace::Parked);
    assert_eq!(tail, direct.split_last().unwrap().1);
}
