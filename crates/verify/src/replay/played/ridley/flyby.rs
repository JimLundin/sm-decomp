mod native;

use super::super::played;
use crate::replay::{
    compare::{Observation, ObservationLanes},
    data_failure,
    result::Outcome,
};
use actors::bosses::ridley::flyby::{GetawayEffects, GetawayView};
use actors::bosses::ridley::getaway::progress::GetawayState;
use actors::bosses::ridley::phase::RidleyPhase;
use game::state::video::{Registers, Video};
use oracle_record::FrameRecord;

pub(in crate::replay::played) use native::{PushOffer, SoundOffer};

pub(crate) fn admit(mut video: Box<Video>, seed: &FrameRecord) -> Result<Box<Video>, Outcome> {
    native::seed_tiles(video.memory.vram.as_mut_slice(), seed)?;
    let physical = crate::ppu::registers(&seed.ppu);
    Ok(Box::new(Video {
        committed: admitted_display(with_physical(video.committed, &physical), seed)?,
        published: with_physical(video.published, &physical),
        ..*video
    }))
}

fn admitted_display(committed: Registers, seed: &FrameRecord) -> Result<Registers, Outcome> {
    Ok(if native::state(seed)?.is_some() {
        Registers {
            mode: native::display(seed)?.mode,
            ..committed
        }
    } else {
        committed
    })
}

const fn with_physical(registers: Registers, physical: &Registers) -> Registers {
    let [front, ..] = physical.scroll;
    let [_, back, third, fourth] = registers.scroll;
    Registers {
        mode: physical.mode,
        mode7: physical.mode7,
        scroll: [front, back, third, fourth],
        ..registers
    }
}

pub(crate) fn observations(
    previous: &FrameRecord,
    current: &FrameRecord,
    live: &super::super::Room<'_>,
    effects: Option<GetawayEffects>,
) -> Result<ObservationLanes<Vec<Observation>>, Outcome> {
    let Some(state @ (native::State::Flying { .. } | native::State::Warning)) =
        native::state(current)?
    else {
        return Ok(ObservationLanes {
            expected: Vec::new(),
            actual: Vec::new(),
        });
    };
    let native::Expected {
        picture,
        fields: expected,
    } = native::expected(previous, current, state)?;
    let actual = effects
        .map(|active| actual(live.state, &live.video.video, active, &picture))
        .transpose()?
        .unwrap_or_default();
    Ok(ObservationLanes { expected, actual })
}

fn actual(
    room: &played::State,
    video: &Video,
    effects: GetawayEffects,
    picture: &native::Picture,
) -> Result<Vec<Observation>, Outcome> {
    let bad = || data_failure(None, "Ridley flyby publication");
    let RidleyPhase::Getaway(state) = room.station.actors.last_ridley().ok_or_else(bad)?.phase
    else {
        return Err(bad());
    };
    let mut fields = native::owned(owned(state)?)?;
    fields.extend(native::published(video, picture)?);
    if let GetawayView::Flyby { zoom, .. } = effects.view {
        fields.push(Observation::quantity(
            "ridley.flyby.zoom",
            i64::from(zoom.units()),
        ));
    }
    let sound = match effects.sound {
        Some(_) => SoundOffer::Flyby,
        None => SoundOffer::Quiet,
    };
    let push = match effects.push {
        Some(_) => PushOffer::Push,
        None => PushOffer::Unchanged,
    };
    fields.extend([sound.observation()?, push.observation()?]);
    Ok(fields)
}

#[cfg(test)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct FlybyDrawing {
    registers: Registers,
    tiles: Vec<Observation>,
}

#[cfg(test)]
pub(crate) fn published(video: &Video) -> Result<FlybyDrawing, Outcome> {
    let tiles = native::Picture::complete_patches().tiles(video.memory.vram.as_slice())?;
    Ok(FlybyDrawing {
        registers: video.published,
        tiles,
    })
}

pub(crate) fn origin(
    room: &played::State,
    video: &Video,
    record: &FrameRecord,
) -> Result<Vec<Observation>, Outcome> {
    let picture = native::Picture::read(record, &native::display(record)?)?;
    let mut fields = native::published(video, &picture)?;
    if let Some(RidleyPhase::Getaway(state)) =
        room.station.actors.last_ridley().map(|ridley| ridley.phase)
    {
        fields.extend(native::owned(owned(state)?)?);
    }
    Ok(fields)
}

fn owned(state: GetawayState) -> Result<native::State, Outcome> {
    Ok(match state {
        GetawayState::GetawayReady(ready) => native::State::Ready {
            baby: native::BabyBeat::Beat(ready.baby),
            wings: native::WingBeat::Beat(ready.wings),
        },
        GetawayState::FlyingPast(flying) => {
            let actors::bosses::ridley::getaway::progress::FlybyTurn(turn) = flying.turn;
            native::State::Flying {
                shown: u16::try_from(flying.shown.get())
                    .map_err(|_| data_failure(None, "Ridley flyby shown count"))?,
                scroll: [flying.scroll.x, flying.scroll.y],
                turn,
                baby: native::BabyBeat::Beat(flying.beats.baby),
                wings: native::WingBeat::Beat(flying.beats.wings),
            }
        }
        GetawayState::WarningReady => native::State::Warning,
    })
}
