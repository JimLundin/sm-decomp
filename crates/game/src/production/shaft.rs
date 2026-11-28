//! The Ceres shaft as she arrives (boss-ceres-ridley part 2), in the played frame: the pad and
//! the cover, which hold her and lower her to the shaft's floor, and the lights the shaft's
//! overlay shows.
//!
//! The pad and the cover run on each frame of play and of a fade in, after her own frame; the
//! lights on each frame the overlay runs, which is each frame the room's enemies run.

use boss_ceres_ridley::{FadeSteps, Lights, LightsInputs, PadAndCover, Stage};
use data::assets::actors::BeaconColours;
use samus_movement::Samus;
use types::passage_fade::PassageFade;
use world_doors::{Doors, Palette, Passage, Phase};

/// The pad and the cover, gone: no pad holds her and no cover hides the floor.
pub const GONE: PadAndCover = PadAndCover {
    pad: None,
    cover: None,
};

/// Why the lights could not be shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightsFault {
    /// A beacon colour of the content has more than 15 bits.
    Colour,
    /// The beacon's step names a colour set past the content's.
    Set,
    /// The doors' fade is on a frame of work past the passage's fade.
    FadeSteps,
}

/// One run of the pad and the cover, after her own frame: her height becomes the pad's.
pub fn run_pad(
    pad_and_cover: PadAndCover,
    samus: &mut Samus,
    rules: &boss_ceres_ridley::Rules,
) -> PadAndCover {
    let step = pad_and_cover.run(samus.position.y, rules);
    samus.position.y = step.her_y;
    step.pad_and_cover
}

/// What the lights show on a frame the overlay runs, as the doors' passage stood as the frame
/// began.
///
/// # Errors
/// [`LightsFault::FadeSteps`] for a fade past the passage's frames of work.
pub fn lights(
    finished_frames: u16,
    doors: Doors,
    stage: Stage,
    rules: &boss_ceres_ridley::Rules,
) -> Result<Lights, LightsFault> {
    Ok(Lights::step(
        light_inputs(finished_frames, doors, stage)?,
        rules,
    ))
}

pub(super) fn light_inputs(
    finished_frames: u16,
    doors: Doors,
    stage: Stage,
) -> Result<LightsInputs, LightsFault> {
    Ok(LightsInputs {
        finished_frames,
        fade_steps_taken: FadeSteps::taken(passage_fade(doors)?),
        stage,
    })
}

/// The passage's fade as world-doors' phase stands when the enemies run; none outside a
/// door's fade.
///
/// # Errors
/// [`LightsFault::FadeSteps`] for a frame of work past the passage's fade.
pub(super) fn passage_fade(doors: Doors) -> Result<Option<PassageFade>, LightsFault> {
    let frame = |t: world_doors::FadeTime| u8::try_from(t.0).map_err(|_| LightsFault::FadeSteps);
    let fade = match doors {
        Doors::Passing(Passage {
            phase: Phase::Darkening(t),
            ..
        }) => PassageFade::darkening(frame(t)?),
        Doors::Passing(Passage {
            phase: Phase::Brightening(t),
            ..
        }) => PassageFade::brightening(frame(t)?),
        Doors::Play | Doors::Passing(_) => return Ok(None),
    };
    fade.map(Some).ok_or(LightsFault::FadeSteps)
}

/// The beacon's step sets the screen colours its set names; with none, the screen keeps its
/// colours. The platform's look is the planes', which this loop doesn't draw.
///
/// # Errors
/// [`LightsFault::Set`] for a step past the content's colour sets, and [`LightsFault::Colour`]
/// for a content colour past 15 bits, each leaving the colours as they were.
pub fn show(
    lights: Lights,
    beacon: &BeaconColours,
    palette: &mut Palette,
) -> Result<(), LightsFault> {
    let Some(step) = lights.beacon else {
        return Ok(());
    };
    let set = beacon
        .sets
        .get(usize::from(step.place()))
        .ok_or(LightsFault::Set)?;
    let mut screen = palette.screen;
    let shown = screen
        .iter_mut()
        .skip(BeaconColours::FIRST)
        .take(BeaconColours::SHADES);
    for (colour, shade) in shown.zip(set) {
        *colour = types::Colour::new(shade.0).ok_or(LightsFault::Colour)?;
    }
    palette.screen = screen;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_doors::FadeTime;

    fn passing(phase: Phase) -> Doors {
        Doors::Passing(Passage {
            phase,
            door: world_doors::Door {
                doorway: types::DoorwayId(0),
                items_dark: false,
            },
            arrival: None,
            slide_frames: 0,
        })
    }

    #[test]
    fn the_passage_fade_is_the_doors_phase_and_none_outside_a_fade() {
        assert_eq!(
            passage_fade(passing(Phase::Darkening(FadeTime(3)))),
            Ok(PassageFade::darkening(3))
        );
        assert_eq!(
            passage_fade(passing(Phase::Brightening(FadeTime(3)))),
            Ok(PassageFade::brightening(3))
        );
        assert_eq!(
            passage_fade(passing(Phase::Quieting { asked: false })),
            Ok(None)
        );
        assert_eq!(passage_fade(Doors::Play), Ok(None));
        // A frame of work past the passage's fade is refused.
        assert_eq!(
            passage_fade(passing(Phase::Darkening(FadeTime(14)))),
            Err(LightsFault::FadeSteps)
        );
    }
}
