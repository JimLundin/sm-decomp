#[test]
fn charge_keeps_one_beam_palette_and_only_its_visible_colours() {
    use super::{Actors, SamusPalettes, her_colours};
    use data::assets::samus::palettes::BeamPalette;
    use render::{Colour, RowColours, SeenColours};
    use types::Beam;

    let wave = std::iter::once(Beam::Wave).collect();
    let wave_and_charge = [Beam::Wave, Beam::Charge].into_iter().collect();
    let distinct = Colour::from_channels([1, 2, 3]);
    let mut row = RowColours([Colour::BLACK; render::ROW_COLOURS]);
    row.0[0] = Colour::from_channels([2, 3, 4]);
    row.0[1] = distinct;
    row.0[render::ROW_COLOURS - 1] = Colour::from_channels([3, 4, 5]);
    let mut expected = SeenColours::BLACK;
    expected.0[0] = distinct;
    expected.0[render::SEEN_COLOURS - 1] = Colour::from_channels([3, 4, 5]);
    for supplied in [wave, wave_and_charge] {
        let palettes = SamusPalettes {
            beams: vec![BeamPalette {
                beams: supplied,
                palette: row,
            }],
            ..SamusPalettes::default()
        };
        let her = her_colours(&palettes, &Actors::default()).unwrap();
        for equipped in [wave, wave_and_charge] {
            assert_eq!(her.beam(&equipped), Some(&expected));
        }
        assert_eq!(her.beam(&types::Set::default()), None);
    }
}

#[test]
fn charge_cannot_add_a_second_row_for_a_beam_combination() {
    use super::{Actors, ContentFault, DuplicateBeamPalette, SamusPalettes, her_colours};
    use data::assets::samus::palettes::BeamPalette;
    use types::Beam;

    let wave = std::iter::once(Beam::Wave).collect();
    let wave_and_charge = [Beam::Wave, Beam::Charge].into_iter().collect();
    let palettes = SamusPalettes {
        beams: [wave, wave_and_charge]
            .into_iter()
            .map(|beams| BeamPalette {
                beams,
                palette: data::assets::art::BLACK_ROW,
            })
            .collect(),
        ..SamusPalettes::default()
    };
    assert_eq!(
        her_colours(&palettes, &Actors::default()),
        Err(ContentFault::BeamPalette(DuplicateBeamPalette(wave)))
    );
}

#[test]
fn sparse_beam_rows_keep_their_order_in_the_content_identity() {
    use super::{BeamColours, BeamPalettes};
    use render::{Colour, SeenColours};
    use types::{Beam, Set};

    let rows = [
        BeamColours {
            switched_on: [Beam::Wave, Beam::Ice].into_iter().collect(),
            colours: SeenColours([Colour::from_channels([1, 2, 3]); render::SEEN_COLOURS]),
        },
        BeamColours {
            switched_on: Set::default(),
            colours: SeenColours::BLACK,
        },
    ];
    let palettes = BeamPalettes::new(rows).unwrap();
    assert_eq!(
        canonical::try_identity_bytes(&palettes).unwrap(),
        canonical::try_identity_bytes(rows.as_slice()).unwrap(),
    );
}
