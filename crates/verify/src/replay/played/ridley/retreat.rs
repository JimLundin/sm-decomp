use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::replay::{ceres, data_failure};
use actors::bosses::ridley::RidleyRun;
use actors::bosses::ridley::flight::Bound;
use actors::bosses::ridley::phase::RidleyPhase;
use actors::door::DoorKind;
use actors::population::stage::Stage;
use game::production::played;
use oracle_record::FrameRecord;
use types::program::At;

const PALETTES: [(&str, &str, std::ops::Range<usize>); 3] = [
    ("ridley.backdrop.body", "ridley.backdrop.cgram.body", 81..96),
    (
        "ridley.backdrop.bg-walls",
        "ridley.backdrop.cgram.bg-walls",
        33..41,
    ),
    (
        "ridley.backdrop.sprite-walls",
        "ridley.backdrop.cgram.sprite-walls",
        241..249,
    ),
];

fn word(wram: &[u8], at: usize) -> Result<u16, Outcome> {
    wram.as_chunks::<2>()
        .0
        .get(at / 2)
        .copied()
        .map(u16::from_le_bytes)
        .ok_or_else(|| data_failure(None, "Ridley retreat observation"))
}

const fn retreat_phase(phase: RidleyPhase) -> bool {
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
    if !matches!(phase, 0xa971 | 0xa9a0 | 0xaa11) || word(wram, 0x0f78)? != 0xe13f {
        return Ok(Vec::new());
    }
    let walls = ceres::doors(wram)?
        .into_iter()
        .map(|slot| ceres::placed_wall(wram, slot))
        .collect::<Result<Vec<_>, _>>()?;
    let mut fields = state(word(wram, 0x093f)?, word(wram, 0x2000)?);
    fields.extend(wall_fields(walls.into_iter().flatten()));
    fields.push(Observation::quantity(
        "ridley.retreat.bound",
        i64::from(word(wram, 0x783e)?),
    ));
    for (current, physical, range) in PALETTES {
        let (colours, cgram) = if phase == 0xaa11 {
            native_palette(record, range)?
        } else {
            (Vec::new(), Vec::new())
        };
        fields.push(Observation {
            field: current.into(),
            bytes: colours,
        });
        fields.push(Observation {
            field: physical.into(),
            bytes: cgram,
        });
    }
    Ok(fields)
}

pub(crate) fn actual(own: &played::State, run: Option<&RidleyRun>) -> Vec<Observation> {
    if matches!(run, Some(run) if !retreat_phase(run.ridley.phase)) {
        return Vec::new();
    }
    let stage = match own.station.stage {
        Stage::Calm => 0,
        Stage::Getaway => 1,
        Stage::Escape => 2,
    };
    let backdrop = backdrop(own, run);
    let mut fields = state(stage, u16::from(!backdrop));
    fields.extend(wall_fields(
        own.station
            .doors()
            .filter(|door| {
                door.kind() == DoorKind::GetawayWall && matches!(door.cursor.at, At::Before(_))
            })
            .map(|door| (door.facing(), door.position)),
    ));
    fields.push(Observation::quantity(
        "ridley.retreat.bound",
        match run.and_then(|run| run.bound) {
            None => 0,
            Some(Bound::Left) => 1,
            Some(Bound::Right) => 2,
            Some(Bound::Top) => 4,
            Some(Bound::Bottom) => 8,
        },
    ));
    for (current, physical, range) in PALETTES {
        let colours = if backdrop {
            match own.palette.current.0.get(range) {
                Some(colours) => colours,
                None => &[],
            }
        } else {
            &[]
        };
        let bytes: Vec<_> = colours
            .iter()
            .flat_map(|colour| colour.bits().to_le_bytes())
            .collect();
        fields.push(Observation {
            field: physical.into(),
            bytes: bytes.clone(),
        });
        fields.push(Observation {
            field: current.into(),
            bytes,
        });
    }
    fields
}

fn backdrop(own: &played::State, run: Option<&RidleyRun>) -> bool {
    let Some(run) = run else {
        return matches!(own.station.actors.last_ridley(), Some(ridley) if matches!(ridley.phase, RidleyPhase::Getaway(_)));
    };
    run.backdrop.is_some()
}

fn native_palette(
    record: &FrameRecord,
    range: core::ops::Range<usize>,
) -> Result<(Vec<u8>, Vec<u8>), Outcome> {
    let (mut colours, mut cgram) = (Vec::new(), Vec::new());
    for index in range {
        let colour = word(
            &record.wram,
            0xc000_usize.saturating_add(index.saturating_mul(2)),
        )?;
        colours.extend(colour.to_le_bytes());
        cgram.extend(
            record
                .cgram
                .get(index)
                .ok_or_else(|| data_failure(None, "Ridley backdrop CGRAM"))?
                .to_le_bytes(),
        );
    }
    Ok((colours, cgram))
}

fn state(stage: u16, swings: u16) -> Vec<Observation> {
    Vec::from([
        Observation::quantity("ridley.retreat.station-stage", i64::from(stage)),
        Observation::quantity("ridley.retreat.tail-active", i64::from(swings)),
    ])
}

fn wall_fields(
    walls: impl Iterator<Item = (types::Side, types::Pair<types::Px>)>,
) -> [Observation; 2] {
    let [mut left, mut right] = [-1, -1];
    for (side, position) in walls {
        let entry = match side {
            types::Side::Left => &mut left,
            types::Side::Right => &mut right,
        };
        *entry = (i64::from(position.x.0) << 16) | i64::from(position.y.0);
    }
    [
        Observation::quantity("ridley.backdrop.left-wall", left),
        Observation::quantity("ridley.backdrop.right-wall", right),
    ]
}
