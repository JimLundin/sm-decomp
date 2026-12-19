#[test]
fn charge_keeps_one_beam_palette_and_only_its_visible_colours() {
    use super::{Actors, SamusPalettes, her_colours};
    use data::assets::samus::palettes::BeamPalette;
    use render::{Colour, RowColours, SeenColours};
    use types::Beam;

    let mut switched_on = types::Set::default();
    switched_on[Beam::Wave] = true;
    let distinct = Colour::from_channels([1, 2, 3]);
    let mut row = RowColours([Colour::BLACK; render::ROW_COLOURS]);
    row.0[0] = Colour::from_channels([2, 3, 4]);
    row.0[1] = distinct;
    row.0[render::ROW_COLOURS - 1] = Colour::from_channels([3, 4, 5]);
    let mut expected = SeenColours::BLACK;
    expected.0[0] = distinct;
    expected.0[render::SEEN_COLOURS - 1] = Colour::from_channels([3, 4, 5]);
    for supplied in [false, true] {
        switched_on[Beam::Charge] = supplied;
        let palettes = SamusPalettes {
            beams: vec![BeamPalette {
                beams: switched_on,
                palette: row,
            }],
            ..SamusPalettes::default()
        };
        let her = her_colours(&palettes, &Actors::default());
        for equipped in [false, true] {
            switched_on[Beam::Charge] = equipped;
            assert_eq!(her.beam(&switched_on), Some(&expected));
        }
        assert_eq!(her.beams.len(), 1);
        assert_eq!(her.beam(&types::Set::default()), None);
    }
}
