//! The played State's picture: its video, with the registers the owners decide.
//!
//! No owner here commits the room's register mirrors yet, so they come from the owners that
//! decide them: the room's view gives the background modes and the HUD's lines, the arrival the
//! screen's brightness, and the camera the backgrounds' scroll. BG1, BG2 and the sprites show
//! below the HUD.

use data::video::{DisplayFrame, Line, VideoMemory};
use types::Parts;
use types::brightness::Blanking;

use crate::exact::display::Split;
use crate::state::video::{BgMode, Brightness, Layer, Layers, Scroll};

/// The HUD's lines where the room's view doesn't say.
const HUD_LINES: u8 = 31;

impl super::State {
    /// The memories and the frame's display records as the picture reads them.
    #[must_use]
    pub fn display(&self) -> (VideoMemory, DisplayFrame) {
        let video = &self.room_video.video;
        let view = &self.passage.room.entry.view;
        let mut playfield = video.committed;
        playfield.mode = if view.affine { BgMode(7) } else { view.room };
        let brightness = self.arrival.arrival.brightness;
        playfield.forced_blank = brightness.blanking == Blanking::Blanked;
        playfield.brightness = Brightness(brightness.level.get());
        let camera = self.camera.0.position();
        let (x, y) = (camera.x.pixel().0, camera.y.pixel().0);
        let offset = self.room_video.bg1_offset;
        let [bg1, bg2, ..] = &mut playfield.scroll;
        *bg1 = Scroll {
            x: x.wrapping_add(offset.x),
            y: y.wrapping_add(offset.y),
        };
        if *bg2 == Scroll::default() {
            *bg2 = Scroll { x, y };
        }
        let mut layers = Layers::default();
        for layer in [Layer::Bg1, Layer::Bg2, Layer::Objects] {
            layers.insert(layer);
        }
        playfield.main_screen = layers;
        video.display(Split {
            playfield,
            hud_mode: view.hud,
            first: Line(u16::from(view.hud_lines.unwrap_or(HUD_LINES)).saturating_add(1)),
        })
    }
}
