use super::super::station::ObservedStage;
use crate::replay::compare::{Observation, ObservationLanes};
use crate::replay::result::Outcome;
use crate::replay::{ceres, data_failure};
use actors::bosses::ridley::RidleyRun;
use actors::bosses::ridley::flight::Bound;
use actors::bosses::ridley::phase::RidleyPhase;
use actors::door::DoorKind;
use game::production::played;
use game::state::video::Video;
use oracle_record::FrameRecord;
use types::program::At;

struct WallColourStrip {
    diagnostic_name: &'static str,
    palette_slots: std::ops::Range<usize>,
}

const WALL_COLOURS: &[WallColourStrip; 2] = &[
    WallColourStrip {
        diagnostic_name: "ridley.backdrop.bg-walls",
        palette_slots: 33..41,
    },
    WallColourStrip {
        diagnostic_name: "ridley.backdrop.sprite-walls",
        palette_slots: 241..249,
    },
];

fn word(wram: &[u8], at: usize) -> Result<u16, Outcome> {
    wram.as_chunks::<2>()
        .0
        .get(at / 2)
        .copied()
        .map(u16::from_le_bytes)
        .ok_or_else(|| data_failure(None, "Ridley retreat observation"))
}

const fn is_retreat_phase(phase: RidleyPhase) -> bool {
    matches!(
        phase,
        RidleyPhase::Retreating
            | RidleyPhase::CoastingAbove(_)
            | RidleyPhase::Getaway(
                actors::bosses::ridley::getaway::progress::GetawayState::GetawayReady(_)
            )
    )
}

pub(crate) fn expected(record: &FrameRecord) -> Result<Vec<Observation>, Outcome> {
    let wram = &record.wram;
    let phase = word(wram, 0x0fa8)?;
    if matches!(phase, 0xa971 | 0xa9a0 | 0xaa11) && word(wram, 0x0f78)? == 0xe13f {
        native_fields(wram)
    } else {
        Ok(Vec::new())
    }
}

fn native_fields(wram: &[u8]) -> Result<Vec<Observation>, Outcome> {
    let walls = ceres::doors(wram)?
        .into_iter()
        .map(|slot| ceres::placed_wall(wram, slot))
        .collect::<Result<Vec<Option<ceres::PlacedWall>>, Outcome>>()?;
    let tail = match word(wram, 0x2000)? {
        0 => RetreatTail::Resting,
        1 => RetreatTail::Swinging,
        other => RetreatTail::Unrecognized(other),
    };
    let stage = ObservedStage::read(word(wram, 0x093f)?);
    let mut fields = state(&stage, &tail)?;
    let native_walls = walls
        .into_iter()
        .flatten()
        .map(|ceres::PlacedWall { side, at }| WallSighting { side, at })
        .collect::<Vec<WallSighting>>();
    fields.extend(wall_fields(&native_walls)?);
    fields.push(Observation::encoded(
        "ridley.retreat.bound",
        &RetreatBound::read(word(wram, 0x783e)?),
    )?);
    Ok(fields)
}

pub(crate) fn actual(
    own: &played::State,
    run: Option<&RidleyRun>,
) -> Result<Vec<Observation>, Outcome> {
    if matches!(run, Some(current) if !is_retreat_phase(current.ridley.phase)) {
        Ok(Vec::new())
    } else {
        played_fields(own, run)
    }
}

fn played_fields(
    own: &played::State,
    run: Option<&RidleyRun>,
) -> Result<Vec<Observation>, Outcome> {
    let tail = if has_retreat_backdrop(own, run) {
        RetreatTail::Resting
    } else {
        RetreatTail::Swinging
    };
    let mut fields = state(&ObservedStage::Known(own.station.stage), &tail)?;
    fields.extend(wall_fields(
        &own.station
            .doors()
            .into_iter()
            .filter(|door| is_waiting_wall(door))
            .map(|door| WallSighting {
                side: door.facing(),
                at: door.position,
            })
            .collect::<Vec<WallSighting>>(),
    )?);
    let bound = match run.and_then(|current| current.bound) {
        None => RetreatBound::Unreached,
        Some(Bound::Left) => RetreatBound::Left,
        Some(Bound::Right) => RetreatBound::Right,
        Some(Bound::Top) => RetreatBound::Top,
        Some(Bound::Bottom) => RetreatBound::Bottom,
    };
    fields.push(Observation::encoded("ridley.retreat.bound", &bound)?);
    Ok(fields)
}

fn has_retreat_backdrop(own: &played::State, run: Option<&RidleyRun>) -> bool {
    let Some(current) = run else {
        return matches!(own.station.actors.last_ridley(), Some(ridley) if matches!(ridley.phase, RidleyPhase::Getaway(_)));
    };
    current.backdrop.is_some()
}

pub(crate) fn colours(
    record: &FrameRecord,
    video: &Video,
    ObservationLanes { expected, actual }: ObservationLanes<&mut Vec<Observation>>,
) -> Result<(), Outcome> {
    if word(&record.wram, 0x0fa8)? == 0xaa11 && word(&record.wram, 0x0f78)? == 0xe13f {
        room_colours(record, video, expected, actual)
    } else {
        Ok(())
    }
}

fn room_view(mode: game::state::video::BgMode) -> Result<Observation, Outcome> {
    let view = if mode.is_mode7() {
        BackdropView::Flyby
    } else {
        BackdropView::Room
    };
    Observation::encoded("ridley.backdrop.room-view", &view)
}

fn visible_bytes(
    slots: &[crate::replay::played::colours::visible::Sample],
    colours: &[u16],
) -> Vec<u8> {
    crate::replay::played::colours::visible::rgb(slots, colours)
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn room_colours(
    record: &FrameRecord,
    video: &Video,
    expected: &mut Vec<Observation>,
    actual: &mut Vec<Observation>,
) -> Result<(), Outcome> {
    let [mode, _] = word(&record.wram, 0x07ec)?.to_le_bytes();
    expected.push(room_view(game::state::video::BgMode(mode))?);
    actual.push(room_view(video.committed.mode)?);

    let shown = crate::replay::played::colours::visible::shown(record)?;
    for WallColourStrip {
        diagnostic_name: name,
        palette_slots: row,
    } in WALL_COLOURS
    {
        let bad = || data_failure(Some(record.index), name);
        let slots = shown.get(row.clone()).ok_or_else(bad)?;
        let native = record.cgram.get(row.clone()).ok_or_else(bad)?;
        let played = video.memory.cgram.get(row.clone()).ok_or_else(bad)?;
        let field = |bytes: Vec<u8>| Observation {
            field: name.to_string(),
            bytes,
        };
        expected.push(field(visible_bytes(slots, native)));
        actual.push(field(visible_bytes(
            slots,
            &played
                .iter()
                .copied()
                .map(game::state::video::CgramWord::bits)
                .collect::<Vec<u16>>(),
        )));
    }
    Ok(())
}

#[derive(serde::Serialize)]
enum BackdropView {
    Room,
    Flyby,
}

#[derive(serde::Serialize)]
enum RetreatTail {
    Resting,
    Swinging,
    Unrecognized(u16),
}

#[derive(serde::Serialize)]
enum RetreatBound {
    Unreached,
    Left,
    Right,
    Top,
    Bottom,
    Unrecognized(u16),
}

impl RetreatBound {
    const fn read(word: u16) -> Self {
        match word {
            0 => Self::Unreached,
            1 => Self::Left,
            2 => Self::Right,
            4 => Self::Top,
            8 => Self::Bottom,
            other => Self::Unrecognized(other),
        }
    }
}

fn state(stage: &ObservedStage, tail: &RetreatTail) -> Result<Vec<Observation>, Outcome> {
    Ok(Vec::from([
        Observation::encoded("ridley.retreat.station-stage", stage)?,
        Observation::encoded("ridley.retreat.tail-active", tail)?,
    ]))
}

#[derive(Clone, Copy)]
struct WallSighting {
    side: types::Side,
    at: types::Pair<types::Px>,
}

#[derive(Default)]
struct WallPositions {
    left: Option<types::Pair<types::Px>>,
    right: Option<types::Pair<types::Px>>,
}

impl WallPositions {
    const fn place(self, WallSighting { side, at }: WallSighting) -> Self {
        match side {
            types::Side::Left => Self {
                left: Some(at),
                right: self.right,
            },
            types::Side::Right => Self {
                left: self.left,
                right: Some(at),
            },
        }
    }
}

fn wall_fields(walls: &[WallSighting]) -> Result<[Observation; 2], Outcome> {
    let WallPositions { left, right } = walls
        .iter()
        .copied()
        .fold(WallPositions::default(), WallPositions::place);
    Ok([
        Observation::encoded("ridley.backdrop.left-wall", &left)?,
        Observation::encoded("ridley.backdrop.right-wall", &right)?,
    ])
}

fn is_waiting_wall(door: &actors::door::CeresDoor) -> bool {
    door.kind() == DoorKind::GetawayWall && matches!(door.cursor.at, At::Before(_))
}

#[cfg(test)]
mod tests;
