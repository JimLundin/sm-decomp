use data::assets::samus::palettes::SamusPalettes;
use enum_map::enum_map;
use player::appearance::{
    Appearance, AppearanceFrame, AppearanceRefusal, AppearanceRules, BoostSound, Clip, Figure,
    FrameOutputs, Paces, PulseColours,
};
use types::suit::Suit;

pub use data::assets::samus::body::FigureClip;
use data::assets::samus::{body::Clips, looks};
use std::sync::Arc;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct AppearanceContent {
    clips: Arc<Clips>,
    pulse: PulseColours,
    #[serde(skip)]
    pictures: looks::Pictures,
}

impl AppearanceContent {
    #[must_use]
    pub fn from_cartridge(assets: &data::assets::Content) -> Self {
        Self {
            clips: Arc::clone(&assets.samus_body.clips),
            pulse: pulse_colours(&assets.rooms.samus),
            pictures: looks::Pictures::default(),
        }
    }

    pub fn new(
        figures: Vec<FigureClip>,
        paces: Paces,
        pulse: PulseColours,
    ) -> Result<Self, Figure> {
        let clips = Clips::new(figures, paces)?;
        Ok(Self {
            clips: clips.into(),
            pulse,
            pictures: looks::Pictures::default(),
        })
    }

    #[must_use]
    pub fn frame(
        &self,
        look: player::appearance::BodyLook,
    ) -> Option<&player::appearance::MountedFrame> {
        self.clips.frame(self.pictures.shown(look))
    }

    pub(super) fn switch_look(&mut self, pack: Option<&looks::Pack>) -> Result<(), looks::Fault> {
        self.pictures = looks::Pictures::resolve(&self.clips, pack)?;
        Ok(())
    }

    #[must_use]
    pub fn get(&self, figure: Figure) -> Option<&Clip> {
        self.clips.get(figure)
    }
}

impl player::appearance::AppearanceContent for AppearanceContent {
    fn clip(&self, figure: &Figure) -> Option<&Clip> {
        self.get(*figure)
    }

    fn paces(&self) -> &Paces {
        &self.clips.paces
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
    state: &mut Appearance,
    content: &AppearanceContent,
    rules: &AppearanceRules,
    frame: (&AppearanceFrame, sound::SoundsWaiting),
) -> Result<FrameOutputs, AppearanceRefusal> {
    let observed = (frame.0, BoostSound::Observed(frame.1));
    let (after, outputs) = player::appearance::update(*state, observed, content, rules)?;
    *state = after;
    Ok(outputs)
}
