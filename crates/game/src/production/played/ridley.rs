use super::{Content, Fault, Rules, station};
use crate::production::played::station::ActorFault;
use actors::ColourRun;
use actors::bosses::ridley::flight::Fight;
use actors::bosses::ridley::phase::RidleyPhase;
use actors::bosses::ridley::{CeresRidley, RidleyRun};
use actors::population::roster::{FlybyRequests, RidleyTurn};
use render::Palettes;

pub(super) fn run(
    ridley: CeresRidley,
    frame: actors::bosses::ridley::RidleyFrame,
    (random, her, fight): (
        shared_random::RandomSequence,
        Option<&actors::population::contact::Her>,
        Fight,
    ),
    (content, rules): (&Content, &Rules),
) -> Result<RidleyRun, Fault> {
    match ridley.phase {
        RidleyPhase::Attacking(_) => return Err(Fault::Actor(ActorFault::RIDLEY_ATTACKS)),
        RidleyPhase::FakeRetreat => return Err(Fault::Actor(ActorFault::RIDLEY_GIVES_UP)),
        RidleyPhase::Getaway(
            actors::bosses::ridley::getaway::progress::GetawayState::WarningReady,
        ) => {
            return Err(Fault::Actor(ActorFault::WARNING_STATE));
        }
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
        | RidleyPhase::Waiting { .. } => {}
    }
    let run = ridley.run(
        frame,
        (random.number.0, her, fight),
        (&content.ridley, &rules.ceres),
    );
    if matches!(run.ridley.phase, RidleyPhase::FakeRetreat) {
        return Err(Fault::Actor(ActorFault::RIDLEY_GIVES_UP));
    }
    Ok(run)
}

pub(super) fn turn(run: &RidleyRun, content: &Content) -> RidleyTurn {
    RidleyTurn {
        shake: run.shake,
        touch: run.hit,
        stage: run.getaway.and_then(|getaway| getaway.stage),
        walls: run.backdrop.as_ref().map(station::placed_walls),
        colours: run.colour_runs(&content.ridley, content.ceres_colours.owners),
        flyby: run.getaway.map(|getaway| FlybyRequests {
            push: getaway.push,
            shake: getaway.quake,
            body_colours: getaway.view.colour_update(),
        }),
    }
}

pub(super) fn show(
    run: &ColourRun,
    content: &Content,
    palette: &mut Palettes,
) -> Result<(), Fault> {
    palette
        .current
        .lay(&content.owner_sets, run.over, &run.colours)
        .map_err(|_| Fault::Actor(ActorFault::STATION_STATE))
}

pub(super) fn flyby_effects(
    enemies: &station::Enemies,
    samus: &mut player::movement::Samus,
    content: &Content,
    palette: &mut Palettes,
) -> Result<effects::quake::State, Fault> {
    let mut quake = enemies.quake;
    if let (Some(requests), Some(run)) = (enemies.flyby(), enemies.ridley.as_ref()) {
        if requests.push.is_some() {
            samus.request_getaway();
        }
        flyby_after_moves(requests, run, content, (&mut quake, palette))?;
    }
    Ok(quake)
}

pub(super) fn flyby_after_moves(
    requests: FlybyRequests,
    run: &RidleyRun,
    content: &Content,
    (quake, palette): (&mut effects::quake::State, &mut Palettes),
) -> Result<(), Fault> {
    if let Some(request) = requests.shake {
        effects::quake::start_or_stop(
            quake,
            effects::quake::ShakeOrder::Start {
                kind: request.kind,
                frames: request.duration,
            },
        );
    }
    if let Some(run) = run.flyby_colours(content.ceres_colours.owners) {
        show(&run, content, palette)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
