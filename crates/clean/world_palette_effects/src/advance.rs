//! One finished frame's advance of every running effect (Spec: `SampleShows`,
//! `AfterTheLastSample`).

use types::colour_effects::{ColourEffect, ColourSample, EffectContent, EffectEnd, Place};
use types::{Colour, Palette};

/// What a running effect does on one finished frame.
enum Step<'a> {
    /// Spec: `SampleShows`. Its sample still holds: one frame fewer, and nothing written.
    Hold { frames_held: u16 },
    /// Spec: `SampleShows`, `AfterTheLastSample`. It writes this sample, the `samples_shown`th
    /// since it started or last started over.
    Show {
        sample: &'a ColourSample,
        samples_shown: usize,
    },
    /// Spec: `AfterTheLastSample`. It ends and frees its place, writing nothing.
    End,
}

/// Advances the places in order from place 1, so where two effects write the same colour on one
/// frame, the later place's write shows.
pub fn finished_frame(places: &mut [Place], content: &EffectContent, palette: &mut Palette) {
    for place in places {
        advance_place(place, content, palette);
    }
}

/// Advances one place: a free place, or one whose effect the content lacks (refused before any
/// advance by `RefusedInput`), does nothing.
fn advance_place(place: &mut Place, content: &EffectContent, palette: &mut Palette) {
    let Place::Running(running) = place else {
        return;
    };
    let Some(effect) = content.get(&running.effect) else {
        return;
    };
    match step(running.samples_shown, running.frames_held, effect) {
        Step::Hold { frames_held } => running.frames_held = frames_held,
        Step::Show {
            sample,
            samples_shown,
        } => {
            write_colours(palette, effect.first_colour, &sample.colours);
            running.samples_shown = samples_shown;
            running.frames_held = sample.duration.frames().saturating_sub(1);
        }
        Step::End => *place = Place::Free,
    }
}

/// The step of an effect with `samples_shown` shown and `frames_held` left: hold while frames
/// are held, else show the next sample, else, after the last, start over or end.
fn step(samples_shown: usize, frames_held: u16, effect: &ColourEffect) -> Step<'_> {
    if let Some(frames_held) = frames_held.checked_sub(1) {
        return Step::Hold { frames_held };
    }
    let next = if samples_shown < effect.samples.len() {
        samples_shown
    } else {
        match effect.end {
            EffectEnd::StartsOver => 0,
            EffectEnd::Ends => return Step::End,
        }
    };
    // An effect without samples is refused by the importer; with none to show, it ends.
    effect
        .samples
        .get(next)
        .map_or(Step::End, |sample| Step::Show {
            sample,
            samples_shown: next.saturating_add(1),
        })
}

/// Writes colours to consecutive palette numbers from `first_colour` on.
fn write_colours(palette: &mut Palette, first_colour: u8, colours: &[Colour]) {
    let targets = palette.0.iter_mut().skip(usize::from(first_colour));
    for (target, colour) in targets.zip(colours) {
        *target = *colour;
    }
}
