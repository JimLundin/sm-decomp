use super::*;

fn change_word(rom: &[u8], at: u16, value: u16) -> Result<Scene, Refused> {
    let offset = Lorom::new(rom)
        .file_offset(Place::new(PROGRAM_BANK, at))
        .unwrap();
    let mut changed = rom.to_vec();
    changed[offset..]
        .first_chunk_mut::<2>()
        .unwrap()
        .copy_from_slice(&value.to_le_bytes());
    load(Lorom::new(&changed))
}

#[test]
fn each_picture_list_checks_its_own_shows_and_back_edge() {
    let Some(path) = std::env::var_os("SM_ROM") else {
        return;
    };
    let rom = std::fs::read(path).unwrap();
    let scene = load(Lorom::new(&rom)).unwrap();
    for span in [BRAIN, RETURN, RING, SMALL, LARGE] {
        assert!(change_word(&rom, span.start, 0).is_err());
        assert!(change_word(&rom, span.start + 2, 0).is_err());
        assert!(change_word(&rom, span.end - 4, 0xffff).is_err());
        assert!(change_word(&rom, span.end - 2, span.end - 4).is_err());
    }
    for start in [BRAIN.start, RETURN.start] {
        assert_eq!(
            change_word(&rom, start, 1),
            Err(Refused::new("flashback returning brain", Why::Layout))
        );
    }
    assert!(change_word(&rom, RING.end - 2, RING.start).is_err());
    let rows = &scene.programs.ring.0;
    let Step::Goto(first) = rows.last().unwrap() else {
        panic!("missing movement loop")
    };
    assert!(matches!(
        rows[first.0],
        Step::Show {
            shows: RingLook {
                motion: RingMotion::Moving,
                ..
            },
            ..
        }
    ));
    assert!(matches!(
        rows[first.0 - 1],
        Step::Show {
            shows: RingLook {
                motion: RingMotion::Forming,
                ..
            },
            ..
        }
    ));
    for burst in [scene.programs.small_burst, scene.programs.large_burst] {
        assert!(matches!(
            burst.0.as_slice(),
            [
                Step::Show { shows: Some(_), .. },
                ..,
                Step::Show { shows: None, .. },
                Step::Goto(StepIndex(0))
            ]
        ));
    }
}
