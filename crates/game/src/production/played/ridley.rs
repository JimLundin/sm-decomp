use super::{Content, Fault, Rules, station};
use actors::ceres::{
    CeresRidley, Fight, FlybyRequests, GetawayView, RidleyColours, RidleyPhase, RidleyRun,
    RidleyTurn,
};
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
            passage_under_way,
            finished,
            picture: actors::ceres::FightPictureInputs::LEFT_UNHURT,
        },
        random.number.0,
        her,
        Fight {
            her_energy,
            hits_taken: 0,
        },
        &content.ridley,
        &rules.ceres,
    );
    if matches!(run.ridley.phase, RidleyPhase::FakeRetreat) {
        return Err(Fault::RidleyGivesUp);
    }
    Ok(run)
}

pub(super) fn turn(run: &RidleyRun) -> RidleyTurn {
    RidleyTurn {
        shake: run.shake,
        touch: run.hit,
        stage: run.getaway.and_then(|getaway| getaway.stage),
        walls: run.backdrop.as_ref().map(station::placed_walls),
        colours: station::ridley_colours(run),
        flyby: run.getaway.map(|getaway| FlybyRequests {
            push: getaway.push,
            shake: getaway.quake,
            body_colours: matches!(getaway.view, GetawayView::Flyby { .. }),
        }),
    }
}

pub(super) fn show(
    colours: RidleyColours,
    run: &RidleyRun,
    content: &Content,
    palette: &mut Palettes,
) -> Result<(), Fault> {
    let owners = content.ceres_colours.owners;
    for laid in actors::ceres::colours_where(colours, run, &content.ridley, owners) {
        palette
            .current
            .lay(&content.owner_sets, laid.over, &laid.colours)
            .map_err(|_| Fault::StationActor)?;
    }
    Ok(())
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
    if requests.body_colours {
        show(RidleyColours::FlybyBody, run, content, palette)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
