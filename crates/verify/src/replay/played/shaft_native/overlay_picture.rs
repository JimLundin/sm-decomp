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
    let [phase_field, ..] = ENEMY_AI_VARIABLES;
    (if read(phase_field)? == OPENING {
        Ok(())
    } else {
        Err(Outcome::Unsupported {
            cut: None,
            dependency: "shaft overlay seed outside Opening".into(),
        })
    })?;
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
    if !overlay.is_admitted_by(program) || overlay.figure(program) != native.figure {
        Err(Outcome::Unsupported {
            cut: None,
            dependency: "shaft overlay picture at seed".into(),
        })
    } else {
        Ok(Some(overlay))
    }
}

#[derive(Clone, Copy, serde::Serialize)]
struct FigureSeen {
    figure: FigureId,
    anchor: types::Pair<types::Px>,
}

const fn figure_value(figure: OverlayFigure) -> FigureSeen {
    FigureSeen {
        figure: figure.figure,
        anchor: figure.anchor,
    }
}

#[derive(serde::Serialize)]
struct CursorSeen {
    at: At,
    counter: Option<types::program::Times>,
}

const fn cursor_value(cursor: Cursor) -> CursorSeen {
    CursorSeen {
        at: cursor.at,
        counter: cursor.counter,
    }
}

#[derive(Clone, Copy, serde::Serialize)]
enum FigureReceipt {
    Withheld,
    Offered(Option<FigureSeen>),
}

impl FigureReceipt {
    fn reported(turn: Option<OverlayTurn>) -> Self {
        match turn {
            Some(offered) => Self::Offered(offered.figure.map(figure_value)),
            None => Self::Withheld,
        }
    }
}

fn fields(
    picture: Picture,
    turn: FigureReceipt,
    shaft_turn: FigureReceipt,
) -> Result<[Observation; 5], Outcome> {
    Ok([
        Observation::encoded(CURSOR, &picture.cursor.map(cursor_value))?,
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

struct Occupant {
    recorded: Option<ceres::Slot>,
    head: Option<ShaftOverlay>,
    stage: scenes::arrival::state::ArrivalStage,
}

impl Occupant {
    fn outside_shaft(
        &self,
        frame: &super::Frame<'_>,
        report: &station::Report,
    ) -> Result<Option<ceres::Slot>, Outcome> {
        if self.stage == scenes::arrival::state::ArrivalStage::Preparing && self.recorded.is_none()
            || super::super::platform::room_load_left(frame.current)?.is_some()
        {
            Ok(None)
        } else {
            self.reported(frame.cut, report)
        }
    }

    fn reported(&self, cut: u64, report: &station::Report) -> Result<Option<ceres::Slot>, Outcome> {
        if self.recorded.is_none()
            && self.head.is_none()
            && reported_turn(report).is_none()
            && report.shaft_actors.is_none()
        {
            Ok(None)
        } else {
            self.matched(cut)
        }
    }

    fn matched(&self, cut: u64) -> Result<Option<ceres::Slot>, Outcome> {
        if self.recorded.is_some() == self.head.is_some() {
            self.recorded
                .ok_or_else(|| Outcome::Difference {
                    cut,
                    field: TURN.into(),
                })
                .map(Some)
        } else {
            Err(Outcome::Difference {
                cut,
                field: "shaft-actors.picture.occupant".into(),
            })
        }
    }
}

pub(in crate::replay::played) struct PlayedOverlay<'played> {
    pub(in crate::replay::played) station: &'played station::State,
    pub(in crate::replay::played) program: &'played OverlayProgram,
    pub(in crate::replay::played) report: &'played station::Report,
    pub(in crate::replay::played) stage: scenes::arrival::state::ArrivalStage,
}

pub(in crate::replay::played) fn compare(
    frame: &super::Frame<'_>,
    PlayedOverlay {
        station,
        program,
        report,
        stage,
    }: PlayedOverlay<'_>,
    lanes: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), Outcome> {
    let current = &frame.current.wram;
    let head = station.actors.overlay();
    let recorded = slot(current)?;
    let shaft_cut = frame.witnesses.shaft()?.has_actors(frame.place);
    let occupant = Occupant {
        recorded,
        head: head.copied(),
        stage,
    };
    let found = if shaft_cut {
        occupant.reported(frame.cut, report)
    } else {
        occupant.outside_shaft(frame, report)
    };
    let Some(value) = found? else {
        return Ok(());
    };
    let picture = observed(current, value)?;
    let turn = figure_turn(frame, value, picture.figure)?;
    let shaft_turn = if shaft_cut {
        turn
    } else {
        FigureReceipt::Withheld
    };
    let native = fields(picture, turn, shaft_turn)?;
    let played = actual(head, program, Some(report))?;
    extend_lanes(frame.cut, native, played, lanes)
}

fn extend_lanes(
    cut: u64,
    native: [Observation; 5],
    played: [Observation; 5],
    lanes: &mut ObservationLanes<Vec<Observation>>,
) -> Result<(), Outcome> {
    crate::replay::compare::compare(&native, &played)
        .map_err(|fault| crate::replay::played::comparison_failure(cut, fault))?;
    lanes.expected.extend(native);
    lanes.actual.extend(played);
    Ok(())
}

fn figure_turn(
    frame: &super::Frame<'_>,
    value: ceres::Slot,
    figure: Option<OverlayFigure>,
) -> Result<FigureReceipt, Outcome> {
    let previous = &frame.previous.wram;
    let current = &frame.current.wram;
    Ok(
        if slot(previous)?.is_some()
            && ceres::word(previous, value, ENEMY_FRAME_COUNTER)?
                != ceres::word(current, value, ENEMY_FRAME_COUNTER)?
        {
            FigureReceipt::Offered(figure.map(figure_value))
        } else {
            FigureReceipt::Withheld
        },
    )
}

#[cfg(test)]
mod tests;
