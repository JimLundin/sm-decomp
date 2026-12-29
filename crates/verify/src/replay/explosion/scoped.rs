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
    AsteroidField, BackdropFrame, BurstGroup, BurstShow, DrawingReference, ExplosionScene,
    ExplosionStage, SkyContent,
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
                if stage != Stage::Pending && super::super::played::platform::is_finished(now) {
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

fn slot_word(record: &FrameRecord, slot: usize, base: usize) -> Result<u16, Outcome> {
    word(record, base.saturating_add(slot.saturating_mul(2)))
}

fn native_draw(record: &FrameRecord, slot: usize) -> Result<Option<DrawObservation>, Outcome> {
    match slot_word(record, slot, PICTURES)? {
        0 => Ok(None),
        picture => shown_draw(record, slot, picture),
    }
}

fn shown_draw(
    record: &FrameRecord,
    slot: usize,
    picture: u16,
) -> Result<Option<DrawObservation>, Outcome> {
    let draw = match slot {
        15 => Some(Draw::LargeAsteroids),
        1 => Some(Draw::SmallAsteroids),
        0 => Some(Draw::Backdrop(backdrop(record, picture)?)),
        _ => burst_draw(record, slot, picture)?,
    };
    match draw {
        Some(subject) => Ok(Some(DrawObservation {
            subject,
            place: Pair {
                x: slot_word(record, slot, XS)?,
                y: slot_word(record, slot, YS)?,
            },
        })),
        None => Ok(None),
    }
}

fn backdrop(record: &FrameRecord, picture: u16) -> Result<BackdropFrame, Outcome> {
    match picture {
        BACKDROP_FIRST => Ok(BackdropFrame::First),
        BACKDROP_SECOND => Ok(BackdropFrame::Second),
        _ => Err(data_failure(Some(record.index), "native station backdrop")),
    }
}

fn burst_draw(record: &FrameRecord, slot: usize, picture: u16) -> Result<Option<Draw>, Outcome> {
    let pointer = slot_word(record, slot, TRACKS)?;
    if SPAWNER.contains(&pointer) {
        Ok(None)
    } else {
        let burst = track(
            pointer,
            slot_word(record, slot, TIMERS)?,
            slot_word(record, slot, PASSES)?,
        )
        .ok_or_else(|| data_failure(Some(record.index), "native station burst track"))?;
        let sample_picture = sample(burst.group, picture)
            .ok_or_else(|| data_failure(Some(record.index), "native station burst picture"))?;
        Ok(Some(Draw::Burst {
            group: burst.group,
            picture: sample_picture,
        }))
    }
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
    match draw.subject {
        DrawSubject::LargeAsteroids => sky_draw(
            draw,
            sky,
            &sky.asteroids[AsteroidField::Large].drawing.reference,
            Draw::LargeAsteroids,
        ),
        DrawSubject::SmallAsteroids => sky_draw(
            draw,
            sky,
            &sky.asteroids[AsteroidField::Small].drawing.reference,
            Draw::SmallAsteroids,
        ),
        DrawSubject::Backdrop(frame) => sky_draw(
            draw,
            sky,
            &sky.backdrop.drawings[frame].reference,
            Draw::Backdrop(frame),
        ),
        DrawSubject::Burst(id) => burst_id(draw, scene, id.group),
    }
}

fn sky_draw(
    draw: &SceneDrawDescription,
    sky: &SkyContent,
    reference: &DrawingReference,
    id: Draw,
) -> Option<Draw> {
    if reference != &draw.drawing || draw.colours != sky.palette {
        None
    } else {
        Some(id)
    }
}

fn burst_id(
    draw: &SceneDrawDescription,
    scene: &ExplosionScene,
    group: BurstGroup,
) -> Option<Draw> {
    let track = &scene.tracks[group];
    let mut samples = track.program().steps().iter().enumerate().filter(|(_, step)| matches!(step, Step::Show { shows: BurstShow::Drawing(art), .. } if art.reference == draw.drawing));
    let (index, _) = samples.next()?;
    if samples.next().is_some() || draw.colours != track.palette {
        None
    } else {
        let shown = u16::try_from(index.checked_add(1)?).ok()?;
        Some(Draw::Burst {
            group,
            picture: shown,
        })
    }
}

fn draw_observations(
    descriptions: &[SceneDrawDescription],
    scene: &ExplosionScene,
) -> Result<Vec<DrawObservation>, Outcome> {
    descriptions
        .iter()
        .map(|draw| draw_observation(draw, scene))
        .collect()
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
    let dark = pending_dark(scene.stage);
    let requests: Vec<Request> = output
        .into_iter()
        .flat_map(|observed| &observed.scene.events)
        .filter_map(colour_request)
        .collect();
    let drawn = scoped_draws(output, content, scene)?;
    let draws_published = match output.map(|observed| observed.scene.picture.as_ref()) {
        Some(Some(_)) => Publication::HandedOver,
        Some(None) | None => Publication::Held,
    };
    let plane_handed_over = match output.map(Output::plane) {
        Some(Some(_)) => Publication::HandedOver,
        Some(None) | None => Publication::Held,
    };
    Ok(Vec::from([
        Observation::encoded("explosion.stage", &stage)?,
        quantity("dark", u16::from(dark)),
        Observation::encoded("explosion.colour-requests", &requests)?,
        draws(&drawn)?,
        PicturePublication {
            draws: draws_published,
            plane: plane_handed_over,
        }
        .observation()?,
    ]))
}

const fn pending_dark(stage: ExplosionStage) -> u8 {
    match stage {
        ExplosionStage::Pending(left) => left.get(),
        ExplosionStage::WaitingForMusic
        | ExplosionStage::Revealing
        | ExplosionStage::Station
        | ExplosionStage::Departing
        | ExplosionStage::Holding(_)
        | ExplosionStage::Dimming
        | ExplosionStage::Complete => 0,
    }
}

fn scoped_draws(
    output: Option<&Output>,
    content: &Station,
    scene: &scenes::explosion::state::ExplosionState,
) -> Result<Vec<DrawObservation>, Outcome> {
    match output {
        Some(observed) => draw_observations(&observed.scene.draws, &content.scene),
        None => draw_observations(
            &content
                .scene
                .held_draws(scene)
                .map_err(|_| data_failure(None, "held station draws"))?,
            &content.scene,
        ),
    }
}
