use super::super::tests::{diagnostic, sources};

#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_intros_last_pages_played_alone() {
    let sources = sources();
    let report = super::super::play(&sources, "any-intro-6012", 1, 1499).unwrap();
    diagnostic(&format!(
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
    diagnostic(&format!(
        "PLAYED_ALONE row={} start={} held={} stop={:?}",
        report.row, report.start, report.held, report.stop
    ));
    assert_eq!((report.held, report.stop), (1650, super::Stop::End));
}

#[test]
fn intro_publication_keeps_backdrop_and_nontransparent_sprite_colours() {
    use super::{PaletteRows, published_palette};
    use render::Palette;

    let black = Palette::BLACK;
    let changed = coloured(&[128, 240]);
    for rows in [PaletteRows::Main, PaletteRows::SpriteSeven] {
        assert_eq!(
            published_palette(&changed, rows),
            published_palette(&black, rows)
        );
    }
    assert_ne!(
        published_palette(&coloured(&[0, 128, 240]), PaletteRows::Main),
        published_palette(&black, PaletteRows::Main)
    );
    assert_ne!(
        published_palette(&coloured(&[0, 128, 240, 241]), PaletteRows::SpriteSeven),
        published_palette(&black, PaletteRows::SpriteSeven)
    );
}

fn coloured(slots: &[usize]) -> render::Palette {
    render::Palette::try_from(Vec::from_iter(
        (0..render::PALETTE_SLOTS).map(|index| slot_colour(slots, index)),
    ))
    .unwrap()
}

fn slot_colour(slots: &[usize], index: usize) -> render::Colour {
    if slots.contains(&index) {
        render::Colour::new(1).unwrap()
    } else {
        render::Colour::BLACK
    }
}
