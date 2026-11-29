//! The station's scoped case: its dark wait, its light request and its ordered draws, read
//! from the record and from production in the same terms.

use super::super::{compare::Observation, data_failure, result::Outcome};
use super::drawing::{quantity, words};
use super::projections::{phase, sample, track};
use super::{FINISHED, word};
use data::assets::explosion::Station;
use game::production::Production;
use game::production::played::departure::Scene;
use game::production::played::explosion::Output;
use oracle_record::FrameRecord;
use screens_explosion::{BurstFrame, DrawSubject, PublishedPicture, SceneEvent};
use types::explosion::{BackdropFrame, BurstGroup, ExplosionStage};

/// The cinematic sprite slots' picture, X and Y words, and their track pointer, timer and
/// pass count.
const PICTURES: usize = 0x1a5d;
const XS: usize = 0x1a7d;
const YS: usize = 0x1a9d;
const TRACKS: usize = 0x1b1d;
const TIMERS: usize = 0x1b5d;
const PASSES: usize = 0x1b7d;
/// The spawner's track pointers in slot 14, which draw nothing.
const SPAWNER: [u16; 3] = [0xce39, 0xce3f, 0xce47];
/// The purple background's two pictures.
const BACKDROP_FIRST: u16 = 0x93d1;
const BACKDROP_SECOND: u16 = 0x8fe7;

/// The OAM low table's bytes: 128 entries of four.
const OAM_LOW_TABLE: usize = 512;

const LARGE: u16 = 1;
const BURST: u16 = 2;
const SMALL: u16 = 3;
const BACKDROP: u16 = 4;

fn draws(values: Vec<u16>) -> Observation {
    words("draws", values)
}

/// The recorded stage, dark wait, light request and draws after `now`. The dark wait has no
/// RAM word: it is the finished frames counted since `request`, the cut that set the stage.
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
    let mut drawn = Vec::new();
    if stage != 0 {
        for slot in (0..16_usize).rev() {
            let at = |base: usize| word(now, base.saturating_add(slot.saturating_mul(2)));
            let picture = at(PICTURES)?;
            if picture == 0 {
                continue;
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
                        _ => return Err(data_failure(Some(now.index), "native station backdrop")),
                    },
                ),
                _ => {
                    let pointer = at(TRACKS)?;
                    if SPAWNER.contains(&pointer) {
                        continue;
                    }
                    let (group, _) = track(pointer, at(TIMERS)?, at(PASSES)?).ok_or_else(|| {
                        data_failure(Some(now.index), "native station burst track")
                    })?;
                    let shown = sample(group, picture).ok_or_else(|| {
                        data_failure(Some(now.index), "native station burst picture")
                    })?;
                    (
                        BURST,
                        u16::try_from(group.saturating_add(1)).unwrap_or_default(),
                        shown,
                    )
                }
            };
            drawn.extend([kind, group, shown, at(XS)?, at(YS)?]);
        }
    }
    Ok(vec![
        quantity("stage", stage),
        quantity("dark", dark),
        words("colour-requests", requests),
        draws(drawn),
        picture(low_table(prior)? != low_table(now)?),
    ])
}

/// Whether the cut published its picture, the record's one fact for both production words.
fn picture(published: bool) -> Observation {
    picture_of(published, published)
}

/// Whether the cut's report published its draws, and whether the engine handed over the plane
/// with them.
fn picture_of(draws: bool, plane: bool) -> Observation {
    words("picture", [u16::from(draws), u16::from(plane)])
}

/// The record's OAM low table, which changes exactly on a cut that publishes its picture.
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

/// Production's stage, dark wait, light request and draws, the output when the cut published
/// one.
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
    let scene = &station.scene.0;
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
    let listed = match output.map(|output| &output.picture) {
        Some(PublishedPicture::Draws(published)) => published.clone(),
        Some(PublishedPicture::None) | None => screens_explosion::draws(scene, &content.scene)
            .map_err(|_| data_failure(None, "station scoped draws"))?,
    };
    for event in output.map_or(&[][..], |output| &output.events) {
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
                let BurstFrame::Showing(index) =
                    screens_explosion::burst_frame(&content.scene.tracks[id.group], burst.age)
                else {
                    return Err(data_failure(None, "station scoped burst sample"));
                };
                (
                    BURST,
                    group_id(id.group),
                    u16::try_from(index.saturating_add(1)).unwrap_or_default(),
                )
            }
        };
        let [x, column_high, ..] = draw.origin.column.to_le_bytes();
        drawn.extend([
            kind,
            group,
            shown,
            u16::from_le_bytes([x, column_high]),
            u16::from(draw.origin.row),
        ]);
    }
    let draws_published = matches!(
        output.map(|output| &output.picture),
        Some(PublishedPicture::Draws(_))
    );
    let plane_handed_over = output.is_some_and(|output| output.plane.is_some());
    Ok(vec![
        quantity("stage", stage),
        quantity("dark", dark),
        words("colour-requests", requests),
        draws(drawn),
        picture_of(draws_published, plane_handed_over),
    ])
}
