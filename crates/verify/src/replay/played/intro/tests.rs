use super::super::tests::{diagnostic, sources};

#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_intros_last_pages_played_alone() {
    let sources = sources();
    let report = super::super::play(&sources, "any-intro-6012", 1, 1499).unwrap();
    diagnostic(format_args!(
        "PLAYED_ALONE row={} start={} held={} stop={:?}",
        report.row, report.start, report.held, report.stop
    ));
    assert_eq!((report.held, report.stop), (1498, super::Stop::End));
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_intros_opening_played_alone() {
    let sources = sources();
    let report = super::super::play(&sources, "any-intro-0568", 0, 1650).unwrap();
    diagnostic(format_args!(
        "PLAYED_ALONE row={} start={} held={} stop={:?}",
        report.row, report.start, report.held, report.stop
    ));
    assert_eq!((report.held, report.stop), (1650, super::Stop::End));
}

#[test]
fn intro_publication_keeps_backdrop_and_nontransparent_sprite_colours() {
    use super::{PaletteRows, published_palette};
    use render::{Colour, PALETTE_SLOTS, Palette};

    let black = Palette([Colour::BLACK; PALETTE_SLOTS]);
    let colour = Colour::new(1).unwrap();
    let mut changed = Palette(std::array::from_fn(|index| match index {
        128 | 240 => colour,
        _ => Colour::BLACK,
    }));
    for rows in [PaletteRows::Main, PaletteRows::SpriteSeven] {
        assert_eq!(
            published_palette(&changed, rows),
            published_palette(&black, rows)
        );
    }
    changed.0[0] = colour;
    assert_ne!(
        published_palette(&changed, PaletteRows::Main),
        published_palette(&black, PaletteRows::Main)
    );
    changed.0[241] = colour;
    assert_ne!(
        published_palette(&changed, PaletteRows::SpriteSeven),
        published_palette(&black, PaletteRows::SpriteSeven)
    );
}
