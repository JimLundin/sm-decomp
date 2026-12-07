use render::light::{FadeCount, FadeRow, Progress, ScreenLight, fade};

pub const fn fades(light: &mut ScreenLight, count: &mut FadeCount, row: FadeRow) -> Progress {
    let faded = fade(*light, *count, row);
    *light = faded.light;
    *count = faded.count;
    faded.progress
}
