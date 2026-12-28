use actors::passage_fade::FadeSteps;
use actors::passage_fade::PassageFade;
use actors::population::stage::Stage;
use actors::shaft::lights::{Lights, LightsInputs};
use actors::shaft::pad::PadAndCover;
use data::assets::actors::BeaconColours;
use render::Palettes;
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

pub(super) fn light_inputs(
    finished_frames: u16,
    doors: &Doors,
    stage: Stage,
) -> Result<LightsInputs, LightsFault> {
    Ok(LightsInputs {
        finished_frames,
        fade_steps_taken: FadeSteps::taken(passage_fade(doors)?),
        stage,
    })
}

pub(super) fn passage_fade(doors: &Doors) -> Result<Option<PassageFade>, LightsFault> {
    let frame = |t: rooms::doors::FadeTime| u8::try_from(t.0).map_err(|_| LightsFault::FadeSteps);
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
    beacon: &BeaconColours,
    palette: &mut Palettes,
) -> Result<(), LightsFault> {
    let Some(step) = lights.beacon else {
        return Ok(());
    };
    let set = beacon
        .sets
        .get(usize::from(step.place()))
        .ok_or(LightsFault::Set)?;
    palette.current.lay_from(BeaconColours::FIRST, set);
    Ok(())
}

#[cfg(test)]
mod tests;
