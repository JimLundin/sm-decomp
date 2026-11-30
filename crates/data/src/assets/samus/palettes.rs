//! Her palettes (docs/architecture/assets.md §3.2, `SamusPalettes`): her suit's by suit, her
//! hurt pulse's two, and her shots' by the beams switched on.

pub use types::{Beam, Set};

use crate::assets::art::{BLACK_ROW, RowColours};

/// Her suit's palette for each suit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Suits {
    /// The power suit, her first.
    pub power: RowColours,
    /// The varia suit.
    pub varia: RowColours,
    /// The gravity suit.
    pub gravity: RowColours,
}

impl Default for Suits {
    fn default() -> Self {
        Self {
            power: BLACK_ROW,
            varia: BLACK_ROW,
            gravity: BLACK_ROW,
        }
    }
}

/// Her shots' palette while exactly these beams are switched on, the charge beam aside: it
/// never changes their colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeamPalette {
    /// The beams switched on, without the charge beam.
    pub beams: Set<Beam>,
    /// The palette.
    pub palette: RowColours,
}

/// Her palettes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SamusPalettes {
    /// Her suit's, by suit.
    pub suits: Suits,
    /// The colours her hurt pulse flashes her in.
    pub hurt: RowColours,
    /// The grey that stands for her suit's colours in the hurt pulse while a cinematic is active.
    pub cinematic_grey: RowColours,
    /// Her shots', one for each combination of beams she can have switched on.
    pub beams: Vec<BeamPalette>,
}

impl Default for SamusPalettes {
    fn default() -> Self {
        Self {
            suits: Suits::default(),
            hurt: BLACK_ROW,
            cinematic_grey: BLACK_ROW,
            beams: Vec::new(),
        }
    }
}

impl SamusPalettes {
    /// Her shots' palette while `on` are switched on; `None` for a combination none is for.
    #[must_use]
    pub fn beam(&self, on: Set<Beam>) -> Option<&RowColours> {
        let mut on = on;
        on[Beam::Charge] = false;
        self.beams
            .iter()
            .find(|entry| entry.beams == on)
            .map(|entry| &entry.palette)
    }
}
