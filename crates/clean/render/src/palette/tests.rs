use super::{Colour, ColourOwner, OwnerSets, PALETTE_SLOTS, Palette, SpriteSet};

#[test]
fn beam_fills_only_the_visible_colours_of_its_sprite_row() {
    let sets = OwnerSets {
        beam: SpriteSet::new(6).unwrap(),
        suit: SpriteSet::new(1).unwrap(),
        flashing: SpriteSet::new(2).unwrap(),
        common: SpriteSet::new(3).unwrap(),
        actors_by_number: Vec::new(),
    };
    let old = Colour::new(31).unwrap();
    let colours: [Colour; 15] = core::array::from_fn(indexed_colour);
    let mut palette = Palette([old; PALETTE_SLOTS]);
    let mut expected = palette.clone();
    let Palette(expected_colours) = &mut expected;
    expected_colours
        .get_mut(225..240)
        .expect("the beam's slots")
        .copy_from_slice(&colours);

    palette.lay(&sets, ColourOwner::Beam, &colours).unwrap();

    assert_eq!(palette, expected);
}

#[test]
fn the_three_channels_fill_exactly_the_admitted_colours() {
    assert_eq!(Colour::new(0), Some(Colour::BLACK));
    for bits in 0..=32767 {
        let colour = Colour::new(bits).unwrap();
        assert_eq!(Colour::from_channels(colour.channels()).bits(), bits);
    }
    assert_eq!(Colour::new(32768), None, "Colour::new(32768) must be None");
    assert_eq!(Colour::from_channels([u16::MAX; 3]).bits(), 32767);
}

fn indexed_colour(index: usize) -> Colour {
    Colour::new(u16::try_from(index).unwrap()).unwrap()
}

#[test]
fn sprite_sets_check_the_three_bit_range() {
    for value in u8::MIN..=u8::MAX {
        assert_eq!(
            SpriteSet::new(value).map(SpriteSet::get),
            if value < 8 { Some(value) } else { None }
        );
    }
}
