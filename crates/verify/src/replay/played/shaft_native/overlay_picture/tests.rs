use super::{ALTERNATE, EMPTY, ENTRY, FIGURE, HIDDEN, HOLD, LOOP, OPENING, WHOLE, seed};
use crate::replay::played::{
    Run, open_rows, ordinary, read_lock, rows::Playback, seed_controller, tests::sources, witnesses,
};
use crate::replay::result::Outcome;
use crate::source::{self, ENEMY_DATA, SlotField};
use actors::shaft::{look::FigureId, overlay::OverlayProgram};
use game::production::RoomAdmission;
use types::program::{At, Frames, StepIndex, clip};

fn put(wram: &mut [u8], field: SlotField, value: u16) {
    let word = ENEMY_DATA.word(field, 0).unwrap();
    let index = usize::from(word.offset);
    wram.get_mut(index..index.saturating_add(2))
        .unwrap()
        .copy_from_slice(&value.to_le_bytes());
}

#[test]
fn overlay_seed_checks_fresh_and_held_native_pictures() -> Result<(), Outcome> {
    let mut wram = [0_u8; 0x2000];
    let program = OverlayProgram::new(FigureId(1), Frames::of::<3>());
    assert_eq!(seed(&wram, &program)?, None);

    check_fresh(&mut wram, &program)?;
    check_held(&mut wram, &program)?;
    check_refused(&mut wram, &program);

    put(&mut wram, source::ENEMY_PROPERTIES, HIDDEN);
    let retired = super::observed(&wram, super::slot(&wram)?.unwrap())?;
    assert_eq!(retired.cursor, None);
    assert_eq!(retired.figure, None);
    Ok(())
}

fn check_fresh(wram: &mut [u8], program: &OverlayProgram) -> Result<(), Outcome> {
    let [phase_field, ..] = source::ENEMY_AI_VARIABLES;
    put(wram, source::ENEMY_SPECIES, 0xe23f);
    put(wram, source::ENEMY_PARAMETER_1, 2);
    put(wram, phase_field, OPENING);
    put(wram, source::ENEMY_INSTRUCTION, ENTRY);
    put(wram, source::ENEMY_INSTRUCTION_TIMER, 1);
    put(wram, source::ENEMY_SPRITEMAP, EMPTY);
    let fresh = seed(wram, program)?.unwrap();
    assert_eq!(fresh.picture, Some(clip::START));
    assert_eq!(fresh.figure(program), None);
    Ok(())
}

fn check_held(wram: &mut [u8], program: &OverlayProgram) -> Result<(), Outcome> {
    put(wram, source::ENEMY_INSTRUCTION, LOOP);
    put(wram, source::ENEMY_INSTRUCTION_TIMER, 2);
    put(wram, source::ENEMY_SPRITEMAP, WHOLE);
    put(wram, source::ENEMY_FRAME_COUNTER, 17);
    put(wram, source::ENEMY_X_POS, 24);
    let held = seed(wram, program)?.unwrap();
    assert_eq!(held.clock.count, 17);
    assert_eq!(held.picture.unwrap().at, At::On(StepIndex(0)));
    assert_eq!(held.picture.unwrap().hold, Frames::of::<2>());
    assert_eq!(held.figure(program).unwrap().anchor.x.0, 24);
    Ok(())
}

fn check_refused(wram: &mut [u8], program: &OverlayProgram) {
    put(wram, source::ENEMY_SPRITEMAP, ALTERNATE);
    assert_eq!(
        seed(wram, program).err(),
        Some(Outcome::Unsupported {
            cut: None,
            dependency: "shaft overlay picture at seed".into(),
        })
    );
    put(wram, source::ENEMY_SPRITEMAP, WHOLE);
    put(wram, source::ENEMY_INSTRUCTION_TIMER, 4);
    assert_eq!(
        seed(wram, program).err(),
        Some(Outcome::Unsupported {
            cut: None,
            dependency: "shaft overlay picture at seed".into(),
        })
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn authored_overlay_changes_fail_at_the_first_production_show() -> Result<(), Outcome> {
    let sources = sources();
    let lock = read_lock(&sources)?;
    let content = std::rc::Rc::new(ordinary::Content::load(&sources.rom)?);
    let witnesses = witnesses::indexed()?;
    let checks = OverlayCheck::cases();
    for check in checks {
        let field = check.expected_field.label();
        let mut rows = open_rows(&sources, &lock, super::super::HALL)?;
        let seed = rows.record(0)?;
        let controller = seed_controller(&seed)?;
        let seeded = Run::from_record(&seed, &content, &witnesses)?;
        let changed = game::production::played::Content {
            overlay_program: check.program,
            ..seeded.played.content().clone()
        };
        let played = RoomAdmission::new(changed, seeded.played.rules().clone()).unwrap();
        let room = RoomAdmission::into_room(seeded.production).unwrap();
        let production = played.admit(room).unwrap();
        let mut run = Run {
            production,
            played,
            ..seeded
        };

        let outcome = rows.replay(
            Playback::new(seed, controller, 1..=240),
            (),
            |(), turn, _| turn.advance(&mut run).map(|_| ()),
        );
        assert_eq!(
            outcome,
            Err(Outcome::Difference {
                cut: 239,
                field: field.into(),
            })
        );
    }
    Ok(())
}

struct OverlayCheck {
    program: OverlayProgram,
    expected_field: OverlayField,
}

impl OverlayCheck {
    fn cases() -> [Self; 2] {
        [
            Self {
                program: OverlayProgram::new(FigureId(1), Frames::of::<3>()),
                expected_field: OverlayField::Hold,
            },
            Self {
                program: OverlayProgram::new(FigureId(2), Frames::ONE),
                expected_field: OverlayField::Figure,
            },
        ]
    }
}

enum OverlayField {
    Hold,
    Figure,
}

impl OverlayField {
    fn label(&self) -> &str {
        match self {
            Self::Hold => HOLD,
            Self::Figure => FIGURE,
        }
    }
}
