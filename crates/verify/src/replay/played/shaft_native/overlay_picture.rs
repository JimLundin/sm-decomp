use crate::replay::{ceres, compare::Observation, data_failure, result::Outcome};
use crate::source::{
    ENEMY_AI_VARIABLES, ENEMY_FRAME_COUNTER, ENEMY_INSTRUCTION, ENEMY_INSTRUCTION_TIMER,
    ENEMY_PROPERTIES, ENEMY_SHAKE_TIMER, ENEMY_SPRITEMAP,
};
use actors::clock::ActorClock;
use actors::shaft::{
    look::FigureId,
    overlay::{OverlayFigure, OverlayProgram, OverlayTurn, ShaftOverlay, ShaftOverlayPhase},
};
use game::production::played::station;
use types::program::{At, Cursor, Frames, StepIndex};

const FIRST_ROW: StepIndex = StepIndex(0);
const ENTRY: u16 = 0xf610;
const LOOP: u16 = 0xf616;
const EMPTY: u16 = 0x804d;
const WHOLE: u16 = 0xf921;
const ALTERNATE: u16 = 0xf95f;
const HIDDEN: u16 = 0x0100;
const OPENING: u16 = 0xf7bd;

pub(super) const CURSOR: &str = "shaft-actors.picture.cursor";
pub(super) const HOLD: &str = "shaft-actors.picture.hold";
pub(super) const FIGURE: &str = "shaft-actors.picture.figure";
pub(super) const TURN: &str = "shaft-actors.picture.turn";
pub(super) const SHAFT_TURN: &str = "shaft-actors.picture.shaft-turn";

fn slot(wram: &[u8]) -> Result<Option<ceres::Slot>, Outcome> {
    let slot = ceres::shaft_overlay_slot(wram)?;
    if matches!(slot, Some(slot) if slot.index() != 0) {
        return Err(data_failure(None, "shaft overlay head slot"));
    }
    Ok(slot)
}

#[derive(Clone, Copy)]
struct Picture {
    cursor: Option<Cursor>,
    figure: Option<OverlayFigure>,
}

fn observed(wram: &[u8], slot: ceres::Slot) -> Result<Picture, Outcome> {
    let read = |field| ceres::word(wram, slot, field);
    if read(ENEMY_PROPERTIES)? & HIDDEN != 0 {
        return Ok(Picture {
            cursor: None,
            figure: None,
        });
    }
    let at = match read(ENEMY_INSTRUCTION)? {
        ENTRY => At::Before(FIRST_ROW),
        LOOP => At::On(FIRST_ROW),
        _ => return Err(data_failure(None, "shaft overlay instruction row")),
    };
    let hold = Frames::new(read(ENEMY_INSTRUCTION_TIMER)?)
        .ok_or_else(|| data_failure(None, "shaft overlay remaining hold"))?;
    let identity = match read(ENEMY_SPRITEMAP)? {
        EMPTY => None,
        WHOLE => Some(FigureId(1)),
        ALTERNATE => Some(FigureId(2)),
        _ => return Err(data_failure(None, "shaft overlay figure identity")),
    };
    let anchor = ceres::position(wram, slot)?;
    Ok(Picture {
        cursor: Some(Cursor {
            at,
            hold,
            counter: None,
        }),
        figure: identity.map(|figure| OverlayFigure { figure, anchor }),
    })
}

pub(in crate::replay::played) fn seed(
    wram: &[u8],
    program: &OverlayProgram,
) -> Result<Option<ShaftOverlay>, Outcome> {
    let Some(slot) = slot(wram)? else {
        return Ok(None);
    };
    let read = |field| ceres::word(wram, slot, field);
    if read(ENEMY_AI_VARIABLES[0])? != OPENING {
        return Err(Outcome::Unsupported {
            cut: None,
            dependency: "shaft overlay seed outside Opening".into(),
        });
    }
    let native = observed(wram, slot)?;
    let overlay = ShaftOverlay {
        phase: ShaftOverlayPhase::Opening,
        clock: ActorClock {
            count: read(ENEMY_FRAME_COUNTER)?,
            shake: read(ENEMY_SHAKE_TIMER)?,
        },
        anchor: ceres::position(wram, slot)?,
        picture: native.cursor,
    };
    if !overlay.admitted_by(program) || overlay.figure(program) != native.figure {
        return Err(Outcome::Unsupported {
            cut: None,
            dependency: "shaft overlay picture at seed".into(),
        });
    }
    Ok(Some(overlay))
}

const fn figure_value(figure: OverlayFigure) -> (FigureId, types::Pair<types::Px>) {
    (figure.figure, figure.anchor)
}

#[derive(Clone, Copy, Default, serde::Serialize)]
enum FigureReceipt {
    #[default]
    Withheld,
    Offered(Option<(FigureId, types::Pair<types::Px>)>),
}

impl FigureReceipt {
    fn reported(turn: Option<OverlayTurn>) -> Self {
        turn.map(|turn| Self::Offered(turn.figure.map(figure_value)))
            .unwrap_or_default()
    }
}

fn fields(
    picture: Picture,
    turn: FigureReceipt,
    shaft_turn: FigureReceipt,
) -> Result<[Observation; 5], Outcome> {
    Ok([
        Observation::encoded(
            CURSOR,
            &picture.cursor.map(|cursor| (cursor.at, cursor.counter)),
        )?,
        Observation::quantity(
            HOLD,
            picture
                .cursor
                .map(|cursor| i64::from(cursor.hold.get()))
                .unwrap_or_default(),
        ),
        Observation::encoded(FIGURE, &picture.figure.map(figure_value))?,
        Observation::encoded(TURN, &turn)?,
        Observation::encoded(SHAFT_TURN, &shaft_turn)?,
    ])
}

fn reported_turn(report: &station::Report) -> Option<OverlayTurn> {
    report
        .actor_pass
        .as_ref()?
        .turns
        .iter()
        .find_map(|turn| turn.overlay)
}

pub(super) fn actual(
    head: Option<&ShaftOverlay>,
    program: &OverlayProgram,
    report: Option<&station::Report>,
) -> Result<[Observation; 5], Outcome> {
    fields(
        Picture {
            cursor: head.and_then(|head| head.picture),
            figure: head.and_then(|head| head.figure(program)),
        },
        FigureReceipt::reported(report.and_then(reported_turn)),
        FigureReceipt::reported(report.and_then(|report| report.shaft_actors)),
    )
}

pub(in crate::replay::played) fn compare(
    frame: &super::Frame<'_>,
    (station, program, report, preparing): (
        &station::State,
        &OverlayProgram,
        &station::Report,
        bool,
    ),
    (expected, actual_fields): (&mut Vec<Observation>, &mut Vec<Observation>),
) -> Result<(), Outcome> {
    let current = &frame.current.wram;
    let head = station.actors.overlay();
    let recorded = slot(current)?;
    let shaft_cut = frame.witnesses.shaft()?.actors(frame.place);
    if !shaft_cut
        && (preparing && recorded.is_none()
            || super::super::platform::room_load_left(frame.current)?.is_some())
    {
        return Ok(());
    }
    if recorded.is_none()
        && head.is_none()
        && reported_turn(report).is_none()
        && report.shaft_actors.is_none()
    {
        return Ok(());
    }
    if recorded.is_some() != head.is_some() {
        return Err(Outcome::Difference {
            cut: frame.cut,
            field: "shaft-actors.picture.occupant".into(),
        });
    }
    let Some(recorded) = recorded else {
        return Err(Outcome::Difference {
            cut: frame.cut,
            field: TURN.into(),
        });
    };
    let picture = observed(current, recorded)?;
    let previous = &frame.previous.wram;
    let ran = slot(previous)?.is_some()
        && ceres::word(previous, recorded, ENEMY_FRAME_COUNTER)?
            != ceres::word(current, recorded, ENEMY_FRAME_COUNTER)?;
    let turn = if ran {
        FigureReceipt::Offered(picture.figure.map(figure_value))
    } else {
        FigureReceipt::Withheld
    };
    let shaft_turn = if shaft_cut {
        turn
    } else {
        FigureReceipt::Withheld
    };
    let native = fields(picture, turn, shaft_turn)?;
    let played = actual(head, program, Some(report))?;
    crate::replay::compare::compare(&native, &played)
        .map_err(|fault| crate::replay::played::comparison_failure(frame.cut, fault))?;
    expected.extend(native);
    actual_fields.extend(played);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ALTERNATE, EMPTY, ENTRY, FIGURE, HIDDEN, HOLD, LOOP, OPENING, WHOLE, seed};
    use crate::replay::played::{
        Run, appearance, movement, open_rows, ordinary, read_lock, rows::Playback, seed_controller,
        tests::sources, witnesses,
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
        let mut wram = vec![0; 0x2000];
        let program = OverlayProgram::new(FigureId(1), Frames::of::<3>());
        assert!(seed(&wram, &program)?.is_none());

        for (field, value) in [
            (source::ENEMY_SPECIES, 0xe23f),
            (source::ENEMY_PARAMETER_1, 2),
            (source::ENEMY_AI_VARIABLES[0], OPENING),
            (source::ENEMY_INSTRUCTION, ENTRY),
            (source::ENEMY_INSTRUCTION_TIMER, 1),
            (source::ENEMY_SPRITEMAP, EMPTY),
        ] {
            put(&mut wram, field, value);
        }
        let fresh = seed(&wram, &program)?.unwrap();
        assert_eq!(fresh.picture, Some(clip::START));
        assert_eq!(fresh.figure(&program), None);

        put(&mut wram, source::ENEMY_INSTRUCTION, LOOP);
        put(&mut wram, source::ENEMY_INSTRUCTION_TIMER, 2);
        put(&mut wram, source::ENEMY_SPRITEMAP, WHOLE);
        put(&mut wram, source::ENEMY_FRAME_COUNTER, 17);
        put(&mut wram, source::ENEMY_X_POS, 24);
        let held = seed(&wram, &program)?.unwrap();
        assert_eq!(held.clock.count, 17);
        assert_eq!(held.picture.unwrap().at, At::On(StepIndex(0)));
        assert_eq!(held.picture.unwrap().hold, Frames::of::<2>());
        assert_eq!(held.figure(&program).unwrap().anchor.x.0, 24);

        put(&mut wram, source::ENEMY_SPRITEMAP, ALTERNATE);
        assert!(matches!(
            seed(&wram, &program),
            Err(Outcome::Unsupported { .. })
        ));
        put(&mut wram, source::ENEMY_SPRITEMAP, WHOLE);
        put(&mut wram, source::ENEMY_INSTRUCTION_TIMER, 4);
        assert!(matches!(
            seed(&wram, &program),
            Err(Outcome::Unsupported { .. })
        ));

        put(&mut wram, source::ENEMY_PROPERTIES, HIDDEN);
        let retired = super::observed(&wram, super::slot(&wram)?.unwrap())?;
        assert_eq!(retired.cursor, None);
        assert_eq!(retired.figure, None);
        Ok(())
    }

    #[test]
    #[ignore = "pinned record cache and player ROM"]
    fn authored_overlay_changes_fail_at_the_first_production_show() -> Result<(), Outcome> {
        let sources = sources();
        let lock = read_lock(&sources)?;
        let content = ordinary::Content {
            movement: movement::Content::load(&sources.rom)?,
            appearance: appearance::Content::load(&sources.rom)?,
        };
        let witnesses = witnesses::indexed()?;
        let programs = [
            (OverlayProgram::new(FigureId(1), Frames::of::<3>()), HOLD),
            (OverlayProgram::new(FigureId(2), Frames::ONE), FIGURE),
        ];
        for (program, field) in programs {
            let mut rows = open_rows(&sources, &lock, super::super::HALL)?;
            let seed = rows.record(0)?;
            let controller = seed_controller(&seed)?;
            let mut run = Run::from_record(&seed, &content, &witnesses)?;
            let mut changed = (*run.played).clone();
            changed.overlay_program = program;
            run.played = RoomAdmission::new(changed, run.played.rules().clone()).unwrap();
            let room = RoomAdmission::into_room(run.production).unwrap();
            run.production = run.played.admit(room).unwrap();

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
}
