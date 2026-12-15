use super::super::{compare::Observation, data_failure, result::Outcome};
use super::drawing::{quantity, words};
use super::projections::{phase, sample, track};
use super::{FINISHED, word};
use data::assets::explosion::Station;
use game::production::Production;
use game::production::played::departure::Scene;
use game::production::played::explosion::Output;
use oracle_record::FrameRecord;
use scenes::explosion::state::{BackdropFrame, BurstGroup, ExplosionStage};
use scenes::explosion::{DrawSubject, SceneEvent};

const PICTURES: usize = 0x1a5d;
const XS: usize = 0x1a7d;
const YS: usize = 0x1a9d;
const TRACKS: usize = 0x1b1d;
const TIMERS: usize = 0x1b5d;
const PASSES: usize = 0x1b7d;
const SPAWNER: [u16; 3] = [0xce39, 0xce3f, 0xce47];
const BACKDROP_FIRST: u16 = 0x93d1;
const BACKDROP_SECOND: u16 = 0x8fe7;

const OAM_LOW_TABLE: usize = 512;

const LARGE: u16 = 1;
const BURST: u16 = 2;
const SMALL: u16 = 3;
const BACKDROP: u16 = 4;

fn draws(values: Vec<u16>) -> Observation {
    words("draws", values)
}

pub(in crate::replay) fn expected(
    request: &FrameRecord,
    prior: &FrameRecord,
    now: &FrameRecord,
) -> Result<Vec<Observation>, Outcome> {
    let stage = phase(now)?;
    let dark = if stage == 0 {
        super::dark_left(now, word(request, FINISHED)?)?
    } else {
        0
    };
    let requests = if phase(prior)? == 0 && stage != 0 {
        super::colour_requests(prior, now)?
    } else {
        Vec::new()
    };
    let drawn = if stage == 0 {
        Vec::new()
    } else {
        native_draws(now)?
    };
    Ok(Vec::from([
        quantity("stage", stage),
        quantity("dark", dark),
        words("colour-requests", requests),
        draws(drawn),
        {
            let published = Publication::from(low_table(prior)? != low_table(now)?);
            picture_of(published, published)
        },
    ]))
}

fn native_draws(record: &FrameRecord) -> Result<Vec<u16>, Outcome> {
    let mut drawn = Vec::new();
    for slot in (0..16_usize).rev() {
        drawn.extend(native_draw(record, slot)?.into_iter().flatten());
    }
    Ok(drawn)
}

fn native_draw(record: &FrameRecord, slot: usize) -> Result<Option<[u16; 5]>, Outcome> {
    let at = |base: usize| word(record, base.saturating_add(slot.saturating_mul(2)));
    let picture = at(PICTURES)?;
    if picture == 0 {
        return Ok(None);
    }
    let (kind, group, shown) = match slot {
        15 => (LARGE, 0, 0),
        1 => (SMALL, 0, 0),
        0 => (
            BACKDROP,
            0,
            match picture {
                BACKDROP_FIRST => 0,
                BACKDROP_SECOND => 1,
                _ => return Err(data_failure(Some(record.index), "native station backdrop")),
            },
        ),
        _ => {
            let pointer = at(TRACKS)?;
            if SPAWNER.contains(&pointer) {
                return Ok(None);
            }
            let (group, _) = track(pointer, at(TIMERS)?, at(PASSES)?)
                .ok_or_else(|| data_failure(Some(record.index), "native station burst track"))?;
            let shown = sample(group, picture)
                .ok_or_else(|| data_failure(Some(record.index), "native station burst picture"))?;
            (
                BURST,
                u16::try_from(group.saturating_add(1)).unwrap_or_default(),
                shown,
            )
        }
    };
    Ok(Some([kind, group, shown, at(XS)?, at(YS)?]))
}

#[derive(Clone, Copy)]
enum Publication {
    Held,
    HandedOver,
}

impl From<bool> for Publication {
    fn from(published: bool) -> Self {
        if published {
            Self::HandedOver
        } else {
            Self::Held
        }
    }
}

fn picture_of(draws: Publication, plane: Publication) -> Observation {
    words(
        "picture",
        [draws, plane].map(|publication| u16::from(matches!(publication, Publication::HandedOver))),
    )
}

fn low_table(record: &FrameRecord) -> Result<&[u8], Outcome> {
    record
        .oam
        .get(..OAM_LOW_TABLE)
        .ok_or_else(|| data_failure(Some(record.index), "station OAM low table"))
}

const fn group_id(group: BurstGroup) -> u16 {
    match group {
        BurstGroup::First => 1,
        BurstGroup::Middle => 2,
        BurstGroup::Last => 3,
        BurstGroup::Final => 4,
    }
}

pub(in crate::replay) fn actual(
    production: &Production,
    output: Option<&Output>,
    content: &Station,
) -> Result<Vec<Observation>, Outcome> {
    let Some(run) = production.departure() else {
        return Err(data_failure(None, "station scoped state"));
    };
    let Scene::Station(station) = &run.scene else {
        return Err(data_failure(None, "station scoped state"));
    };
    let scene = &station.scene;
    let (stage, dark) = match scene.stage {
        ExplosionStage::Pending(left) => (0, left.get()),
        ExplosionStage::WaitingForMusic => (1, 0),
        ExplosionStage::Revealing => (2, 0),
        ExplosionStage::Station => (3, 0),
        ExplosionStage::Departing => (4, 0),
        ExplosionStage::Holding(_) => (5, 0),
        ExplosionStage::Dimming => (6, 0),
        ExplosionStage::Complete => (7, 0),
    };
    let mut requests = Vec::new();
    let mut drawn = Vec::new();
    let listed = scenes::explosion::draws(scene, &content.scene)
        .map_err(|_| data_failure(None, "station scoped draws"))?;
    for event in output.into_iter().flat_map(|output| &output.events) {
        if matches!(event, SceneEvent::StopColourEffects) {
            requests.push(8);
        } else if matches!(event, SceneEvent::StartColourEffect(_)) {
            requests.push(9);
        }
    }
    for draw in &listed {
        let (kind, group, shown) = match draw.subject {
            DrawSubject::LargeAsteroids => (LARGE, 0, 0),
            DrawSubject::SmallAsteroids => (SMALL, 0, 0),
            DrawSubject::Backdrop(frame) => {
                (BACKDROP, 0, u16::from(frame == BackdropFrame::Second))
            }
            DrawSubject::Burst(id) => {
                let burst = scene
                    .bursts
                    .iter()
                    .find(|burst| burst.id == id)
                    .ok_or_else(|| data_failure(None, "station scoped burst"))?;
                let sample = super::drawing::burst_sample(burst, &content.scene.tracks[id.group])?
                    .ok_or_else(|| data_failure(None, "station scoped burst sample"))?;
                (BURST, group_id(id.group), sample)
            }
        };
        drawn.extend([
            kind,
            group,
            shown,
            draw.place.x.cast_unsigned(),
            draw.place.y.cast_unsigned(),
        ]);
    }
    let draws_published =
        Publication::from(matches!(output, Some(output) if output.picture.is_some()));
    let plane_handed_over =
        Publication::from(matches!(output, Some(output) if output.plane.is_some()));
    Ok(Vec::from([
        quantity("stage", stage),
        quantity("dark", dark),
        words("colour-requests", requests),
        draws(drawn),
        picture_of(draws_published, plane_handed_over),
    ]))
}
