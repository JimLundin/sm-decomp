//! One finished frame's advance of every running effect (Spec: `SampleShows`,
//! `AfterTheLastSample`).

use types::colour_effects::{
    ColourEffect, ColourSample, EffectContent, EffectEnd, Place, RunningEffect,
};
use types::{Colour, Palette};

/// What a running effect does on one finished frame.
enum Step<'a> {
    /// Spec: `SampleShows`. Its sample still holds: one frame fewer left, and nothing written.
    Hold { frames_left: u16 },
    /// Spec: `SampleShows`, `AfterTheLastSample`. It writes this sample, the `samples_shown`th
    /// since it started or last started over.
    Show {
        sample: &'a ColourSample,
        samples_shown: u16,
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
    match step(*running, effect) {
        Step::Hold { frames_left } => running.frames_left = frames_left,
        Step::Show {
            sample,
            samples_shown,
        } => {
            write_colours(palette, effect.first_colour(), sample.colours());
            running.samples_shown = samples_shown;
            running.frames_left = sample.duration().get().saturating_sub(1);
        }
        Step::End => *place = Place::Free,
    }
}

/// The step of a running effect: hold while frames are left, else show the next sample, else,
/// after the last, start over or end.
fn step(running: RunningEffect, effect: &ColourEffect) -> Step<'_> {
    if let Some(frames_left) = running.frames_left.checked_sub(1) {
        return Step::Hold { frames_left };
    }
    match (effect.sample_after(running.samples_shown), effect.end()) {
        (Some(sample), _) => Step::Show {
            sample,
            samples_shown: running.samples_shown.saturating_add(1),
        },
        (None, EffectEnd::StartsOver) => Step::Show {
            sample: effect.first_sample(),
            samples_shown: 1,
        },
        (None, EffectEnd::Ends) => Step::End,
    }
}

/// Writes colours to consecutive palette numbers from `first_colour` on; the content's bounds
/// keep every one of them on the screen.
fn write_colours(palette: &mut Palette, first_colour: u8, colours: &[Colour]) {
    let targets = palette.0.iter_mut().skip(usize::from(first_colour));
    for (target, colour) in targets.zip(colours) {
        *target = *colour;
    }
}
