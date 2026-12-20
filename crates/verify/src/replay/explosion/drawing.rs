use std::num::Wrapping;

use super::super::compare::{Observation, framed};
use super::super::{data_failure, result::Outcome};
use data::assets::explosion::Station;
use game::production::Production;
use game::production::played::explosion::{AffinePlane, Output, Pages};
use render::light::{FadeCount, ScreenLight};
use scenes::explosion::state::{
    AsteroidField, BackdropFrame, Burst, BurstGroup, BurstShow, BurstTrack, ExplosionStage,
};
use scenes::explosion::{MapRegion, SceneEvent};
use types::program::{At, Step, StepIndex};
use types::{Fixed, fixed};

pub(crate) fn bytes(field: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: format!("explosion.{field}"),
        bytes,
    }
}
pub(crate) fn words(field: &str, values: impl IntoIterator<Item = u16>) -> Observation {
    bytes(
        field,
        values.into_iter().flat_map(u16::to_le_bytes).collect(),
    )
}
pub(crate) fn quantity(field: &str, value: impl Into<i64>) -> Observation {
    Observation::quantity(format!("explosion.{field}"), value.into())
}

pub(crate) fn visible(entries: impl IntoIterator<Item = [u8; 4]>, high: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for (index, [x, y, tile, attributes]) in entries.into_iter().enumerate() {
        if y == game::exact::oam::HIDDEN_Y {
            continue;
        }
        let bits = match high.get(index / 4) {
            Some(&byte) => byte,
            None => 0,
        } >> ((index % 4).saturating_mul(2));
        out.extend([
            u8::try_from(index).unwrap_or_default(),
            x,
            y,
            tile,
            attributes,
            bits & 3,
        ]);
    }
    out
}

fn append_fixed(out: &mut Vec<u16>, value: Fixed) {
    let [a, b, c, d] = value.0.to_le_bytes();
    out.extend([u16::from_le_bytes([c, d]), u16::from_le_bytes([a, b])]);
}

pub(super) const fn group_id(group: BurstGroup) -> u16 {
    match group {
        BurstGroup::First => 1,
        BurstGroup::Middle => 2,
        BurstGroup::Last => 3,
        BurstGroup::Final => 4,
    }
}

#[derive(Default)]
pub(crate) struct HeldPlane(Option<AffinePlane>);

pub(crate) fn actual(
    production: &Production,
    output: Option<&Output>,
    plane: &mut HeldPlane,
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
    let (phase, hold) = match scene.stage {
        ExplosionStage::Pending(_) => (0, 0),
        ExplosionStage::WaitingForMusic => (1, 0),
        ExplosionStage::Revealing => (2, 0),
        ExplosionStage::Station => (3, 0),
        ExplosionStage::Departing => (4, 0),
        ExplosionStage::Holding(hold) => (5, hold.get()),
        ExplosionStage::Dimming => (6, 0),
        ExplosionStage::Complete => (7, 0),
    };
    let mut fields = Vec::from([
        quantity("stage", phase),
        quantity(
            "light",
            match scene.light {
                ScreenLight::Blank(_) => 128,
                ScreenLight::Lit(light) => light.get(),
            },
        ),
        words(
            "context",
            [
                clock.finished_frames,
                u16::from(state.model.carried.destination == types::NamedStart::LandingSite),
                progress.inventory.supplies.energy_capacity.get(),
                u16::from(state.subtitles_enabled()),
                u16::from(scene.stage == ExplosionStage::Complete),
            ],
        ),
        bytes(
            "health",
            framed("explosion.health", &state.model.carried.health)?,
        ),
    ]);
    if let ExplosionStage::Pending(dark) = scene.stage {
        fields.push(quantity("dark", dark.get()));
    }
    if let Some(output) = output {
        if let Some(view) = output.plane() {
            plane.0 = Some(view);
        }
        fields.extend(page_writes(production, &output.pages)?);
        if !matches!(scene.stage, ExplosionStage::Pending(_)) {
            fields.extend(drawn(state, plane, hold, content)?);
        }
        fields.push(ordered_requests(&output.scene.events)?);
    } else {
        fields.push(words("requests", []));
    }
    Ok(fields)
}

fn ordered_requests(source: &[SceneEvent]) -> Result<Observation, Outcome> {
    let mut events = Vec::new();
    for event in source {
        match event {
            SceneEvent::InstallArt(_) => events.push(1),
            SceneEvent::ReplaceSpacePalette(_) => events.push(2),
            SceneEvent::Music(request) => {
                events.push(3);
                events.extend(super::super::music_request::words(request)?);
            }
            SceneEvent::StartStationFlash { center, .. } => events.extend([
                4,
                u16::try_from(center.x.0 >> 16)
                    .map_err(|_| data_failure(None, "station flash x"))?,
                u16::try_from(center.y.0 >> 16)
                    .map_err(|_| data_failure(None, "station flash y"))?,
            ]),
            SceneEvent::InstallMapDrawing { region, .. } => events.push(match region {
                MapRegion::Upper => 5,
                MapRegion::Lower => 6,
            }),
            SceneEvent::BeginZebesFlight => events.push(7),
            SceneEvent::StopColourEffects => events.push(8),
            SceneEvent::StartColourEffect(_) => events.push(9),
        }
    }
    Ok(words("requests", events))
}

fn page_writes(production: &Production, pages: &[Pages]) -> Result<Vec<Observation>, Outcome> {
    let mut fields = Vec::new();
    for page in pages {
        let vram = &production
            .video()
            .ok_or_else(|| data_failure(None, "station published video"))?
            .memory
            .vram;
        fields.extend(published_page(vram, page)?);
    }
    Ok(fields)
}

fn published_page(vram: &[u16], page: &Pages) -> Result<Vec<Observation>, Outcome> {
    let read = |range| {
        vram.get(range)
            .ok_or_else(|| data_failure(None, "station published drawing page"))
    };
    Ok(match page {
        Pages::Station { .. } => {
            let affine = read(0..0x4000)?;
            vec![
                bytes(
                    "map",
                    affine.iter().map(|&word| word.to_le_bytes()[0]).collect(),
                ),
                bytes(
                    "plane-tiles",
                    affine.iter().map(|&word| word.to_le_bytes()[1]).collect(),
                ),
                words("sprite-tiles", read(0x6000..0x8000)?.iter().copied()),
            ]
        }
        Pages::Ship(region, _) => {
            let (field, span) = match region {
                MapRegion::Upper => ("ship-front", 0..0x300),
                MapRegion::Lower => ("empty-lower", 0x300..0x600),
            };
            vec![bytes(
                field,
                read(span)?
                    .iter()
                    .map(|&word| word.to_le_bytes()[0])
                    .collect(),
            )]
        }
    })
}

fn burst_sample(burst: &Burst, track: &BurstTrack) -> Result<Option<u16>, Outcome> {
    match (burst.cursor.at, track.program().showing(burst.cursor)) {
        (At::On(step), Some(BurstShow::Drawing(_))) => u16::try_from(step.0.saturating_add(1))
            .map(Some)
            .map_err(|_| data_failure(None, "station burst sample")),
        (At::On(_), None) => Err(data_failure(None, "station burst sample")),
        _ => Ok(None),
    }
}

fn burst_age(burst: &Burst, track: &BurstTrack) -> Option<i16> {
    let remaining = u32::from(burst.cursor.hold.get());
    let At::On(step) = burst.cursor.at else {
        return i16::try_from(remaining).ok()?.checked_neg();
    };
    let Step::Show { hold, .. } = track.program().0.get(step.0)? else {
        return None;
    };
    let mut pass = 0_u32;
    let mut before = 0_u32;
    let mut prior_passes = 0;
    for (index, row) in track.program().0.iter().enumerate() {
        match row {
            Step::Show { hold, .. } => {
                let frames = u32::from(hold.get());
                pass = pass.checked_add(frames)?;
                before = before.checked_add(earlier_frames(index, step.0, frames))?;
            }
            Step::Repeat {
                from: StepIndex(0),
                times,
            } => {
                prior_passes = match burst.cursor.counter {
                    Some(left) => times.get().checked_sub(left.get())?,
                    None => 0,
                };
            }
            Step::End => break,
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_) => return None,
        }
    }
    let in_show = u32::from(hold.get()).checked_sub(remaining)?;
    let elapsed = pass
        .checked_mul(u32::from(prior_passes))?
        .checked_add(before)?
        .checked_add(in_show)?;
    i16::try_from(elapsed).ok()
}

const fn earlier_frames(index: usize, current: usize, frames: u32) -> u32 {
    if index < current { frames } else { 0 }
}

fn drawn(
    state: &game::production::played::explosion::State,
    plane: &HeldPlane,
    hold: u16,
    content: &Station,
) -> Result<Vec<Observation>, Outcome> {
    let mut fields = Vec::new();
    let scene = &state.model.scene;
    let mut pose = Vec::from([u16::from(scene.pose.angle.0), scene.pose.zoom.get()]);
    append_fixed(&mut pose, scene.pose.scroll.x);
    append_fixed(&mut pose, scene.pose.scroll.y);
    fields.push(words("pose", pose));
    let Some((transform, pivot)) = plane.0 else {
        return Err(data_failure(None, "station plane not yet handed over"));
    };
    let m = transform.matrix;
    let scroll = transform.scroll;
    fields.push(words(
        "transform",
        [m.a, m.b, m.c, m.d, scroll.x, scroll.y, pivot.x, pivot.y].map(i16::cast_unsigned),
    ));
    fields.push(words(
        "timers",
        [
            u16::try_from(scene.age.0).map_err(|_| data_failure(None, "station picture age"))?,
            u16::from(
                matches!(
                    scene.stage,
                    ExplosionStage::WaitingForMusic
                        | ExplosionStage::Revealing
                        | ExplosionStage::Dimming
                ) && scene.fade == FadeCount::ONE,
            ),
            hold,
        ],
    ));
    let mut sky = Vec::new();
    for field in [AsteroidField::Large, AsteroidField::Small] {
        append_fixed(&mut sky, scene.asteroids[field]);
        let y = content.scene.sky.asteroids[field].start.y;
        append_fixed(&mut sky, fixed(Wrapping(y.cast_unsigned()), 0));
    }
    sky.push(u16::from(
        scenes::explosion::backdrop_frame(scene.age) == BackdropFrame::Second,
    ));
    fields.push(words("sky", sky));
    let mut bursts = Vec::new();
    for burst in &scene.bursts {
        let track = &content.scene.tracks[burst.id.group];
        let sample = burst_sample(burst, track)?.unwrap_or_default();
        let age = burst_age(burst, track).ok_or_else(|| data_failure(None, "station burst age"))?;
        bursts.extend([
            group_id(burst.id.group),
            u16::from(burst.id.occurrence.get()),
            age.cast_unsigned(),
            sample,
        ]);
        append_fixed(&mut bursts, burst.position.x);
        append_fixed(&mut bursts, burst.position.y);
    }
    fields.push(words("bursts", bursts));
    fields.push(bytes(
        "oam",
        visible(
            state
                .model
                .carried
                .sprites
                .low
                .iter()
                .map(|e| [e.x, e.y, e.tile, e.attributes]),
            &state.model.carried.sprites.high,
        ),
    ));
    fields.push(words(
        "palette",
        state
            .model
            .carried
            .palette
            .0
            .iter()
            .map(|colour| colour.bits()),
    ));
    Ok(fields)
}
