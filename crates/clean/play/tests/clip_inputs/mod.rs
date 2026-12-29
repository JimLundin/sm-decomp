use enum_map::EnumMap;
use player::appearance::{AppearanceContent, Clip, Figure, Paces, PulseColours};
use render::{Colour, ROW_COLOURS, RowColours};

pub(crate) struct Clips {
    pub(crate) clip: Option<Clip>,
    pub(crate) paces: Paces,
    colours: PulseColours,
}

impl Clips {
    pub(crate) fn new(clip: Option<Clip>, paces: Paces) -> Self {
        let black = RowColours([Colour::BLACK; ROW_COLOURS]);
        Self {
            clip,
            paces,
            colours: PulseColours {
                hurt: black,
                suits: EnumMap::from_array([black, black, black]),
                cinematic_grey: black,
            },
        }
    }
}

impl AppearanceContent for Clips {
    fn clip(&self, _: &Figure) -> Option<&Clip> {
        self.clip.as_ref()
    }

    fn paces(&self) -> &Paces {
        &self.paces
    }

    fn pulse_colours(&self) -> &PulseColours {
        &self.colours
    }
}
