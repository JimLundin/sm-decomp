use super::art::{SheetLayout, TileFormat, TileSheet};
use actors::shaft::look::{AlternatingLook, FigureId};
use render::sprite::SpriteColourRow;

pub const OVERLAY_COLOUR_ROW: SpriteColourRow = SpriteColourRow::of::<7>();
pub const ROTATION_SAMPLES: usize = 69;
pub const OVERLAY_TILES: usize = 32;
pub const EFFECT_CELLS: usize = 1056;

pub const OVERLAY_LAYOUT: SheetLayout = SheetLayout::new(OVERLAY_TILES, TileFormat::Indexed4);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlatformTile(pub u8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RotationSample {
    pub hold: u16,
    pub cross: i16,
    pub diagonal: i16,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OverlayDrawing {
    pub figure: FigureId,
    pub drawing: crate::spritemap::SpriteFigure,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Shaft {
    pub overlay: TileSheet,
    pub overlays: [OverlayDrawing; 2],
    pub overlay_radius: u16,
    pub platform: [[PlatformTile; 4]; 2],
    #[serde(with = "serde_big_array::BigArray")]
    pub rotation: [RotationSample; ROTATION_SAMPLES],
}

impl Shaft {
    #[must_use]
    pub const fn platform_tiles(&self, look: AlternatingLook) -> &[PlatformTile; 4] {
        let [first, second] = &self.platform;
        match look {
            AlternatingLook::First => first,
            AlternatingLook::Second => second,
        }
    }

    pub fn overlay_figure(&self, id: FigureId) -> Option<&crate::spritemap::SpriteFigure> {
        let mut drawings = self.overlays.iter().filter(|overlay| overlay.figure == id);
        let OverlayDrawing { drawing, .. } = drawings.next()?;
        if drawings.next().is_none() && !drawing.pieces().is_empty() {
            Some(drawing)
        } else {
            None
        }
    }

    pub(super) fn validate_overlays(
        &self,
        program: &actors::shaft::overlay::OverlayProgram,
    ) -> Result<(), super::InvalidContent> {
        use types::program::Step;

        let shows = program.rows().steps().iter().filter_map(|step| match step {
            Step::Show { shows, .. } => Some(shows),
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => None,
        });
        for &id in shows {
            let _ = self
                .overlay_figure(id)
                .ok_or(super::InvalidContent::ShaftOverlay)?;
        }
        Ok(())
    }
}
