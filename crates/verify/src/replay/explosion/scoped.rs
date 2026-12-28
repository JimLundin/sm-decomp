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
use types::Pair;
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

#[derive(serde::Serialize)]
struct DrawObservation {
    subject: Draw,
    place: Pair<u16>,
}

fn draws(values: &[DrawObservation]) -> Result<Observation, Outcome> {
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
            PicturePublication::recorded(published).observation()?
        },
    ]))
}

fn native_draws(record: &FrameRecord) -> Result<Vec<DrawObservation>, Outcome> {
    (0..16_usize)
        .rev()
        .filter_map(|slot| native_draw(record, slot).transpose())
        .collect()
}

fn native_draw(record: &FrameRecord, slot: usize) -> Result<Option<DrawObservation>, Outcome> {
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
    Ok(Some(DrawObservation {
        subject: draw,
        place: Pair {
            x: at(XS)?,
            y: at(YS)?,
        },
    }))
}

#[derive(Clone, Copy, serde::Serialize)]
enum Publication {
    Held,
    HandedOver,
}

#[derive(serde::Serialize)]
struct PicturePublication {
    draws: Publication,
    plane: Publication,
}

impl PicturePublication {
    const fn recorded(publication: Publication) -> Self {
        Self {
            draws: publication,
            plane: publication,
        }
    }

    fn observation(&self) -> Result<Observation, Outcome> {
        Observation::encoded("explosion.picture", self)
    }
}

const fn colour_request(event: &SceneEvent) -> Option<Request> {
    match event {
        SceneEvent::StopColourEffects => Some(Request::StopColours),
        SceneEvent::StartColourEffect(_) => Some(Request::StartColours),
        SceneEvent::InstallArt(_)
        | SceneEvent::ReplaceSpacePalette(_)
        | SceneEvent::Music(_)
        | SceneEvent::StartStationFlash { .. }
        | SceneEvent::InstallMapDrawing { .. }
        | SceneEvent::BeginZebesFlight => None,
    }
}

fn draw_observation(
    draw: &SceneDrawDescription,
    scene: &ExplosionScene,
) -> Result<DrawObservation, Outcome> {
    let subject = drawing_id(draw, scene)
        .ok_or_else(|| data_failure(None, "station scoped drawing reference"))?;
    Ok(DrawObservation {
        subject,
        place: Pair {
            x: draw.place.x.cast_unsigned(),
            y: draw.place.y.cast_unsigned(),
        },
    })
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
            let mut samples = track.program().steps().iter().enumerate().filter(|(_, step)| matches!(step, Step::Show { shows: BurstShow::Drawing(art), .. } if art.reference == draw.drawing));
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
    let dark = match scene.stage {
        ExplosionStage::Pending(left) => left.get(),
        ExplosionStage::WaitingForMusic
        | ExplosionStage::Revealing
        | ExplosionStage::Station
        | ExplosionStage::Departing
        | ExplosionStage::Holding(_)
        | ExplosionStage::Dimming
        | ExplosionStage::Complete => 0,
    };
    let requests: Vec<Request> = output
        .into_iter()
        .flat_map(|observed| &observed.scene.events)
        .filter_map(colour_request)
        .collect();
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
    let drawn = descriptions
        .iter()
        .map(|draw| draw_observation(draw, &content.scene))
        .collect::<Result<Vec<DrawObservation>, Outcome>>()?;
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
        PicturePublication {
            draws: draws_published,
            plane: plane_handed_over,
        }
        .observation()?,
    ]))
}
