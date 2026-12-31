use super::{BAR_HEIGHT, Picture, RoomVideo, Unsupported, WIDTH, title};
use crate::production::played::front_end::Screen;
use data::assets::art::{Tile, TileSheet};
use hud::{ColourSet, Flip, HudGrid, HudState, Look};
use play::RoomTurn;
use render::light::{Level, ScreenLight};
use render::{Colour, Palette};
use scenes::title::TitleState;

const RED: Colour = Colour::from_channels([31, 0, 0]);
const BLUE: Colour = Colour::from_channels([0, 0, 31]);

fn glyph(flip: Flip) -> hud::Tile {
    hud::Tile::new(
        Look {
            flip,
            ..Look::default()
        },
        ColourSet::new(7).unwrap(),
    )
}

fn raised() -> RoomVideo {
    let mut video = RoomVideo::default();
    video.raise_bar(std::array::repeat(glyph(Flip::None)));
    video
}

fn rows() -> HudState {
    HudState {
        grid: HudGrid::filled(glyph(Flip::Both)),
        ..HudState::before_new_file()
    }
}

fn art() -> TileSheet {
    let row = [0; 8];
    let marked = [1, 0, 0, 0, 0, 0, 0, 2];
    TileSheet(Vec::from([Tile([
        row, marked, row, row, row, row, row, row,
    ])]))
}

#[test]
fn fixed_and_reflected_rows_keep_their_ink_and_transparency() {
    let mut video = raised();
    let mut palette = Palette::BLACK;
    palette.lay_from(28, &[BLUE, RED, BLUE]);
    video.publish_opening_bar(RoomTurn::Play, &rows(), &palette);
    let bar = video.opening_bar.as_ref().unwrap();
    let picture = bar.picture(Some(ScreenLight::FULL), &art()).unwrap();
    let pixels = match picture {
        Picture::StatusBar(pixels) => Some(pixels),
        Picture::Black => None,
    }
    .expect("status bar");
    assert_eq!(pixels.len(), WIDTH * BAR_HEIGHT);
    assert_eq!(pixels.first(), Some(&Some(RED)));
    assert_eq!(pixels.get(1), Some(&None));
    assert_eq!(pixels.get(7), Some(&Some(BLUE)));
    assert_eq!(pixels.get(13 * WIDTH), Some(&Some(BLUE)));
    assert_eq!(pixels.get(13 * WIDTH + 7), Some(&Some(RED)));
    assert_eq!(pixels.last(), Some(&None));
    video.publish_opening_bar(RoomTurn::Passage, &rows(), &palette);
    assert_eq!(video.opening_bar, None);
}

#[test]
fn an_unknown_picture_never_stands_in_for_a_blank_one() {
    let screen = |light| Screen::Title(TitleState::begun(light));
    assert_eq!(
        title(&screen(ScreenLight::FULL)),
        Err(Unsupported::LitTitle)
    );
    assert_eq!(
        title(&screen(ScreenLight::Blank(Level::FULL))),
        Ok(Picture::Black)
    );
    assert_eq!(
        title(&screen(ScreenLight::Lit(Level::BLACK))),
        Ok(Picture::Black)
    );
    let mut video = raised();
    let sheet = TileSheet::default();
    let light = Some(ScreenLight::FULL);
    let bar = video.opening_bar.as_ref().unwrap();
    assert_eq!(bar.picture(None, &sheet), Err(Unsupported::Unpublished));
    assert_eq!(bar.picture(light, &sheet), Err(Unsupported::Unpublished));
    video.publish_opening_bar(RoomTurn::Play, &rows(), &Palette::BLACK);
    let ready = video.opening_bar.as_ref().unwrap();
    assert_eq!(ready.picture(light, &sheet), Err(Unsupported::Glyph));
    let invalid = TileSheet(Vec::from([Tile(std::array::repeat([4; 8]))]));
    assert_eq!(ready.picture(light, &invalid), Err(Unsupported::Glyph));
}
