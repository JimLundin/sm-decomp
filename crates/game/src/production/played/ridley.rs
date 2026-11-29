//! Ceres Ridley and the baby in his hold.
//!
//! In Ridley's room he runs first of the room's enemies, the baby in his hold, and the door of
//! his room after him. Fetching his room's contents places him: the HUD meets a boss, the
//! stage is calm and his room's colours are the fade's goal. The baby's colours go to the
//! screen as it glows, and his own as his eye and his body fade in. From his body's fade on his
//! tail rests behind him. At take-off it swings loose and can whip toward her. Once he is
//! tangible, the moved tip can hit her. Her energy and motion read the same hit.

use super::{Content, Fault, Rules, samus, station};
use crate::production::ridley;
use boss_ceres_ridley::{
    CeresRidley, Fight, FlybyRequests, GetawayEffects, GetawayView, RidleyColours, RidleyPhase,
    RidleyRun, RidleyTurn,
};
use world_doors::Palette;

/// One run of Ridley, the baby in his hold, his tail reading her in a frame of play. His
/// fight's music and his roar are produced for audio along with his tail swish, the frame's hit
/// for her energy and her motion, and the shake he starts for the room's quake. In flight he
/// reads her energy as the frame starts it (samus-health) and his hits taken held at 0. A run
/// that starts in an attack is a later part's. Giving up starts his retreat on the same run.
pub(super) fn run(
    ridley: CeresRidley,
    running: station::Running<'_>,
    (random, finished): (types::RandomSequence, types::GameFrames),
    her_energy: u16,
    content: &Content,
    rules: &Rules,
) -> Result<RidleyRun, Fault> {
    match ridley.phase {
        RidleyPhase::Attacking(_) => return Err(Fault::RidleyAttacks),
        RidleyPhase::FakeRetreat => return Err(Fault::RidleyGivesUp),
        RidleyPhase::Getaway(types::ceres_getaway::GetawayState::WarningReady) => {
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
            // #995 residual: no producer exists for her shots on him, so his hits taken stay 0.
            // A typed refusal where his hover reads them would turn ridley/alternate-hover-hit
            // Unsupported.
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

/// His turn as the station's model reads it.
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

/// One of his colour sets to the screen, from his run.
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
        )
        .map_err(|ridley::ColourFault| Fault::BabyColours)?,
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

/// A flyby turn's requests, carried out after her moves (`FlybyEffects`): the push aside for
/// her movement, the shake for the room's quake and the picture's body colours.
pub(super) fn flyby_effects(
    enemies: &station::Enemies,
    samus: &mut samus_movement::Samus,
    palette: &mut Palette,
) -> world_quake::State {
    let mut quake = enemies.quake;
    if let (Some(requests), Some(effects)) =
        (enemies.flyby(), enemies.ridley.and_then(|run| run.getaway))
    {
        if requests.push.is_some() {
            samus::GetawayPass.arm(samus);
        }
        flyby_after_moves(requests, &effects, &mut quake, palette);
    }
    quake
}

/// The flyby's shake and body colours, after her moves.
pub(super) fn flyby_after_moves(
    requests: FlybyRequests,
    effects: &GetawayEffects,
    quake: &mut world_quake::State,
    palette: &mut Palette,
) {
    if let Some(request) = requests.shake {
        world_quake::start_or_stop(
            quake,
            world_quake::ShakeOrder::Start {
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
