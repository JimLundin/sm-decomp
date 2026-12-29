use render::Palette;
use render::colour_effects::{ColourEffect, EffectContent, Place, RunningEffect};
use types::program::{Event, clip};

pub(crate) fn finished_frame(places: &mut [Place], content: &EffectContent, palette: &mut Palette) {
    for place in places {
        advance_place(place, content, palette);
    }
}

fn advance_place(place: &mut Place, content: &EffectContent, palette: &mut Palette) {
    if let Some(next) = advanced(place, content, palette) {
        *place = next;
    }
}

fn advanced(place: &Place, content: &EffectContent, palette: &mut Palette) -> Option<Place> {
    match place {
        Place::Running(running) => content
            .get(&running.effect)
            .map(|effect| run_place(running, effect, palette)),
        Place::Free => None,
    }
}

fn run_place(running: &RunningEffect, effect: &ColourEffect, palette: &mut Palette) -> Place {
    let ran = clip::run(running.cursor, effect.program());

    for event in ran.handed {
        match event {
            Event::Show { shows, .. } => {
                palette.lay_from(usize::from(effect.first_colour()), shows);
            }
            Event::Signal(_) | Event::Spawn(_) => {}
        }
    }
    match ran.after {
        Some(cursor) => Place::Running(RunningEffect {
            effect: running.effect,
            cursor,
        }),
        None => Place::Free,
    }
}
