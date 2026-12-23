use super::{RoarActivity, Shows, actual, expected, presentation, seed, tail_segments};
use crate::replay::compare::Observation;
use crate::replay::tests::write_word;
use actors::bosses::ridley::baby::BabyFigure;
use actors::bosses::ridley::flyby::FlybyZoom;
use actors::bosses::ridley::phase::{FlightPhase, RidleyPhase};
use actors::bosses::ridley::picture_program::{
    PictureHold, PictureProgramKind, PictureProgress, RidleyPicture, RidleyPictures,
};
use actors::bosses::ridley::roar::RidleyLook;
use actors::bosses::ridley::waking::RidleyContent;
use core::num::Wrapping;
use types::Pair;
use types::program::{Frames, Step};

#[path = "../../../../clean/actors/tests/ridley_content/mod.rs"]
mod ridley_content;
#[path = "../../../../clean/actors/tests/ridley_fixture/mod.rs"]
mod ridley_fixture;

fn content() -> RidleyContent {
    let position = Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    };
    ridley_content::basic_content(position, position, FlybyZoom::new(256).unwrap())
}

#[test]
fn his_take_off_decodes_from_his_slot_and_his_hovers_word() {
    let mut takeoff = ridley_fixture::rows(PictureProgramKind::Takeoff);
    let Step::Show { hold, .. } = &mut takeoff.steps_mut()[2] else {
        panic!("second takeoff show");
    };
    *hold = PictureHold::Timed(Frames::of::<300>());
    let content = RidleyContent {
        pictures: RidleyPictures::new(ridley_fixture::rows(PictureProgramKind::Roar), takeoff)
            .unwrap(),
        ..content()
    };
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
        write_word(&mut wram, at, value);
    }
    write_word(&mut wram, slot + 0x30, 0xA354);
    write_word(&mut wram, slot + 0x1A, 0xE92F);
    write_word(&mut wram, slot + 0x1C, 299);
    write_word(&mut wram, slot + 0x16, 0xEA4F);
    write_word(&mut wram, slot + 0x04, 0x4000);
    write_word(&mut wram, slot + 0x34, 0xFEA0);
    write_word(&mut wram, 0x7800, 5);
    write_word(&mut wram, 0x2014, 1);
    write_word(&mut wram, 0x201A, u16::MAX);
    write_word(&mut wram, 0x201C, u16::MAX);
    let flying = seed(&wram, &content).unwrap().unwrap();
    assert_eq!(
        flying.ribs.beat,
        actors::bosses::ridley::fight::ribs::RibBeat::Wide
    );
    assert_eq!(flying.ribs.remaining.get(), 7);
    assert_eq!(flying.phase, RidleyPhase::InFlight(FlightPhase::TakingOff));
    assert_eq!(flying.look(&content), Some(RidleyLook::TakeOff1));
    assert!(matches!(
        flying.picture,
        Some(RidleyPicture {
            program: PictureProgramKind::Takeoff,
            progress: PictureProgress::Timed(cursor),
        }) if cursor.hold.get() == 299
    ));
    let fields = expected(&wram, &content).unwrap();
    assert!(
        fields.contains(&Observation::encoded("ridley.takeoff.figure", &Some(2_usize)).unwrap())
    );
    assert!(fields.contains(&Observation::quantity("ridley.takeoff.runs", 2)));
    assert_eq!(flying.fraction, Pair { x: 0x40, y: 0 });
    assert_eq!(flying.speed.y, Wrapping(-352));
    assert_eq!(flying.hover_runs.get(), 5);
    for subposition in [slot + 0x04, slot + 0x08] {
        write_word(&mut wram, subposition, 0x4001);
        assert!(seed(&wram, &content).is_err());
        write_word(&mut wram, subposition, 0x4000);
    }
    assert!(seed(&wram, &content).is_ok());
    write_word(&mut wram, slot + 0x1C, 301);
    assert!(seed(&wram, &content).is_err());
}

#[test]
fn ridley_and_the_baby_decode_from_his_slot_and_its_words() {
    let content = content();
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
        write_word(&mut wram, at, value);
    }
    let ridley = seed(&wram, &content).unwrap().unwrap();
    let seen = presentation(&wram, 2, ridley.phase, &content).unwrap();
    assert_eq!(
        ridley.ribs,
        actors::bosses::ridley::fight::ribs::FightRibs::PLACED
    );
    assert!(matches!(ridley.phase, RidleyPhase::Waiting { wait } if wait.runs() == 7));
    assert_eq!(
        ridley.baby.showing(&content.baby_program).unwrap().figure,
        BabyFigure::Glow(2)
    );
    assert_eq!(ridley.baby.cursor.unwrap().hold.get(), 2);
    assert_eq!(seen.flags, Shows::of(&ridley, &content));
    assert_eq!(ridley.curl.get(), 16);
    let tail = tail_segments(&wram, ridley.phase).unwrap();
    assert_eq!(tail, vec![None; 7]);
    let fields = expected(&wram, &content).unwrap();
    assert_eq!(fields.len(), 29);
    assert!(fields.contains(
        &Observation::encoded("ridley.baby.routine", &Some(BabyFigure::Glow(2))).unwrap()
    ));
    assert!(fields.contains(&Observation::quantity("ridley.baby.runs", 3)));
    write_word(&mut wram, 0x201E, 24);
    assert!(seed(&wram, &content).is_err());
    write_word(&mut wram, 0x201E, 16);
    write_word(&mut wram, 0x7808, 5);
    assert!(seed(&wram, &content).is_err());
    write_word(&mut wram, 0x7808, 3);

    check_fading_tail(&mut wram, slot, &content);

    check_roar_and_removal(&mut wram, slot, &content);
}

fn check_roar_and_removal(wram: &mut [u8], slot: usize, content: &RidleyContent) {
    for (at, value) in [
        (slot.strict_add(0x0E), 0),
        (slot.strict_add(0x16), 0xE9E9),
        (slot.strict_add(0x1A), 0xE6A2),
        (slot.strict_add(0x1C), 90),
        (slot.strict_add(0x30), 0xA478),
        (slot.strict_add(0x3A), 200),
        (0x7804, 1),
        (0x781E, 0x59),
    ] {
        write_word(wram, at, value);
    }
    let ridley = seed(wram, content).unwrap().unwrap();
    let seen = presentation(wram, 2, ridley.phase, content).unwrap();
    assert_eq!(ridley.look(content), Some(RidleyLook::Wide));
    assert!(matches!(ridley.phase, RidleyPhase::Roaring { wait } if wait.runs() == 200));
    assert!(matches!(
        ridley.picture,
        Some(RidleyPicture {
            program: PictureProgramKind::Roar,
            progress: PictureProgress::Timed(cursor),
        }) if cursor.hold.get() == 90
    ));
    assert_eq!(seen.flags, Shows::of(&ridley, content));
    assert_eq!(seen.picture.unwrap().runs, Some(7));
    write_word(wram, slot.strict_add(0x1C), 97);
    assert!(seed(wram, content).is_err());

    write_word(wram, slot.strict_add(0x1C), 90);
    write_word(wram, slot.strict_add(0x16), 0xE983);
    write_word(wram, 0x781E, 0);
    let fields = expected(wram, content).unwrap();
    assert!(
        fields.contains(&Observation::encoded("ridley.look", &Some(RidleyLook::Rest)).unwrap())
    );
    assert!(
        fields.contains(&Observation::encoded("ridley.roaring", &RoarActivity::Quiet).unwrap())
    );
    let actual_fields = actual(Some(&ridley), content).unwrap();
    assert!(
        actual_fields
            .contains(&Observation::encoded("ridley.look", &Some(RidleyLook::Wide)).unwrap())
    );
    assert!(
        actual_fields
            .contains(&Observation::encoded("ridley.roaring", &RoarActivity::Roaring).unwrap())
    );

    write_word(wram, slot.strict_add(0x1A), 0xE6AC);
    write_word(wram, slot.strict_add(0x1C), u16::MAX);
    let seeded_ridley = seed(wram, content).unwrap().unwrap();
    assert_eq!(
        seeded_ridley.picture,
        Some(RidleyPicture {
            program: PictureProgramKind::Roar,
            progress: PictureProgress::Settled,
        })
    );
    let expected_fields = expected(wram, content).unwrap();
    assert!(
        expected_fields.contains(&Observation::encoded("ridley.figure", &Some(5_usize)).unwrap())
    );
    assert!(expected_fields.contains(&Observation::quantity("ridley.figure.runs", 0)));

    write_word(wram, slot, 0);
    assert_eq!(seed(wram, content).unwrap(), None);
}

fn check_fading_tail(wram: &mut [u8], slot: usize, content: &RidleyContent) {
    write_word(wram, slot.checked_add(0x30).unwrap(), 0xA3DF);
    write_word(wram, slot.checked_add(0x38).unwrap(), 3 * 22);
    write_word(wram, slot.checked_add(0x3A).unwrap(), 1);
    let phase = seed(wram, content).unwrap().unwrap().phase;
    assert_eq!(phase, RidleyPhase::BodyFading { sets: 3, runs: 1 });
    write_word(wram, 0x202C + 6 * 0x14, 0x0120);
    write_word(wram, 0x202E + 6 * 0x14, 0x0090);
    let tail = tail_segments(wram, phase).unwrap();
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
    write_word(wram, slot.checked_add(0x38).unwrap(), 3 * 22 + 1);
    assert!(seed(wram, content).is_err());
}
