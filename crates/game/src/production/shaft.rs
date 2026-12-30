use actors::passage_fade::FadeSteps;
use actors::passage_fade::PassageFade;
use actors::population::stage::Stage;
use actors::shaft::lights::{Lights, LightsInputs};
use actors::shaft::pad::PadAndCover;
use render::colour_effects::ColourEffect;
use render::{ColourBand, OwnerSets, Palettes};
use rooms::doors::{Doors, Passage, Phase};

pub const GONE: PadAndCover = PadAndCover {
    pad: None,
    cover: None,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightsFault {
    Set,
    FadeSteps,
}

pub(super) fn light_inputs<'a>(
    finished_frames: u16,
    doors: &Doors,
    stage: Stage,
    beacon: &'a ColourEffect<ColourBand>,
) -> Result<LightsInputs<'a>, LightsFault> {
    Ok(LightsInputs {
        beacon,
        finished_frames,
        fade_steps_taken: FadeSteps::taken(passage_fade(doors)?),
        stage,
    })
}

pub(super) fn passage_fade(doors: &Doors) -> Result<Option<PassageFade>, LightsFault> {
    let frame = |rooms::doors::FadeTime(t)| u8::try_from(t).map_err(|_| LightsFault::FadeSteps);
    let fade = match doors {
        &Doors::Passing(Passage {
            phase: Phase::Darkening(t),
            ..
        }) => Some(PassageFade::darkening(frame(t)?)),
        &Doors::Passing(Passage {
            phase: Phase::Brightening(t),
            ..
        }) => Some(PassageFade::brightening(frame(t)?)),
        Doors::Play | Doors::Passing(_) => None,
    };
    fade.map(|steps| steps.ok_or(LightsFault::FadeSteps))
        .transpose()
}

pub fn show(
    lights: Lights,
    beacon: &ColourEffect<ColourBand>,
    sets: &OwnerSets,
    palette: &mut Palettes,
) -> Result<(), LightsFault> {
    let Some(step) = lights.beacon else {
        return Ok(());
    };
    beacon
        .sample(step)
        .ok_or(LightsFault::Set)?
        .lay(sets, &mut palette.current)
        .map_err(|_| LightsFault::Set)
}

#[cfg(test)]
mod tests;
