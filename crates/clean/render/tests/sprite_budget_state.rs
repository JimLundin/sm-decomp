use render::budget::{Cursor, InvalidCursor};
use render::budget::{Draw, Pieces, Placing, Rules, SlotsUsed, TableSize, draw, picture_draws};

#[derive(Debug)]
enum SetupError {
    Budget,
    Restore,
    Decode,
    Encode,
    RoundTrip,
}

#[test]
fn the_slots_used_save_and_restore() -> Result<(), SetupError> {
    restore_success(128, 133)?;
    restore_refusal(128, 200)?;
    restore_success(1024, 200)?;
    restore_success(1024, 1088)?;
    restore_refusal(1024, 1089)?;
    Ok(())
}

fn restore_success(size: u16, raw: u16) -> Result<(), SetupError> {
    let rules = Rules {
        slots: TableSize::new(size).ok_or(SetupError::Budget)?,
    };
    let direct = Cursor::restore(rules, raw);
    let saved = format!("used = {raw}\n[rules]\nslots = {size}");
    let decoded = toml::from_str::<Cursor>(&saved);
    let cursor = direct.map_err(|_| SetupError::Restore)?;
    assert_eq!(cursor.rules(), rules);
    assert_eq!(cursor.used().count(), raw);
    assert_eq!(SlotsUsed::restore(rules, raw), Ok(cursor.used()));
    assert_eq!(decoded.map_err(|_| SetupError::Decode)?, cursor);
    let text = toml::to_string(&cursor).map_err(|_| SetupError::Encode)?;
    assert_eq!(
        toml::from_str::<Cursor>(&text).map_err(|_| SetupError::RoundTrip)?,
        cursor
    );
    Ok(())
}

fn restore_refusal(size: u16, raw: u16) -> Result<(), SetupError> {
    let rules = Rules {
        slots: TableSize::new(size).ok_or(SetupError::Budget)?,
    };
    let direct = Cursor::restore(rules, raw);
    let saved = format!("used = {raw}\n[rules]\nslots = {size}");
    let decoded = toml::from_str::<Cursor>(&saved);
    assert_eq!(direct, Err(InvalidCursor { raw }));
    assert_eq!(SlotsUsed::restore(rules, raw), Err(InvalidCursor { raw }));
    assert_eq!(decoded.ok(), None);
    Ok(())
}

#[test]
fn a_set_count_reads_back_and_a_frame_clears_it() {
    let mut used = SlotsUsed::restore(Rules::REFERENCE, 77).unwrap();
    assert_eq!(used.count(), 77);
    used.begin_frame();
    assert_eq!(used, SlotsUsed::NONE);
}

#[test]
fn a_refused_draw_leaves_the_count() {
    let mut used = SlotsUsed::restore(Rules::REFERENCE, TableSize::REFERENCE.reach()).unwrap();
    assert_eq!(draw(Rules::REFERENCE, &mut used, Draw::Lone).ok(), None);
    assert_eq!(used.count(), TableSize::REFERENCE.reach());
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
    let reaches = |pieces| {
        table.can_reach_end(
            SlotsUsed::restore(Rules::REFERENCE, 100).unwrap(),
            Pieces(pieces),
        )
    };
    assert_eq!(
        Vec::from_iter((27..=29).filter(|&pieces| reaches(pieces))),
        [28, 29]
    );
    assert_eq!(
        Some(u16::MAX).filter(|&pieces| table.can_reach_end(
            SlotsUsed::restore(Rules::REFERENCE, table.reach()).unwrap(),
            Pieces(pieces)
        )),
        Some(u16::MAX)
    );
    let small = TableSize::new(16).unwrap();
    assert_eq!(
        Vec::from_iter(
            (15..=16).filter(|&pieces| small.can_reach_end(SlotsUsed::NONE, Pieces(pieces)))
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
    let read = |slots: u16, used: u16| {
        let text = format!("used = {used}\n[rules]\nslots = {slots}");
        toml::from_str::<Cursor>(&text).ok()
    };
    for size in [16, 128, 256, 1024] {
        let slots = TableSize::new(size).unwrap();
        let reach = slots.reach();
        assert_eq!(
            read(size, reach),
            Some(Cursor::restore(Rules { slots }, reach).unwrap())
        );
        assert_eq!(read(size, reach.strict_add(1)), None);
    }
    for invalid in [0, 15, 17, 1040] {
        assert_eq!(read(invalid, 0), None);
    }
}
