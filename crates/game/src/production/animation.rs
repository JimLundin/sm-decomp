use data::assets::samus::palettes::SamusPalettes;
use enum_map::enum_map;
use player::appearance::{
    AppearanceFrame, AppearanceRules, AppearanceState, Clip, Figure, FrameOutputs, FramePart,
    Inputs, MissingClip, Paces, PaletteObservations, PaletteOpportunity, PulseColours,
    PulseObservations, Reading, Suit,
};
use types::Set;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FigureClip {
    pub figure: Figure,
    pub clip: Clip,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppearanceContent {
    figures: Vec<FigureClip>,
    paces: Paces,
    pulse: PulseColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipFault {
    Conflicting(Figure),
    Missing(Figure),
}

impl AppearanceContent {
    pub fn new(
        figures: Vec<FigureClip>,
        paces: Paces,
        pulse: PulseColours,
    ) -> Result<Self, ClipFault> {
        for (index, entry) in figures.iter().enumerate() {
            if figures
                .iter()
                .take(index)
                .any(|prior| prior.figure == entry.figure && prior.clip != entry.clip)
            {
                return Err(ClipFault::Conflicting(entry.figure));
            }
        }
        Ok(Self {
            figures,
            paces,
            pulse,
        })
    }

    #[must_use]
    pub fn get(&self, figure: Figure) -> Option<&Clip> {
        self.figures
            .iter()
            .find(|entry| entry.figure == figure)
            .map(|entry| &entry.clip)
    }
}

impl player::appearance::AppearanceContent for AppearanceContent {
    fn clip(&self, figure: &Figure) -> Option<&Clip> {
        self.get(*figure)
    }

    fn paces(&self) -> &Paces {
        &self.paces
    }

    fn pulse_colours(&self) -> &PulseColours {
        &self.pulse
    }
}

#[must_use]
pub fn pulse_colours(palettes: &SamusPalettes) -> PulseColours {
    let suits = &palettes.suits;
    PulseColours {
        hurt: palettes.hurt,
        suits: enum_map! {
            Suit::Power => suits.power,
            Suit::Varia => suits.varia,
            Suit::Gravity => suits.gravity,
        },
        cinematic_grey: palettes.cinematic_grey,
    }
}

const PLAYED: [FramePart; 3] = [
    FramePart::Preparation,
    FramePart::Movement,
    FramePart::Drawing,
];

#[must_use]
pub(super) fn frame_of_play(inputs: Inputs, hurt: Option<PulseObservations>) -> AppearanceFrame {
    let mut parts = Set::default();
    for part in PLAYED {
        parts[part] = true;
    }
    AppearanceFrame {
        inputs,
        parts,
        item_controls: types::item_controls::ItemControlOutcome::Skipped,
        palette: hurt.map_or(PaletteOpportunity::Absent, |pulse| {
            PaletteOpportunity::Observed(PaletteObservations {
                pulse,
                room_colours: Reading::Unreadable,
                levels: Reading::Unreadable,
                effects: Reading::Unreadable,
            })
        }),
    }
}

pub(super) fn play(
    state: &mut AppearanceState,
    content: &AppearanceContent,
    rules: &AppearanceRules,
    frame: &AppearanceFrame,
) -> Result<FrameOutputs, ClipFault> {
    let (after, outputs) = player::appearance::update(*state, frame, content, rules)
        .map_err(|MissingClip(figure)| ClipFault::Missing(figure))?;
    *state = after;
    Ok(outputs)
}
