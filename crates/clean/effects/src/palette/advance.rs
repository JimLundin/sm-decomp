use render::Palette;
use render::colour_effects::{EffectContent, Place, RunningEffect};
use types::program::{Event, clip};

pub(crate) fn finished_frame(places: &mut [Place], content: &EffectContent, palette: &mut Palette) {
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
    let ran = clip::run(running.cursor, effect.program());
    for event in ran.handed {
        match event {
            Event::Show { shows, .. } => {
                palette.lay_from(usize::from(effect.first_colour()), shows);
            }
            Event::Signal(_) | Event::Spawn(_) => {}
        }
    }
    *place = match ran.after {
        Some(cursor) => Place::Running(RunningEffect {
            effect: running.effect,
            cursor,
        }),
        None => Place::Free,
    };
}
