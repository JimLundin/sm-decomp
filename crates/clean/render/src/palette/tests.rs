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
    let colours: [Colour; 15] =
        core::array::from_fn(|i| Colour::new(u16::try_from(i).unwrap()).unwrap());
    let mut palette = palette_of(core::iter::repeat_n(old, PALETTE_SLOTS).collect());
    let expected = palette_of(
        core::iter::repeat_n(old, 225)
            .chain(colours)
            .chain(core::iter::repeat_n(old, PALETTE_SLOTS - 240))
            .collect(),
    );

    palette.lay(&sets, ColourOwner::Beam, &colours).unwrap();

    assert_eq!(palette, expected);
}

fn palette_of(slots: Vec<Colour>) -> Palette {
    Palette(slots.try_into().expect("a whole palette"))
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
