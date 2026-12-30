use data::assets::samus::palettes::SamusPalettes;
use player::appearance::{
    Appearance, AppearanceRefusal, BoostSound, Clip, Figure, FrameOutputs, Paces, PulseColours,
};

pub use data::assets::samus::body::FigureClip;
use data::assets::samus::{body::Clips, looks};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppearanceContent {
    clips: Clips,
    pulse: PulseColours,
    pictures: looks::Pictures,
}

#[derive(serde::Serialize)]
struct AppearanceWire<'content> {
    clips: &'content Clips,
    pulse: &'content PulseColours,
}

impl serde::Serialize for AppearanceContent {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        AppearanceWire {
            clips: &self.clips,
            pulse: &self.pulse,
        }
        .serialize(serializer)
    }
}

impl AppearanceContent {
    #[must_use]
    pub fn from_cartridge(assets: &data::assets::Content) -> Self {
        Self {
            clips: Clips::clone(&assets.samus_body.clips),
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
            clips,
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
    fn clip(&self, &figure: &Figure) -> Option<&Clip> {
        self.get(figure)
    }

    fn paces(&self) -> &Paces {
        &self.clips.paces
    }

    fn pulse_colours(&self) -> &PulseColours {
        &self.pulse
    }
}

#[must_use]
pub const fn pulse_colours(palettes: &SamusPalettes) -> PulseColours {
    PulseColours {
        hurt: palettes.hurt,
        suits: palettes.suits,
        cinematic_grey: palettes.cinematic_grey,
    }
}

pub(super) fn play(
    state: &mut Appearance,
    model: &player::appearance::AppearanceModel<'_, AppearanceContent>,
    super::ObservedAppearance { frame, waiting }: super::ObservedAppearance<'_>,
) -> Result<FrameOutputs, AppearanceRefusal> {
    let updated = player::appearance::update(*state, frame, BoostSound::Observed(waiting), model)?;
    *state = updated.after;
    Ok(updated.outputs)
}
