use super::{
    ACTOR_ROUTINE, BABIES, BABY_CHOICE, BABY_ENTRY, BANK, BODIES, CHOOSE_CRY, COLOURS, CUE_ROAR,
    FACE, HOP, LIFT, LOAD_IMMEDIATE, Lorom, MOVING, Pair, PictureHold, PictureSignal, Place, QUIET,
    RETURN_LONG, ROAR_END, ROAR_START, RUN_LIFT, Reader, SLEEP, STORE_ABSOLUTE, Step, TAKEOFF_END,
    TAKEOFF_START, VERTICAL_SPEED, Why, baby, roar, takeoff,
};
use crate::rom::{Rom, write_test_bytes, write_test_words};

#[test]
fn the_terminal_roar_show_must_lead_to_sleep() {
    let mut image = vec![0; Rom::SIZE];
    let at = Place::new(BANK, ROAR_START);
    let [first, ..] = BODIES;
    let map = first.left;
    let words = [
        FACE, ROAR_END, 11, map, CUE_ROAR, 13, map, 17, map, 19, map, QUIET, 23, map, SLEEP,
    ];
    write_test_words(&mut image, at, &words);
    let read = Reader::new(Lorom::new(&image), "test roar");
    assert!(matches!(
        roar(read).unwrap().0.last(),
        Some(Step::Show {
            hold: PictureHold::Settled,
            ..
        })
    ));

    write_test_words(&mut image, Place::new(BANK, ROAR_END - 2), &[CUE_ROAR]);
    let roar_reader = Reader::new(Lorom::new(&image), "test roar");
    assert_eq!(roar(roar_reader).unwrap_err().why, Why::Layout);
}

#[test]
fn takeoff_reads_signed_motion_and_checks_the_lift_handler() {
    let mut image = vec![0; Rom::SIZE];
    let [first, ..] = BODIES;
    let map = first.left;
    let hop = Pair {
        x: -9_i16,
        y: 11_i16,
    };
    let words = [
        FACE,
        TAKEOFF_END,
        7,
        map,
        HOP,
        hop.x.cast_unsigned(),
        hop.y.cast_unsigned(),
        13,
        map,
        HOP,
        17,
        19,
        23,
        map,
        LIFT,
        27,
        map,
        31,
        map,
        SLEEP,
    ];
    write_test_words(&mut image, Place::new(BANK, TAKEOFF_START), &words);
    let lift_handler = Place::new(BANK, LIFT);
    let speed = -127_i16;
    for (relative, opcode, argument) in [
        (0, LOAD_IMMEDIATE, RUN_LIFT),
        (3, STORE_ABSOLUTE, ACTOR_ROUTINE),
        (6, LOAD_IMMEDIATE, speed.cast_unsigned()),
        (9, STORE_ABSOLUTE, VERTICAL_SPEED),
    ] {
        let at = lift_handler.advance(relative).unwrap();
        let index = Lorom::new(&image).file_offset(at).unwrap();
        write_test_bytes(&mut image, index, &[opcode]);
        write_test_words(&mut image, at.advance(1).unwrap(), &[argument]);
    }
    let return_at = lift_handler.advance(12).unwrap();
    let return_index = Lorom::new(&image).file_offset(return_at).unwrap();
    write_test_bytes(&mut image, return_index, &[RETURN_LONG]);
    let read = Reader::new(Lorom::new(&image), "test takeoff");
    let rows = takeoff(read).unwrap().0;
    assert!(rows.contains(&Step::Signal(PictureSignal::Hop(hop))));
    assert!(rows.contains(&Step::Signal(PictureSignal::Lift(speed))));

    write_test_bytes(&mut image, return_index, &[LOAD_IMMEDIATE]);
    let takeoff_reader = Reader::new(Lorom::new(&image), "test takeoff");
    assert_eq!(takeoff(takeoff_reader).unwrap_err().why, Why::Layout);
}

#[test]
fn a_glow_requires_a_known_colour_source() {
    let mut image = vec![0; Rom::SIZE];
    let at = Place::new(BANK, BABY_ENTRY);
    let [first, ..] = BABIES;
    let map = first.offset;
    let mut words = Vec::new();
    let fidgets = [17, map].repeat(4);
    for _ in 0..2 {
        words.extend([MOVING, BABY_CHOICE]);
        words.extend(&fidgets);
    }
    words.extend([CHOOSE_CRY, BABY_ENTRY, COLOURS, 0]);
    write_test_words(&mut image, at, &words);
    assert_eq!(baby(Lorom::new(&image)).unwrap_err().why, Why::Unknown);
}
