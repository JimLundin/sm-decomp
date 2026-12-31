//! Read-only pictures for the host. Unknown layers are never filled with black.

use crate::production::Production;
use crate::production::played::{front_end, room_video::RoomVideo};
use data::assets::art::{TILE_SIDE, TileSheet};
use hud::{Flip, HudGrid, Place, Tile, UpperRow};
use render::light::{Level, ScreenLight};
use render::{Colour, Palette};
use serde::{Deserialize, Serialize};

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 224;
pub const BAR_HEIGHT: usize = 4 * TILE_SIDE - 1;

#[derive(Debug, PartialEq, Eq)]
pub struct Frame {
    /// Counts from the sampled game state. Both can wrap or stand still.
    pub frame_count: u8,
    pub finished_frames: u16,
    pub picture: Picture,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Picture {
    /// The whole screen is black.
    Black,
    /// Only the top status bar layer, in row order. None is transparent.
    /// Other layers and the rest of the screen are outside this picture.
    StatusBar(Box<[Option<Colour>]>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsupported {
    Scene,
    LitTitle,
    Unpublished,
    Fade,
    Glyph,
}

impl Production {
    /// Sample the game clock and current visible picture without advancing either.
    /// The playback loop owns the absolute cut number, including repeats on a hold.
    pub fn picture(&self) -> Result<Frame, Unsupported> {
        let picture = match self.front_end() {
            Some(front_end::State::Screens(screens)) => title(&screens.screen),
            Some(front_end::State::PowerOn(_)) => Err(Unsupported::Scene),
            None => self.opening_picture(),
        }?;
        let clock = self.world().frame_clock.ok_or(Unsupported::Unpublished)?;
        Ok(Frame {
            frame_count: clock.count.count(),
            finished_frames: clock.finished_frames,
            picture,
        })
    }

    fn opening_picture(&self) -> Result<Picture, Unsupported> {
        let room = self
            .world()
            .video
            .as_ref()
            .and_then(crate::VideoState::room);
        let video = room.ok_or(Unsupported::Scene)?;
        let bar = video.opening_bar.as_ref().ok_or(Unsupported::Scene)?;
        let graphics = self
            .content()
            .scene
            .as_ref()
            .and_then(crate::production::SceneContent::played)
            .and_then(|content| content.graphics.as_ref())
            .ok_or(Unsupported::Glyph)?;
        bar.picture(video.published_light, &graphics.standard.background)
    }
}

const fn title(screen: &front_end::Screen) -> Result<Picture, Unsupported> {
    let front_end::Screen::Title(state) = screen else {
        return Err(Unsupported::Scene);
    };
    match state.screen {
        ScreenLight::Blank(_) | ScreenLight::Lit(Level::BLACK) => Ok(Picture::Black),
        ScreenLight::Lit(_) => Err(Unsupported::LitTitle),
    }
}

// The fixed row goes up once in the dark. Only a publishing play cut
// replaces the three drawn rows and their colours. Stop at the first passage.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OpeningBar {
    upper: UpperRow,
    shown: Option<PublishedRows>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct PublishedRows {
    grid: HudGrid,
    colours: [Colour; 32],
}

impl RoomVideo {
    pub(crate) const fn prepare_arrival_light(&mut self, light: ScreenLight) {
        self.pending_arrival_light = Some(light);
    }

    pub(crate) const fn publish_arrival_light(&mut self) -> Option<ScreenLight> {
        let ready = self.pending_arrival_light.take();
        if let Some(light) = ready {
            self.record_published_light(light);
        }
        ready
    }

    pub(crate) fn raise_bar(&mut self, upper: UpperRow) {
        self.opening_bar = Some(Box::new(OpeningBar { upper, shown: None }));
    }

    pub(crate) fn publish_opening_bar(
        &mut self,
        turn: play::RoomTurn,
        hud: &hud::HudState,
        palette: &Palette,
    ) {
        match (turn, &mut self.opening_bar) {
            (play::RoomTurn::Preparation | play::RoomTurn::Play, None)
            | (play::RoomTurn::Preparation, Some(_)) => {}
            (play::RoomTurn::Passage, _) => self.opening_bar = None,
            (play::RoomTurn::Play, Some(bar)) => bar.publish(&hud.grid, palette),
        }
    }
}

impl OpeningBar {
    fn publish(&mut self, grid: &HudGrid, Palette(entries): &Palette) {
        self.shown = entries.first_chunk().map(|&colours| PublishedRows {
            grid: *grid,
            colours,
        });
    }

    fn picture(
        &self,
        light: Option<ScreenLight>,
        sheet: &TileSheet,
    ) -> Result<Picture, Unsupported> {
        match light.ok_or(Unsupported::Unpublished)? {
            ScreenLight::Blank(_) | ScreenLight::Lit(Level::BLACK) => Ok(Picture::Black),
            ScreenLight::FULL => self.draw(sheet),
            ScreenLight::Lit(_) => Err(Unsupported::Fade),
        }
    }

    fn draw(&self, sheet: &TileSheet) -> Result<Picture, Unsupported> {
        let shown = self.shown.as_ref().ok_or(Unsupported::Unpublished)?;
        // The first visible line is line one of the four-row drawing.
        let rows = (1..=BAR_HEIGHT).flat_map(|y| (0..WIDTH / TILE_SIDE).map(move |x| [x, y]));
        let strips = rows
            .map(|[x, y]| {
                shown.scanline(
                    sheet,
                    self.tile(&shown.grid, x, y / TILE_SIDE)?,
                    y % TILE_SIDE,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Picture::StatusBar(
            strips.into_flattened().into_boxed_slice(),
        ))
    }

    fn tile(&self, grid: &HudGrid, x: usize, row: usize) -> Result<Tile, Unsupported> {
        match row.checked_sub(1) {
            None => self.upper.get(x).copied(),
            Some(y) => grid.get(Place {
                x: x.try_into().map_err(|_| Unsupported::Glyph)?,
                y: y.try_into().map_err(|_| Unsupported::Glyph)?,
            }),
        }
        .ok_or(Unsupported::Glyph)
    }
}

impl PublishedRows {
    fn scanline(
        &self,
        sheet: &TileSheet,
        tile: Tile,
        y: usize,
    ) -> Result<[Option<Colour>; TILE_SIDE], Unsupported> {
        let index = usize::from(tile.look.picture.index());
        let data::assets::art::Tile(glyph) =
            sheet.as_slice().get(index).ok_or(Unsupported::Glyph)?;
        let line = match tile.look.flip {
            Flip::Down | Flip::Both => (TILE_SIDE - 1).strict_sub(y),
            Flip::None | Flip::Across => y,
        };
        let mut row = *glyph.get(line).ok_or(Unsupported::Glyph)?;
        if matches!(tile.look.flip, Flip::Across | Flip::Both) {
            row.reverse();
        }
        if row.iter().any(|&ink| ink > 3) {
            return Err(Unsupported::Glyph);
        }
        let group = usize::from(tile.colours.number()).strict_mul(4);
        Ok(row.map(|ink| match ink {
            0 => None,
            _ => self
                .colours
                .get(group.strict_add(usize::from(ink)))
                .copied(),
        }))
    }
}

#[cfg(test)]
mod tests;
