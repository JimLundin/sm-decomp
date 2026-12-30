use super::{Content, Fault, Rules, station};
use crate::production::played::station::ActorFault;
use actors::ColourRun;
use actors::bosses::ridley::phase::RidleyPhase;
use actors::bosses::ridley::{CeresRidley, RidleyRun, RidleySetup};
use actors::population::roster::FlybyRequests;
use render::Palettes;

pub(super) fn run(
    ridley: CeresRidley,
    frame: actors::bosses::ridley::RidleyFrame,
    content: &Content,
    rules: &Rules,
) -> Result<RidleyRun, Fault> {
    runs_in(&ridley.phase)?;
    let run = ridley.run(
        frame,
        RidleySetup {
            content: &content.ridley,
            rules: rules.ceres,
            door_program: &content.door_program,
        },
    );
    if matches!(run.ridley.phase, RidleyPhase::FakeRetreat) {
        Err(Fault::Actor(ActorFault::RIDLEY_GIVES_UP))
    } else {
        Ok(run)
    }
}

const fn runs_in(phase: &RidleyPhase) -> Result<(), Fault> {
    match phase {
        RidleyPhase::Attacking(_) => Err(Fault::Actor(ActorFault::RIDLEY_ATTACKS)),
        RidleyPhase::FakeRetreat => Err(Fault::Actor(ActorFault::RIDLEY_GIVES_UP)),
        RidleyPhase::Getaway(
            actors::bosses::ridley::getaway::progress::GetawayState::WarningReady,
        ) => Err(Fault::Actor(ActorFault::WARNING_STATE)),
        RidleyPhase::Getaway(_)
        | RidleyPhase::Awake
        | RidleyPhase::BodyFading { .. }
        | RidleyPhase::EyeFading { .. }
        | RidleyPhase::Holding
        | RidleyPhase::Retreating
        | RidleyPhase::CoastingAbove(_)
        | RidleyPhase::InFlight(_)
        | RidleyPhase::ReadyToRoar { .. }
        | RidleyPhase::Roaring { .. }
        | RidleyPhase::Waiting { .. } => Ok(()),
    }
}

pub(super) fn show(
    run: &ColourRun<render::ColourBand>,
    sets: &render::OwnerSets,
    palette: &mut Palettes,
) -> Result<(), Fault> {
    run.over
        .lay(sets, &mut palette.current, &run.colours)
        .map_err(|_| Fault::Actor(ActorFault::STATION_STATE))
}

#[derive(Clone, Copy)]
pub(super) struct RoomColours<'a> {
    pub content: &'a Content,
    pub sets: &'a render::OwnerSets,
}

pub(super) fn flyby_effects(
    enemies: &station::Enemies,
    samus: &mut player::movement::Samus,
    colours: RoomColours<'_>,
    palette: &mut Palettes,
) -> Result<effects::quake::State, Fault> {
    let mut quake = enemies.quake;
    if let (Some(requests), Some(run)) = (enemies.flyby(), enemies.ridley.as_ref()) {
        if requests.push.is_some() {
            samus.request_getaway();
        }
        flyby_after_moves(
            requests,
            run,
            colours,
            FlybyOwners {
                quake: &mut quake,
                palette,
            },
        )?;
    }
    Ok(quake)
}

pub(super) struct FlybyOwners<'a> {
    pub quake: &'a mut effects::quake::State,
    pub palette: &'a mut Palettes,
}

pub(super) fn flyby_after_moves(
    requests: FlybyRequests,
    run: &RidleyRun,
    RoomColours { content, sets }: RoomColours<'_>,
    FlybyOwners { quake, palette }: FlybyOwners<'_>,
) -> Result<(), Fault> {
    if let Some(request) = requests.shake {
        effects::quake::follow_order(
            quake,
            effects::quake::ShakeOrder::Start {
                kind: request.kind,
                frames: request.duration,
            },
        );
    }
    if let Some(colours) = run.flyby_colours(content.ceres_colours.owners) {
        show(&colours, sets, palette)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
