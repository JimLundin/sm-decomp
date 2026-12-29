use super::{
    ACTOR_ROUTINE, BABIES, BABY_CHOICE, BABY_ENTRY, BANK, BODIES, CHOOSE_CRY, COLOURS, CUE_ROAR,
    FACE, HOP, LIFT, LOAD_IMMEDIATE, Lorom, MOVING, Pair, PictureHold, PictureSignal, Place, QUIET,
    RETURN_LONG, ROAR_END, ROAR_START, RUN_LIFT, Reader, RidleyPictureShow, RoarPresence, SLEEP,
    STORE_ABSOLUTE, Step, TAKEOFF_END, TAKEOFF_START, VERTICAL_SPEED, Why, baby, roar, takeoff,
};
use crate::rom::{Rom, TestPatch, blank_image, patched_image, test_offset};

#[test]
fn the_terminal_roar_show_must_lead_to_sleep() {
    let at = Place::new(BANK, ROAR_START);
    let [first, ..] = BODIES;
    let map = first.left;
    let words = [
        FACE, ROAR_END, 11, map, CUE_ROAR, 13, map, 17, map, 19, map, QUIET, 23, map, SLEEP,
    ];
    let image = blank_image(Rom::SIZE, &[TestPatch::words(at, &words)]);
    let read = Reader::new(Lorom::new(&image), "test roar");
    assert_eq!(
        roar(read).unwrap().0.last(),
        Some(&Step::Show {
            shows: RidleyPictureShow {
                look: actors::bosses::ridley::roar::RidleyLook::Rest,
                roaring: RoarPresence::Quiet,
            },
            hold: PictureHold::Settled,
        })
    );

    let cued = patched_image(
        &image,
        &[TestPatch::words(
            Place::new(BANK, ROAR_END - 2),
            &[CUE_ROAR],
        )],
    );
    let roar_reader = Reader::new(Lorom::new(&cued), "test roar");
    assert_eq!(roar(roar_reader).unwrap_err().why, Why::Layout);
}

fn handler_op(handler: Place, relative: usize, opcode: u8, argument: u16) -> [TestPatch; 2] {
    let at = handler.advance(relative).unwrap();
    [
        TestPatch::bytes(test_offset(at), &[opcode]),
        TestPatch::words(at.advance(1).unwrap(), &[argument]),
    ]
}

fn takeoff_words(hop: Pair<i16>) -> [u16; 20] {
    let [first, ..] = BODIES;
    let map = first.left;
    [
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
    ]
}

fn takeoff_image(hop: Pair<i16>, speed: i16, return_index: usize) -> Vec<u8> {
    let words = takeoff_words(hop);
    let lift_handler = Place::new(BANK, LIFT);
    let patches: Vec<TestPatch> =
        std::iter::once(TestPatch::words(Place::new(BANK, TAKEOFF_START), &words))
            .chain(
                [
                    handler_op(lift_handler, 0, LOAD_IMMEDIATE, RUN_LIFT),
                    handler_op(lift_handler, 3, STORE_ABSOLUTE, ACTOR_ROUTINE),
                    handler_op(lift_handler, 6, LOAD_IMMEDIATE, speed.cast_unsigned()),
                    handler_op(lift_handler, 9, STORE_ABSOLUTE, VERTICAL_SPEED),
                ]
                .into_iter()
                .flatten(),
            )
            .chain([TestPatch::bytes(return_index, &[RETURN_LONG])])
            .collect();
    blank_image(Rom::SIZE, &patches)
}

#[test]
fn takeoff_reads_signed_motion_and_checks_the_lift_handler() {
    let hop = Pair {
        x: -9_i16,
        y: 11_i16,
    };
    let speed = -127_i16;
    let return_index = test_offset(Place::new(BANK, LIFT).advance(12).unwrap());
    let image = takeoff_image(hop, speed, return_index);
    let read = Reader::new(Lorom::new(&image), "test takeoff");
    let program = takeoff(read).unwrap();
    let rows = program.steps();
    assert_ne!(
        rows.iter()
            .position(|row| row == &Step::Signal(PictureSignal::Hop(hop))),
        None
    );
    assert_ne!(
        rows.iter()
            .position(|row| row == &Step::Signal(PictureSignal::Lift(speed))),
        None
    );

    let unreturned = patched_image(&image, &[TestPatch::bytes(return_index, &[LOAD_IMMEDIATE])]);
    let takeoff_reader = Reader::new(Lorom::new(&unreturned), "test takeoff");
    assert_eq!(takeoff(takeoff_reader).unwrap_err().why, Why::Layout);
}

#[test]
fn a_glow_requires_a_known_colour_source() {
    let at = Place::new(BANK, BABY_ENTRY);
    let [first, ..] = BABIES;
    let map = first.offset;
    let fidgets = [17, map].repeat(4);
    let round: Vec<u16> = [MOVING, BABY_CHOICE].into_iter().chain(fidgets).collect();
    let words: Vec<u16> = round
        .repeat(2)
        .into_iter()
        .chain([CHOOSE_CRY, BABY_ENTRY, COLOURS, 0])
        .collect();
    let image = blank_image(Rom::SIZE, &[TestPatch::words(at, &words)]);
    assert_eq!(baby(Lorom::new(&image)).unwrap_err().why, Why::Unknown);
}
