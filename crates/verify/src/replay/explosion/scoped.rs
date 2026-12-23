use super::super::{compare::Observation, data_failure, result::Outcome};
use super::drawing::quantity;
use super::projections::{phase, sample, track};
use super::{FINISHED, word};
use super::{Request, Stage};
use data::assets::explosion::Station;
use game::production::Production;
use game::production::played::departure::Scene;
use game::production::played::explosion::Output;
use oracle_record::FrameRecord;
use scenes::explosion::state::{
    AsteroidField, BackdropFrame, BurstGroup, BurstShow, ExplosionScene, ExplosionStage,
};
use scenes::explosion::{DrawSubject, SceneDrawDescription, SceneEvent};
use types::program::Step;

const PICTURES: usize = 0x1a5d;
const XS: usize = 0x1a7d;
const YS: usize = 0x1a9d;
const TRACKS: usize = 0x1b1d;
const TIMERS: usize = 0x1b5d;
const PASSES: usize = 0x1b7d;
const SPAWNER: [u16; 3] = [0xce39, 0xce3f, 0xce47];
const BACKDROP_FIRST: u16 = 0x93d1;
const BACKDROP_SECOND: u16 = 0x8fe7;

#[derive(serde::Serialize)]
enum Draw {
    LargeAsteroids,
    Burst { group: BurstGroup, picture: u16 },
    SmallAsteroids,
    Backdrop(BackdropFrame),
}

fn draws(values: &[(Draw, u16, u16)]) -> Result<Observation, Outcome> {
    Observation::encoded("explosion.draws", &values)
}

pub(crate) fn requested(start: &FrameRecord) -> Result<u16, Outcome> {
    word(start, FINISHED)
}

pub(crate) fn expected(
    requested: u16,
    prior: &FrameRecord,
    now: &FrameRecord,
) -> Result<Vec<Observation>, Outcome> {
    let stage = phase(now)?;
    let dark = if stage == Stage::Pending {
        super::dark_left(now, requested)?
    } else {
        0
    };
    let requests = if phase(prior)? == Stage::Pending && stage != Stage::Pending {
        super::colour_requests(prior, now)?
    } else {
        Vec::new()
    };
    let drawn = if stage == Stage::Pending {
        Vec::new()
    } else {
        native_draws(now)?
    };
    Ok(Vec::from([
        Observation::encoded("explosion.stage", &stage)?,
        quantity("dark", dark),
        Observation::encoded("explosion.colour-requests", &requests)?,
        draws(&drawn)?,
        {
            let published =
                if stage != Stage::Pending && super::super::played::platform::finished(now) {
                    Publication::HandedOver
                } else {
                    Publication::Held
                };
            picture_of(published, published)?
        },
    ]))
}

fn native_draws(record: &FrameRecord) -> Result<Vec<(Draw, u16, u16)>, Outcome> {
    let mut drawn = Vec::new();
    for slot in (0..16_usize).rev() {
        drawn.extend(native_draw(record, slot)?);
    }
    Ok(drawn)
}

fn native_draw(record: &FrameRecord, slot: usize) -> Result<Option<(Draw, u16, u16)>, Outcome> {
    let at = |base: usize| word(record, base.saturating_add(slot.saturating_mul(2)));
    let picture = at(PICTURES)?;
    if picture == 0 {
        return Ok(None);
    }
    let draw = match slot {
        15 => Draw::LargeAsteroids,
        1 => Draw::SmallAsteroids,
        0 => Draw::Backdrop(match picture {
            BACKDROP_FIRST => BackdropFrame::First,
            BACKDROP_SECOND => BackdropFrame::Second,
            _ => return Err(data_failure(Some(record.index), "native station backdrop")),
        }),
        _ => {
            let pointer = at(TRACKS)?;
            if SPAWNER.contains(&pointer) {
                return Ok(None);
            }
            let burst = track(pointer, at(TIMERS)?, at(PASSES)?)
                .ok_or_else(|| data_failure(Some(record.index), "native station burst track"))?;
            let sample_picture = sample(burst.group, picture)
                .ok_or_else(|| data_failure(Some(record.index), "native station burst picture"))?;
            Draw::Burst {
                group: burst.group,
                picture: sample_picture,
            }
        }
    };
    Ok(Some((draw, at(XS)?, at(YS)?)))
}

#[derive(Clone, Copy, serde::Serialize)]
enum Publication {
    Held,
    HandedOver,
}

fn picture_of(draws: Publication, plane: Publication) -> Result<Observation, Outcome> {
    Observation::encoded("explosion.picture", &[draws, plane])
}

fn drawing_id(draw: &SceneDrawDescription, scene: &ExplosionScene) -> Option<Draw> {
    let sky = &scene.sky;
    let (drawing, id) = match draw.subject {
        DrawSubject::LargeAsteroids => (
            &sky.asteroids[AsteroidField::Large].drawing,
            Draw::LargeAsteroids,
        ),
        DrawSubject::SmallAsteroids => (
            &sky.asteroids[AsteroidField::Small].drawing,
            Draw::SmallAsteroids,
        ),
        DrawSubject::Backdrop(frame) => (&sky.backdrop.drawings[frame], Draw::Backdrop(frame)),
        DrawSubject::Burst(id) => {
            let track = &scene.tracks[id.group];
            let mut samples = track.program().steps().iter().enumerate().filter(|(_, step)| {
                matches!(step, Step::Show { shows: BurstShow::Drawing(art), .. } if art.reference == draw.drawing)
            });
            let (index, _) = samples.next()?;
            if samples.next().is_some() || draw.colours != track.palette {
                return None;
            }
            let shown = u16::try_from(index.checked_add(1)?).ok()?;
            return Some(Draw::Burst {
                group: id.group,
                picture: shown,
            });
        }
    };
    if drawing.reference != draw.drawing || draw.colours != sky.palette {
        None
    } else {
        Some(id)
    }
}

pub(crate) fn actual(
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
    let scene = &station.model.scene;
    let stage = Stage::carried(scene.stage);
    let dark = if let ExplosionStage::Pending(left) = scene.stage {
        left.get()
    } else {
        0
    };
    let mut requests = Vec::new();
    let mut drawn = Vec::new();
    for event in output
        .into_iter()
        .flat_map(|observed| &observed.scene.events)
    {
        if matches!(event, SceneEvent::StopColourEffects) {
            requests.push(Request::StopColours);
        } else if matches!(event, SceneEvent::StartColourEffect(_)) {
            requests.push(Request::StartColours);
        }
    }
    let held;
    let descriptions = match output {
        Some(observed) => &observed.scene.draws,
        None => {
            held = content
                .scene
                .held_draws(scene)
                .map_err(|_| data_failure(None, "held station draws"))?;
            &held
        }
    };
    for draw in descriptions {
        let subject = drawing_id(draw, &content.scene)
            .ok_or_else(|| data_failure(None, "station scoped drawing reference"))?;
        drawn.push((
            subject,
            draw.place.x.cast_unsigned(),
            draw.place.y.cast_unsigned(),
        ));
    }
    let draws_published = if matches!(output, Some(observed) if observed.scene.picture.is_some()) {
        Publication::HandedOver
    } else {
        Publication::Held
    };
    let plane_handed_over = if matches!(output, Some(observed) if observed.plane().is_some()) {
        Publication::HandedOver
    } else {
        Publication::Held
    };
    Ok(Vec::from([
        Observation::encoded("explosion.stage", &stage)?,
        quantity("dark", dark),
        Observation::encoded("explosion.colour-requests", &requests)?,
        draws(&drawn)?,
        picture_of(draws_published, plane_handed_over)?,
    ]))
}
