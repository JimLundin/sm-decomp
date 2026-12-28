use crate::replay::{
    ceres,
    compare::{Observation, ObservationLanes},
    data_failure,
    result::Outcome,
};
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
    if matches!(slot, Some(current) if current.index() != 0) {
        Err(data_failure(None, "shaft overlay head slot"))
    } else {
        Ok(slot)
    }
}

#[derive(Clone, Copy)]
struct Picture {
    cursor: Option<Cursor>,
    figure: Option<OverlayFigure>,
}

fn observed(wram: &[u8], slot: ceres::Slot) -> Result<Picture, Outcome> {
    if ceres::word(wram, slot, ENEMY_PROPERTIES)? & HIDDEN != 0 {
        Ok(Picture {
            cursor: None,
            figure: None,
        })
    } else {
        shown(wram, slot)
    }
}

fn shown(wram: &[u8], slot: ceres::Slot) -> Result<Picture, Outcome> {
    let read = |field| ceres::word(wram, slot, field);
    let at = match read(ENEMY_INSTRUCTION)? {
        ENTRY => Ok(At::Before(FIRST_ROW)),
        LOOP => Ok(At::On(FIRST_ROW)),
        _ => Err(data_failure(None, "shaft overlay instruction row")),
    }?;
    let hold = Frames::new(read(ENEMY_INSTRUCTION_TIMER)?)
        .ok_or_else(|| data_failure(None, "shaft overlay remaining hold"))?;
    let identity = match read(ENEMY_SPRITEMAP)? {
        EMPTY => Ok(None),
        WHOLE => Ok(Some(FigureId(1))),
        ALTERNATE => Ok(Some(FigureId(2))),
        _ => Err(data_failure(None, "shaft overlay figure identity")),
    }?;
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
        Err(Outcome::Unsupported {
            cut: None,
            dependency: "shaft overlay picture at seed".into(),
        })
    } else {
        Ok(Some(overlay))
    }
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
        turn.map(|offered| Self::Offered(offered.figure.map(figure_value)))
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
    report.actor_pass.as_ref()?.overlay()
}

pub(super) fn actual(
    head: Option<&ShaftOverlay>,
    program: &OverlayProgram,
    report: Option<&station::Report>,
) -> Result<[Observation; 5], Outcome> {
    fields(
        Picture {
            cursor: head.and_then(|current| current.picture),
            figure: head.and_then(|current| current.figure(program)),
        },
        FigureReceipt::reported(report.and_then(reported_turn)),
        FigureReceipt::reported(report.and_then(|observed| observed.shaft_actors)),
    )
}

pub(in crate::replay::played) fn compare(
    frame: &super::Frame<'_>,
    (station, program, report, stage): (
        &station::State,
        &OverlayProgram,
        &station::Report,
        scenes::arrival::state::ArrivalStage,
    ),
    ObservationLanes {
        expected,
        actual: actual_fields,
    }: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), Outcome> {
    let current = &frame.current.wram;
    let head = station.actors.overlay();
    let recorded = slot(current)?;
    let shaft_cut = frame.witnesses.shaft()?.actors(frame.place);
    if !shaft_cut
        && (stage == scenes::arrival::state::ArrivalStage::Preparing && recorded.is_none()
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
    let Some(value) = recorded else {
        return Err(Outcome::Difference {
            cut: frame.cut,
            field: TURN.into(),
        });
    };
    let picture = observed(current, value)?;
    let previous = &frame.previous.wram;
    let ran = slot(previous)?.is_some()
        && ceres::word(previous, value, ENEMY_FRAME_COUNTER)?
            != ceres::word(current, value, ENEMY_FRAME_COUNTER)?;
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
mod tests;
