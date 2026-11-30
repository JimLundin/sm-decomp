//! Spec: `LightFades`, one test for each of its arms.

use super::*;

fn level(number: u8) -> Level {
    Level::new(number).unwrap()
}

fn count(frames: u16) -> FadeCount {
    FadeCount::new(frames).unwrap()
}

fn row(way: Way, pace: Pace, from_blank: FromBlank, at_end: AtEnd) -> FadeRow {
    FadeRow {
        way,
        step: Levels::ONE,
        pace,
        from_blank,
        at_end,
    }
}

fn every_frame(way: Way, at_end: AtEnd) -> FadeRow {
    row(way, Pace::EVERY_FRAME, FromBlank::AtItsLevel, at_end)
}

fn paced(way: Way, restart: u16, due: Due, at_end: AtEnd) -> FadeRow {
    let pace = Pace {
        restart: count(restart),
        due,
    };
    row(way, pace, FromBlank::AtItsLevel, at_end)
}

fn fading(light: ScreenLight, frames: u16, progress: Progress) -> Fading {
    Fading {
        light,
        count: count(frames),
        progress,
    }
}

#[test]
fn a_fade_begins_at_its_restart() {
    let fade_row = paced(Way::Brighten, 7, Due::AtZero, AtEnd::AwaitsEndLight);
    assert_eq!(fade_row.begins(), count(7));
    assert_eq!(
        every_frame(Way::Darken, AtEnd::Settles).begins(),
        FadeCount::ZERO
    );
}

#[test]
fn a_count_above_the_due_count_counts_down() {
    let lit = ScreenLight::Lit(level(6));
    let at_zero = paced(Way::Brighten, 3, Due::AtZero, AtEnd::Settles);
    assert_eq!(
        fade(lit, count(1), at_zero),
        fading(lit, 0, Progress::Going)
    );
    let at_one = paced(Way::Darken, 2, Due::AtOne, AtEnd::Settles);
    assert_eq!(fade(lit, count(2), at_one), fading(lit, 1, Progress::Going));
    let awaiting = paced(Way::Brighten, 3, Due::AtZero, AtEnd::AwaitsEndLight);
    assert_eq!(
        fade(lit, count(3), awaiting),
        fading(lit, 2, Progress::Going)
    );
}

#[test]
fn a_count_down_at_the_end_light_ends_a_fade_awaiting_it() {
    let awaiting = paced(Way::Brighten, 3, Due::AtZero, AtEnd::AwaitsEndLight);
    assert_eq!(
        fade(ScreenLight::FULL, count(2), awaiting),
        fading(ScreenLight::FULL, 0, Progress::Done)
    );
}

#[test]
fn a_due_count_steps_from_the_level_read() {
    let blank = ScreenLight::Blank(level(5));
    let at_its_level = paced(Way::Brighten, 3, Due::AtZero, AtEnd::Settles);
    assert_eq!(
        fade(blank, FadeCount::ZERO, at_its_level),
        fading(ScreenLight::Lit(level(6)), 3, Progress::Going)
    );
    let as_black = FadeRow {
        from_blank: FromBlank::AsBlack,
        ..at_its_level
    };
    assert_eq!(
        fade(blank, FadeCount::ZERO, as_black),
        fading(ScreenLight::Lit(level(1)), 3, Progress::Going)
    );
    let at_one = paced(Way::Darken, 2, Due::AtOne, AtEnd::Settles);
    let lit = ScreenLight::Lit(level(5));
    for frames in [0, 1] {
        assert_eq!(
            fade(lit, count(frames), at_one),
            fading(ScreenLight::Lit(level(4)), 2, Progress::Going)
        );
    }
}

#[test]
fn a_step_short_of_the_end_shows_lit() {
    let three = Levels::new(3).unwrap();
    let brightens = FadeRow {
        step: three,
        ..every_frame(Way::Brighten, AtEnd::Settles)
    };
    assert_eq!(
        fade(ScreenLight::Lit(level(11)), FadeCount::ZERO, brightens),
        fading(ScreenLight::Lit(level(14)), 0, Progress::Going)
    );
    let darkens = FadeRow {
        step: three,
        ..every_frame(Way::Darken, AtEnd::Settles)
    };
    assert_eq!(
        fade(ScreenLight::Lit(level(4)), FadeCount::ZERO, darkens),
        fading(ScreenLight::Lit(level(1)), 0, Progress::Going)
    );
}

#[test]
fn a_step_that_reaches_the_end_shows_the_end_light() {
    let four = Levels::new(4).unwrap();
    let brightens = FadeRow {
        step: four,
        ..every_frame(Way::Brighten, AtEnd::Settles)
    };
    assert_eq!(
        fade(ScreenLight::Lit(level(13)), FadeCount::ZERO, brightens),
        fading(ScreenLight::FULL, 0, Progress::Done)
    );
    let darkens = FadeRow {
        step: four,
        ..every_frame(Way::Darken, AtEnd::AwaitsEndLight)
    };
    assert_eq!(
        fade(ScreenLight::Lit(level(4)), FadeCount::ZERO, darkens),
        fading(ScreenLight::BLACK, 0, Progress::Done)
    );
    let keeping = paced(Way::Brighten, 1, Due::AtZero, AtEnd::SettlesKeepingCount);
    assert_eq!(
        fade(ScreenLight::Lit(level(14)), FadeCount::ZERO, keeping),
        fading(ScreenLight::FULL, 1, Progress::Done)
    );
}

#[test]
fn a_step_reading_the_end_level_settles() {
    let blank_full = ScreenLight::Blank(Level::FULL);
    let settles = every_frame(Way::Brighten, AtEnd::Settles);
    assert_eq!(
        fade(blank_full, FadeCount::ZERO, settles),
        fading(ScreenLight::FULL, 0, Progress::Done)
    );
    let keeping = paced(Way::Darken, 1, Due::AtZero, AtEnd::SettlesKeepingCount);
    assert_eq!(
        fade(ScreenLight::Lit(Level::BLACK), FadeCount::ZERO, keeping),
        fading(ScreenLight::BLACK, 1, Progress::Done)
    );
}

#[test]
fn a_step_reading_the_end_level_awaits_the_end_light() {
    let awaiting = paced(Way::Brighten, 3, Due::AtZero, AtEnd::AwaitsEndLight);
    assert_eq!(
        fade(ScreenLight::FULL, FadeCount::ZERO, awaiting),
        fading(ScreenLight::FULL, 0, Progress::Done)
    );
    let blank_full = ScreenLight::Blank(Level::FULL);
    assert_eq!(
        fade(blank_full, FadeCount::ZERO, awaiting),
        fading(blank_full, 3, Progress::Going)
    );
}

#[test]
fn a_step_at_black_leaves_the_count_one_less() {
    let left_at_black = paced(Way::Darken, 2, Due::AtOne, AtEnd::CountLeftAtBlack);
    let lit_black = ScreenLight::Lit(Level::BLACK);
    assert_eq!(
        fade(lit_black, FadeCount::ONE, left_at_black),
        fading(lit_black, 0, Progress::Done)
    );
    assert_eq!(
        fade(lit_black, FadeCount::ZERO, left_at_black),
        fading(lit_black, 255, Progress::Done)
    );
}
