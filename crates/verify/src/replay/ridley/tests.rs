use super::{Shows, baby, observations, observed, seed, tail_segments};
use actors::bosses::ridley::baby::BabyRoutine;
use actors::bosses::ridley::phase::{FlightPhase, RidleyPhase};
use actors::bosses::ridley::roar::{RidleyLook, RoarFigure};
use actors::bosses::ridley::takeoff::{TakeOffFigure, TimedTakeOffFigure};
use core::num::Wrapping;
use types::Pair;

fn write(wram: &mut [u8], at: usize, value: u16) {
    wram[at..at.saturating_add(2)].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn his_take_off_decodes_from_his_slot_and_his_hovers_word() {
    let mut wram = Vec::from_iter(std::iter::repeat_n(0, 0x10000));
    let slot = 0x0F78 + 2 * 0x40;
    for (at, value) in [
        (slot, 0xE13F),
        (slot + 0x0E, 0x0400),
        (0x201E, 16),
        (0x7806, 0xBF31),
        (0x780a, 0xda7d),
        (0x780c, 7),
    ] {
        write(&mut wram, at, value);
    }
    write(&mut wram, slot + 0x30, 0xA354);
    write(&mut wram, slot + 0x1A, 0xE92F);
    write(&mut wram, slot + 0x1C, 3);
    write(&mut wram, slot + 0x16, 0xEA4F);
    write(&mut wram, slot + 0x04, 0x4000);
    write(&mut wram, slot + 0x34, 0xFEA0);
    write(&mut wram, 0x7800, 5);
    write(&mut wram, 0x2014, 1);
    write(&mut wram, 0x201A, u16::MAX);
    write(&mut wram, 0x201C, u16::MAX);
    let flying = seed(&wram).unwrap().unwrap();
    assert_eq!(
        flying.ribs.beat,
        actors::bosses::ridley::fight::ribs::RibBeat::Wide
    );
    assert_eq!(flying.ribs.remaining.get(), 7);
    assert_eq!(flying.phase, RidleyPhase::InFlight(FlightPhase::TakingOff));
    assert_eq!(flying.look, Some(RidleyLook::TakeOff1));
    assert!(matches!(
        flying.takeoff,
        Some(TakeOffFigure::Timed(shown))
            if shown.figure() == TimedTakeOffFigure::Second && shown.runs() == 2
    ));
    assert_eq!(flying.fraction, Pair { x: 0x40, y: 0 });
    assert_eq!(flying.speed.y, Wrapping(-352));
    assert_eq!(flying.hover_runs.get(), 5);
    for subposition in [slot + 0x04, slot + 0x08] {
        write(&mut wram, subposition, 0x4001);
        assert!(seed(&wram).is_err());
        write(&mut wram, subposition, 0x4000);
    }
    assert!(seed(&wram).is_ok());
    write(&mut wram, slot + 0x1C, 5);
    assert!(seed(&wram).is_err());
}

#[test]
fn ridley_and_the_baby_decode_from_his_slot_and_its_words() {
    let mut wram = Vec::from_iter(std::iter::repeat_n(0, 0x10000));
    let slot = 0x0F78 + 2 * 0x40;
    for (at, value) in [
        (slot, 0xE13F),
        (slot + 0x02, 0x0100),
        (slot + 0x06, 0x0080),
        (slot + 0x0E, 0x0400),
        (slot + 0x16, 0xE983),
        (slot + 0x30, 0xA377),
        (slot + 0x3A, 7),
        (0x7806, 0xBF61 + 16),
        (0x7808, 3),
        (0x780a, 0xda71),
        (0x780c, 1),
        (0x8804, 0x00F0),
        (0x8808, 0x0096),
        (0x201E, 16),
    ] {
        write(&mut wram, at, value);
    }
    let (ridley, seen) = observed(&wram).unwrap().unwrap();
    assert_eq!(
        ridley.ribs,
        actors::bosses::ridley::fight::ribs::FightRibs::PLACED
    );
    assert!(matches!(ridley.phase, RidleyPhase::Waiting { wait } if wait.runs() == 7));
    assert!(matches!(ridley.baby.routine, BabyRoutine::Showing(shown) if shown.runs() == 3));
    assert_eq!(seen, Shows::of(ridley.phase));
    assert_eq!(ridley.curl.get(), 16);
    let tail = tail_segments(&wram, ridley.phase).unwrap();
    assert_eq!(tail, vec![None; 7]);
    assert_eq!(observations(Some((&ridley, seen, &tail))).len(), 29);
    write(&mut wram, 0x201E, 24);
    assert!(seed(&wram).is_err());
    write(&mut wram, 0x201E, 16);
    write(&mut wram, 0x7808, 5);
    assert!(baby(&wram).is_err());
    write(&mut wram, 0x7808, 3);

    write(&mut wram, slot + 0x30, 0xA3DF);
    write(&mut wram, slot + 0x38, 3 * 22);
    write(&mut wram, slot + 0x3A, 1);
    let phase = seed(&wram).unwrap().unwrap().phase;
    assert_eq!(phase, RidleyPhase::BodyFading { sets: 3, runs: 1 });
    write(&mut wram, 0x202C + 6 * 0x14, 0x0120);
    write(&mut wram, 0x202E + 6 * 0x14, 0x0090);
    let tail = tail_segments(&wram, phase).unwrap();
    assert_eq!(
        tail[6],
        Some(Pair {
            x: Wrapping(0x0120),
            y: Wrapping(0x0090),
        })
    );
    assert_eq!(
        tail[0],
        Some(Pair {
            x: Wrapping(0),
            y: Wrapping(0)
        })
    );
    write(&mut wram, slot + 0x38, 3 * 22 + 1);
    assert!(seed(&wram).is_err());

    for (at, value) in [
        (slot + 0x0E, 0),
        (slot + 0x16, 0xE9E9),
        (slot + 0x1A, 0xE6A2),
        (slot + 0x1C, 90),
        (slot + 0x30, 0xA478),
        (slot + 0x3A, 200),
        (0x7804, 1),
        (0x781E, 0x59),
    ] {
        write(&mut wram, at, value);
    }
    let (ridley, seen) = observed(&wram).unwrap().unwrap();
    assert_eq!(ridley.look, Some(RidleyLook::Wide));
    let RidleyPhase::Roaring {
        wait,
        figure: RoarFigure::Timed(shown),
    } = ridley.phase
    else {
        panic!("roaring in his third figure");
    };
    assert_eq!((wait.runs(), shown.runs()), (200, 7));
    assert_eq!(seen, Shows::of(ridley.phase));
    write(&mut wram, slot + 0x1C, 97);
    assert!(seed(&wram).is_err());

    write(&mut wram, slot, 0);
    assert_eq!(seed(&wram).unwrap(), None);
}
