use crate::blackout::FinishedPasses;
use crate::zebes::content::SubtitleChoice;
use render::Palette;
use render::colour_effects::ColourEffectsState;
use types::NamedStart;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandOn<Health, Sprites> {
    pub finished: FinishedPasses,
    pub health: Health,
    pub subtitles: SubtitleChoice,
    pub palette: Box<Palette>,
    pub sprites: Sprites,
    pub places: ColourEffectsState,
    pub destination: NamedStart,
}
