use super::{Content, Fault, Rules, station};
use crate::production::ridley;
use boss_ceres_ridley::{
    CeresRidley, Fight, FlybyRequests, GetawayEffects, GetawayView, RidleyColours, RidleyPhase,
    RidleyRun, RidleyTurn,
};
use rooms::doors::Palette;

pub(super) fn run(
    ridley: CeresRidley,
    running: station::Running<'_>,
    (random, finished): (shared_random::RandomSequence, boss_ceres_ridley::GameFrames),
    her_energy: u16,
    content: &Content,
    rules: &Rules,
) -> Result<RidleyRun, Fault> {
    match ridley.phase {
        RidleyPhase::Attacking(_) => return Err(Fault::RidleyAttacks),
        RidleyPhase::FakeRetreat => return Err(Fault::RidleyGivesUp),
        RidleyPhase::Getaway(boss_ceres_ridley::ceres_getaway::GetawayState::WarningReady) => {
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
        boss_ceres_ridley::RidleyFrame {
            passage_under_way,
            finished,
            picture: boss_ceres_ridley::FightPictureInputs::LEFT_UNHURT,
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
    palette: &mut Palette,
) -> Result<(), Fault> {
    let missing = || Fault::StationActor;
    match colours {
        RidleyColours::Baby => ridley::show_baby(
            run.colours.ok_or_else(missing)?,
            &content.rooms.actors.ceres_ridley,
            palette,
        ),
        RidleyColours::Eye => ridley::show_eye(run.eye_colours.ok_or_else(missing)?, palette),
        RidleyColours::Body => ridley::show_body(run.body_colours.ok_or_else(missing)?, palette),
        RidleyColours::GetawayBody
        | RidleyColours::GetawayWalls
        | RidleyColours::GetawaySpriteWalls => {
            let backdrop = run.backdrop.ok_or_else(missing)?;
            ridley::show_getaway(colours, backdrop.colours, palette);
        }
        RidleyColours::FlybyBody => match run.getaway.map(|getaway| getaway.view) {
            Some(GetawayView::Flyby { body_colours, .. }) => {
                ridley::show_flyby(&body_colours, palette);
            }
            _ => return Err(missing()),
        },
    }
    Ok(())
}

pub(super) fn flyby_effects(
    enemies: &station::Enemies,
    samus: &mut player::movement::Samus,
    palette: &mut Palette,
) -> effects::quake::State {
    let mut quake = enemies.quake;
    if let (Some(requests), Some(effects)) = (
        enemies.flyby(),
        enemies.ridley.as_ref().and_then(|run| run.getaway),
    ) {
        if requests.push.is_some() {
            samus.request_getaway();
        }
        flyby_after_moves(requests, &effects, &mut quake, palette);
    }
    quake
}

pub(super) fn flyby_after_moves(
    requests: FlybyRequests,
    effects: &GetawayEffects,
    quake: &mut effects::quake::State,
    palette: &mut Palette,
) {
    if let Some(request) = requests.shake {
        effects::quake::start_or_stop(
            quake,
            effects::quake::ShakeOrder::Start {
                kind: request.kind,
                frames: request.duration,
            },
        );
    }
    if let GetawayView::Flyby { body_colours, .. } = effects.view
        && requests.body_colours
    {
        ridley::show_flyby(&body_colours, palette);
    }
}

#[cfg(test)]
mod tests;
