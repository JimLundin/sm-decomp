use render::budget::{Draw, Pieces, Placing, Rules, SlotsUsed, TableSize, draw, picture_draws};
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Saved {
    used: SlotsUsed,
}

#[test]
fn the_slots_used_save_and_restore() {
    let saved = Saved {
        used: SlotsUsed(133),
    };
    let text = toml::to_string(&saved).unwrap();
    assert_eq!(toml::from_str::<Saved>(&text).unwrap(), saved);
}

#[test]
fn a_set_count_reads_back_and_a_frame_clears_it() {
    let mut used = SlotsUsed(77);
    assert_eq!(used.0, 77);
    used.begin_frame();
    assert_eq!(used, SlotsUsed::NONE);
}

#[test]
fn a_refused_draw_leaves_the_count() {
    let mut used = SlotsUsed(TableSize::REFERENCE.reach());
    assert_eq!(draw(Rules::REFERENCE, &mut used, Draw::Lone).ok(), None);
    assert_eq!(used.0, TableSize::REFERENCE.reach());
}

#[test]
fn a_draw_names_its_placing() {
    assert_eq!(Draw::Wrapping(Pieces(3)).placing(), Placing::Wrapping);
    assert_eq!(Draw::Capped(Pieces(0)).placing(), Placing::Capped);
    assert_eq!(Draw::Lone.placing(), Placing::Lone);
}

#[test]
fn a_table_is_a_multiple_of_sixteen_from_16_to_1024() {
    assert_eq!(TableSize::REFERENCE.slots(), 128);
    assert_eq!(TableSize::REFERENCE.reach(), 136);
    assert_eq!(TableSize::new(16).map(TableSize::slots), Some(16));
    assert_eq!(TableSize::new(1024).map(TableSize::reach), Some(1088));
    for refused in [0, 8, 24 + 1, 1040] {
        assert_eq!(
            TableSize::new(refused).map(TableSize::slots),
            None,
            "{refused}"
        );
    }
}

#[test]
fn a_picture_reaches_the_end_from_the_last_slot_on() {
    let table = TableSize::REFERENCE;
    let reaches = |pieces| table.can_reach_end(SlotsUsed(100), Pieces(pieces));
    assert_eq!(
        Vec::from_iter((27..=29).filter(|&pieces| reaches(pieces))),
        [28, 29]
    );
    assert_eq!(
        Some(u16::MAX)
            .filter(|&pieces| table.can_reach_end(SlotsUsed(table.reach()), Pieces(pieces))),
        Some(u16::MAX)
    );
    let small = TableSize::new(16).unwrap();
    assert_eq!(
        Vec::from_iter(
            (15..=16).filter(|&pieces| small.can_reach_end(SlotsUsed(0), Pieces(pieces)))
        ),
        [16]
    );
}

#[test]
fn a_picture_s_lone_pieces_each_take_a_lone_draw() {
    let pieces = [
        Placing::Capped,
        Placing::Capped,
        Placing::Lone,
        Placing::Capped,
    ];
    let capped = Placing::Capped;
    let runs = picture_draws(capped, pieces.into(), |&kind| kind == Placing::Lone);
    let draws: Vec<Draw> = runs.unwrap().into_iter().map(|run| run.draw).collect();
    assert_eq!(
        draws,
        [Draw::Capped(Pieces(2)), Draw::Lone, Draw::Capped(Pieces(1))]
    );
    let lone_runs = picture_draws(Placing::Lone, pieces.into(), |&kind| kind == Placing::Lone);
    let lone = lone_runs.unwrap();
    assert_eq!(
        lone.iter()
            .position(|run| run.draw != Draw::Lone || run.pieces.len() != 1),
        None
    );
}

#[test]
fn a_saved_cursor_is_checked_against_its_own_table() {
    use render::budget::Cursor;
    let read = |slots: u16, used: u16| {
        let text = format!("used = {used}\n[rules]\nslots = {slots}");
        toml::from_str::<Cursor>(&text).ok()
    };
    for size in [16, 128, 256, 1024] {
        let slots = TableSize::new(size).unwrap();
        let reach = slots.reach();
        assert_eq!(
            read(size, reach),
            Some(Cursor {
                rules: Rules { slots },
                used: SlotsUsed(reach)
            })
        );
        assert_eq!(read(size, reach.strict_add(1)), None);
    }
    for invalid in [0, 15, 17, 1040] {
        assert_eq!(read(invalid, 0), None);
    }
}
