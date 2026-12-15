use super::{Content, Fault, Rules, station};
use actors::ColourRun;
use actors::ceres::{CeresRidley, Fight, FlybyRequests, RidleyPhase, RidleyRun, RidleyTurn};
use render::Palettes;

pub(super) fn run(
    ridley: CeresRidley,
    running: station::Running<'_>,
    (random, finished): (shared_random::RandomSequence, actors::ceres::GameFrames),
    her_energy: u16,
    content: &Content,
    rules: &Rules,
) -> Result<RidleyRun, Fault> {
    match ridley.phase {
        RidleyPhase::Attacking(_) => return Err(Fault::RidleyAttacks),
        RidleyPhase::FakeRetreat => return Err(Fault::RidleyGivesUp),
        RidleyPhase::Getaway(actors::ceres::ceres_getaway::GetawayState::WarningReady) => {
            return Err(Fault::RidleyWarning);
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
    let (passage_under_way, her) = match running {
        station::Running::Play(her) => (false, her),
        station::Running::Passage => (true, None),
    };
    let run = ridley.run(
        actors::ceres::RidleyFrame {
            passage: passage_under_way.into(),
            finished,
            picture: actors::ceres::FightPictureInputs::LEFT_UNHURT,
        },
        (
            random.number.0,
            her,
            Fight {
                her_energy,
                hits_taken: 0,
            },
        ),
        (&content.ridley, &rules.ceres),
    );
    if matches!(run.ridley.phase, RidleyPhase::FakeRetreat) {
        return Err(Fault::RidleyGivesUp);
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
        .map_err(|_| Fault::StationActor)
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
        flyby_after_moves(requests, run, content, &mut quake, palette)?;
    }
    Ok(quake)
}

pub(super) fn flyby_after_moves(
    requests: FlybyRequests,
    run: &RidleyRun,
    content: &Content,
    quake: &mut effects::quake::State,
    palette: &mut Palettes,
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
