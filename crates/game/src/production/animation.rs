use data::assets::samus::palettes::SamusPalettes;
use enum_map::enum_map;
use player::appearance::{
    AppearanceFrame, AppearanceRules, AppearanceState, Clip, Figure, FrameOutputs, MissingClip,
    Paces, PulseColours,
};
use types::suit::Suit;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct FigureClip {
    pub figure: Figure,
    pub clip: Clip,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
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
        let conflict = figures.iter().enumerate().find(|(index, entry)| {
            figures
                .iter()
                .take(*index)
                .any(|prior| prior.figure == entry.figure && prior.clip != entry.clip)
        });
        if let Some((_, entry)) = conflict {
            return Err(ClipFault::Conflicting(entry.figure));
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
