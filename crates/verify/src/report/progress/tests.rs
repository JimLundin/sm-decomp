use super::{MOVIE, Run, cell_frames, from_start, headline, passing, percent, power_on_bar};

fn run(seed: u64, held: u64, power_on: bool) -> Run {
    Run {
        seed,
        held,
        power_on,
    }
}

#[test]
fn frames_that_pass_count_each_frame_once() {
    let runs = [run(10, 15, false), run(20, 10, false), run(40, 5, false)];
    assert_eq!(passing(&runs, 0, 100), 25);
    assert_eq!(passing(&runs, 20, 42), 12);
    assert_eq!(passing(&[run(10, 0, false)], 0, 100), 0);
    assert_eq!(passing(&[], 0, 100), 0);
}

#[test]
fn only_a_run_from_power_on_counts_from_the_start() {
    let seeded = run(10, 50, false);
    assert_eq!(from_start(std::slice::from_ref(&seeded), 100), 0);
    assert_eq!(
        from_start(&[seeded, run(0, 7, true), run(0, 3, true)], 100),
        7
    );
    assert_eq!(from_start(&[run(0, 120, true)], 100), 100);
}

#[test]
fn a_bar_fills_its_share_of_the_total() {
    let filled = |bar: &str| bar.chars().filter(|&cell| cell == '█').count();
    let empty = power_on_bar(0, 15_196, 40);
    assert_eq!((filled(&empty), empty.chars().count()), (0, 40));
    assert_eq!(filled(&power_on_bar(2_136, 15_196, 40)), 5);
    assert!(power_on_bar(2_136, 15_196, 40).starts_with("█████░"));
    assert_eq!(filled(&power_on_bar(1, 15_196, 40)), 1);
    assert_eq!(filled(&power_on_bar(15_195, 15_196, 40)), 39);
    assert_eq!(power_on_bar(15_196, 15_196, 40), "█".repeat(40));
    assert_eq!(filled(&power_on_bar(0, 0, 40)), 0);
}

#[test]
fn the_movies_cells_draw_each_frame_once_in_order() {
    for total in [15_196, MOVIE, 1_000, 7] {
        let mut next = 1;
        for cell in 0..MOVIE {
            let (first, last) = cell_frames(cell, total);
            assert_eq!(first, next, "{total}: cell {cell}");
            next = last.saturating_add(1);
        }
        assert_eq!(next, total.saturating_add(1), "{total}");
    }
    assert_eq!(cell_frames(0, 15_196), (1, 379));
    assert_eq!(cell_frames(39, 15_196), (14_817, 15_196));
}

#[test]
fn the_headline_draws_each_cell_as_most_of_its_frames() {
    let runs = [run(0, 25, true), run(50, 14, false), run(100, 4, false)];
    let drawn = headline(&runs, 400, 25);
    let cells: Vec<char> = drawn.chars().collect();
    assert_eq!(cells.len(), 40);
    assert_eq!(cells.get(..3), Some(&['█', '█', '░'][..]));
    assert_eq!(cells.get(5..7), Some(&['▓', '░'][..]));
    assert_eq!(cells.get(10), Some(&'░'));
    assert_eq!(drawn.chars().filter(|&cell| cell != '░').count(), 3);
    assert_eq!(
        headline(&[run(0, 6, true), run(5, 10, false)], 400, 6)
            .chars()
            .next(),
        Some('█')
    );
    assert_eq!(
        headline(&[run(0, 4, true), run(4, 10, false)], 400, 4)
            .chars()
            .next(),
        Some('▓')
    );
    assert_eq!(headline(&[], 400, 0), "░".repeat(40));
    assert_eq!(
        headline(&[run(0, 5, true), run(5, 5, false)], 400, 5)
            .chars()
            .next(),
        Some('▓')
    );
}

#[test]
fn the_headline_fills_only_when_the_movie_is_whole() {
    let most: Vec<Run> = (0..40).map(|cell| run(cell * 10, 6, false)).collect();
    assert_eq!(headline(&most, 400, 0), format!("░{}", "▓".repeat(39)));
    let mut fewer = most;
    if let Some(third) = fewer.get_mut(3) {
        third.held = 5;
    }
    assert_eq!(headline(&fewer, 400, 0), format!("▓▓▓░{}", "▓".repeat(36)));
    assert_eq!(headline(&[run(0, 400, true)], 400, 400), "█".repeat(40));
}

#[test]
fn percentages_round_down_to_a_tenth() {
    assert_eq!(percent(607, 15_196), "3.9%");
    assert_eq!(percent(5_252, 15_196), "34.5%");
    assert_eq!(percent(0, 15_196), "0.0%");
    assert_eq!(percent(15_196, 15_196), "100.0%");
    assert_eq!(percent(15_195, 15_196), "99.9%");
    assert_eq!(percent(1, 15_196), "0.1%");
    assert_eq!(percent(0, 0), "0.0%");
}
