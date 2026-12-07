use render::colour_effects::{
    ColourEffect, ColourSample, EffectContent, EffectEnd, Place, RunningEffect,
};
use render::{Colour, Palette};

enum Step<'a> {
    Hold {
        frames_left: u16,
    },
    Show {
        sample: &'a ColourSample,
        samples_shown: u16,
    },
    End,
}

pub fn finished_frame(places: &mut [Place], content: &EffectContent, palette: &mut Palette) {
    for place in places {
        advance_place(place, content, palette);
    }
}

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

fn write_colours(palette: &mut Palette, first_colour: u8, colours: &[Colour]) {
    let targets = palette.0.iter_mut().skip(usize::from(first_colour));
    for (target, colour) in targets.zip(colours) {
        *target = *colour;
    }
}
