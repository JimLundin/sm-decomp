use render::colour_effects::{EffectContent, Place};
use render::{Colour, Palette};
use types::program::{Event, clip};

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
    let ran = clip::run(running.cursor, effect.program());
    for event in ran.handed {
        match event {
            Event::Show { shows, .. } => write_colours(palette, effect.first_colour(), shows),
            Event::Signal(_) | Event::Spawn(_) => {}
        }
    }
    if let Some(cursor) = ran.after {
        running.cursor = cursor;
    } else {
        *place = Place::Free;
    }
}

fn write_colours(palette: &mut Palette, first_colour: u8, colours: &[Colour]) {
    let targets = palette.0.iter_mut().skip(usize::from(first_colour));
    for (target, colour) in targets.zip(colours) {
        *target = *colour;
    }
}
