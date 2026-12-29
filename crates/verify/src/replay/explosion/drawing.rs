use std::num::Wrapping;

use super::super::compare::{Observation, encode, framed};
use super::super::light::ObservedLight;
use super::super::{data_failure, result::Outcome};
use super::{PositionWords, Request, Stage};
use data::assets::explosion::Station;
use game::production::Production;
use game::production::played::explosion::Output;
use render::light::FadeCount;
use render::plane::PlaneAngle;
use scenes::explosion::state::{
    AsteroidField, BackdropFrame, Burst, BurstGroup, BurstShow, BurstTrack, ExplosionScene,
    ExplosionStage, PictureAge,
};
use scenes::explosion::{MapRegion, SceneEvent};
use scenes::zebes::content::SubtitleChoice;
use types::program::clip::Clip;
use types::program::{At, Step, StepIndex, Times};
use types::{Fixed, fixed};

pub(crate) fn bytes(field: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: format!("explosion.{field}"),
        bytes,
    }
}
pub(crate) fn words(field: &str, values: Vec<u16>) -> Observation {
    bytes(
        field,
        values.into_iter().flat_map(u16::to_le_bytes).collect(),
    )
}
pub(crate) fn quantity(field: &str, value: u16) -> Observation {
    Observation::quantity(format!("explosion.{field}"), i64::from(value))
}

const fn fixed_pair(Wrapping(value): Fixed) -> [u16; 2] {
    let [a, b, c, d] = value.to_le_bytes();
    [u16::from_le_bytes([c, d]), u16::from_le_bytes([a, b])]
}

#[derive(serde::Serialize)]
pub(super) struct ObservedBurst {
    pub(super) group: BurstGroup,
    pub(super) occurrence: u16,
    pub(super) age: i16,
    pub(super) picture: Option<u16>,
    pub(super) position: [u16; 4],
}

#[derive(serde::Serialize)]
pub(super) enum StationHandoff {
    InScene,
    Complete,
}

#[derive(serde::Serialize)]
pub(super) enum EscapeRoute {
    LandingSite,
    OtherDestination,
}

impl StationHandoff {
    fn at(stage: ExplosionStage) -> Self {
        if stage == ExplosionStage::Complete {
            Self::Complete
        } else {
            Self::InScene
        }
    }
}

impl EscapeRoute {
    const fn to(destination: types::NamedStart) -> Self {
        match destination {
            types::NamedStart::LandingSite => Self::LandingSite,
            types::NamedStart::StationStart | types::NamedStart::Elsewhere => {
                Self::OtherDestination
            }
        }
    }
}

#[derive(serde::Serialize)]
pub(super) struct Context {
    pub(super) finished: u16,
    pub(super) destination: EscapeRoute,
    pub(super) maximum: u16,
    pub(super) subtitles: SubtitleChoice,
    pub(super) handoff: StationHandoff,
}

pub(super) fn context(context: &Context) -> Result<Observation, Outcome> {
    Observation::encoded("explosion.context", context)
}

#[derive(serde::Serialize)]
pub(super) enum FadeSchedule {
    NoWait,
    Wait(u16),
}

impl FadeSchedule {
    fn of(scene: &scenes::explosion::state::ExplosionState) -> Self {
        if matches!(
            scene.stage,
            ExplosionStage::WaitingForMusic | ExplosionStage::Revealing | ExplosionStage::Dimming
        ) && scene.fade == FadeCount::ONE
        {
            Self::Wait(scene.fade.get())
        } else {
            Self::NoWait
        }
    }
}

#[derive(serde::Serialize)]
struct Timers {
    age: u16,
    fade: FadeSchedule,
    hold: u16,
}

pub(super) fn timers(age: u16, fade: FadeSchedule, hold: u16) -> Result<Observation, Outcome> {
    Observation::encoded("explosion.timers", &Timers { age, fade, hold })
}

pub(super) fn backdrop(sky: Vec<u16>, frame: BackdropFrame) -> Result<Observation, Outcome> {
    let mut at = sky
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<u8>>();
    at.extend(encode("explosion.sky", &frame)?);
    Ok(bytes("sky", at))
}

pub(crate) fn actual(
    production: &Production,
    output: Option<&Output>,
    content: &Station,
) -> Result<Vec<Observation>, Outcome> {
    let Some(run) = production.departure() else {
        return Err(data_failure(None, "station actual scope"));
    };
    let game::production::played::departure::Scene::Station(state) = &run.scene else {
        return Err(data_failure(None, "station actual scope"));
    };
    let progress = production
        .world()
        .progress
        .as_ref()
        .ok_or_else(|| data_failure(None, "station actual progress"))?;
    let clock = production
        .world()
        .frame_clock
        .ok_or_else(|| data_failure(None, "station actual clock"))?;
    let scene = &state.model.scene;
    Ok(Vec::from([
        Observation::encoded("explosion.stage", &Stage::carried(scene.stage))?,
        Observation::encoded("explosion.light", &ObservedLight::carried(scene.light))?,
        context(&Context {
            finished: clock.finished_frames,
            destination: EscapeRoute::to(state.model.carried.destination),
            maximum: progress.inventory.supplies.energy_capacity.get(),
            subtitles: state.subtitles(),
            handoff: StationHandoff::at(scene.stage),
        })?,
        bytes(
            "health",
            framed("explosion.health", &state.model.carried.health)?,
        ),
    ])
    .into_iter()
    .chain(scene_fields(state, output, content)?)
    .collect())
}

fn scene_fields(
    state: &game::production::played::explosion::State,
    output: Option<&Output>,
    content: &Station,
) -> Result<Vec<Observation>, Outcome> {
    let shown = state.model.scene.stage;
    let mut fields = Vec::new();
    if let ExplosionStage::Pending(dark) = shown {
        fields.push(quantity("dark", u16::from(dark.get())));
    }
    match output {
        Some(observed) => {
            if !matches!(shown, ExplosionStage::Pending(_)) {
                fields.extend(drawn(state, content)?);
            }
            fields.push(ordered_requests(&observed.scene.events)?);
        }
        None => {
            fields.push(ordered_requests(&[])?);
        }
    }
    Ok(fields)
}

fn ordered_requests(source: &[SceneEvent]) -> Result<Observation, Outcome> {
    let events = source
        .iter()
        .map(Request::from_scene_event)
        .collect::<Result<Vec<Request>, Outcome>>()?;
    Observation::encoded("explosion.requests", &events)
}

impl Request {
    fn from_scene_event(event: &SceneEvent) -> Result<Self, Outcome> {
        Ok(match event {
            SceneEvent::InstallArt(_) => Self::InstallArt,
            SceneEvent::ReplaceSpacePalette(_) => Self::ReplaceSpacePalette,
            SceneEvent::Music(request) => {
                Self::music(super::super::music_request::QueueEntry::requested(request)?)?
            }
            SceneEvent::StartStationFlash { center, .. } => Self::Flash {
                x: whole(center.x),
                y: whole(center.y),
            },
            SceneEvent::InstallMapDrawing {
                region: MapRegion::Upper,
                ..
            } => Self::UpperMap,
            SceneEvent::InstallMapDrawing {
                region: MapRegion::Lower,
                ..
            } => Self::LowerMap,
            SceneEvent::BeginZebesFlight => Self::BeginFlight,
            SceneEvent::StopColourEffects => Self::StopColours,
            SceneEvent::StartColourEffect(_) => Self::StartColours,
        })
    }
}

fn burst_sample(burst: &Burst, track: &BurstTrack) -> Result<Option<u16>, Outcome> {
    match (burst.cursor.at, track.program().showing(burst.cursor)) {
        (At::On(StepIndex(step)), Some(BurstShow::Drawing(_))) => {
            u16::try_from(step.saturating_add(1))
                .map(Some)
                .map_err(|_| data_failure(None, "station burst sample"))
        }
        (At::On(_), None) => Err(data_failure(None, "station burst sample")),
        _ => Ok(None),
    }
}

fn burst_age(burst: &Burst, track: &BurstTrack) -> Option<i16> {
    let remaining = u32::from(burst.cursor.hold.get());
    let At::On(step @ StepIndex(current)) = burst.cursor.at else {
        return i16::try_from(remaining).ok()?.checked_neg();
    };
    let Step::Show { hold, .. } = track.program().step(step)? else {
        return None;
    };
    let walk = BurstWalk {
        current,
        counter: burst.cursor.counter,
    };
    let frames = track
        .program()
        .steps()
        .iter()
        .enumerate()
        .take_while(|(_, row)| !matches!(row, Step::End))
        .try_fold(BurstFrames::NONE, |sum, (at, row)| walk.after(sum, at, row))?;
    let in_show = u32::from(hold.get()).checked_sub(remaining)?;
    let elapsed = frames
        .pass
        .checked_mul(u32::from(frames.prior_passes))?
        .checked_add(frames.before)?
        .checked_add(in_show)?;
    i16::try_from(elapsed).ok()
}

#[derive(Clone, Copy)]
struct BurstFrames {
    pass: u32,
    before: u32,
    prior_passes: u16,
}

impl BurstFrames {
    const NONE: Self = Self {
        pass: 0,
        before: 0,
        prior_passes: 0,
    };
}

#[derive(Clone, Copy)]
struct BurstWalk {
    current: usize,
    counter: Option<Times>,
}

impl BurstWalk {
    fn after(
        self,
        frames: BurstFrames,
        index: usize,
        row: &Step<Clip<BurstShow>>,
    ) -> Option<BurstFrames> {
        match row {
            Step::Show { hold: duration, .. } => {
                let shown = u32::from(duration.get());
                Some(BurstFrames {
                    pass: frames.pass.checked_add(shown)?,
                    before: frames.before.checked_add(earlier_frames(
                        index,
                        self.current,
                        shown,
                    ))?,
                    prior_passes: frames.prior_passes,
                })
            }
            Step::Repeat {
                from: StepIndex(0),
                times,
            } => Some(BurstFrames {
                pass: frames.pass,
                before: frames.before,
                prior_passes: match self.counter {
                    Some(left) => times.get().checked_sub(left.get())?,
                    None => 0,
                },
            }),
            Step::End => Some(frames),
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_) => None,
        }
    }
}

const fn whole(value: Fixed) -> u16 {
    let [pixel, _] = fixed_pair(value);
    pixel
}

const fn earlier_frames(index: usize, current: usize, frames: u32) -> u32 {
    if index < current { frames } else { 0 }
}

fn drawn(
    state: &game::production::played::explosion::State,
    content: &Station,
) -> Result<Vec<Observation>, Outcome> {
    let scene = &state.model.scene;
    let PlaneAngle(angle) = scene.pose.angle;
    let PictureAge(age) = scene.age;
    let pose = [u16::from(angle), scene.pose.zoom.get()]
        .into_iter()
        .chain(fixed_pair(scene.pose.scroll.x))
        .chain(fixed_pair(scene.pose.scroll.y))
        .collect();
    let fade = FadeSchedule::of(scene);
    let hold = holding(scene.stage);
    let sky = [AsteroidField::Large, AsteroidField::Small]
        .into_iter()
        .flat_map(|field| asteroid_words(scene.asteroids[field], &content.scene, field))
        .collect();
    Ok(Vec::from([
        words("pose", pose),
        timers(
            u16::try_from(age).map_err(|_| data_failure(None, "station picture age"))?,
            fade,
            hold,
        )?,
        backdrop(sky, scenes::explosion::backdrop_frame(scene.age))?,
        Observation::encoded(
            "explosion.bursts",
            &scene
                .bursts
                .iter()
                .map(|burst| observed_burst(burst, &content.scene))
                .collect::<Result<Vec<ObservedBurst>, Outcome>>()?,
        )?,
    ]))
}

const fn holding(stage: ExplosionStage) -> u16 {
    match stage {
        ExplosionStage::Holding(hold) => hold.get(),
        ExplosionStage::Pending(_)
        | ExplosionStage::WaitingForMusic
        | ExplosionStage::Revealing
        | ExplosionStage::Station
        | ExplosionStage::Departing
        | ExplosionStage::Dimming
        | ExplosionStage::Complete => 0,
    }
}

fn asteroid_words(position: Fixed, scene: &ExplosionScene, field: AsteroidField) -> [u16; 4] {
    let [whole, fraction] = fixed_pair(position);
    let start = scene.sky.asteroids[field].start.y.cast_unsigned();
    let [start_whole, start_fraction] = fixed_pair(fixed(Wrapping(start), 0));
    [whole, fraction, start_whole, start_fraction]
}

fn observed_burst(burst: &Burst, scene: &ExplosionScene) -> Result<ObservedBurst, Outcome> {
    let track = &scene.tracks[burst.id.group];
    let position = PositionWords::played(burst.position);
    Ok(ObservedBurst {
        group: burst.id.group,
        occurrence: u16::from(burst.id.occurrence.get()),
        age: burst_age(burst, track).ok_or_else(|| data_failure(None, "station burst age"))?,
        picture: burst_sample(burst, track)?,
        position: position.words(),
    })
}
