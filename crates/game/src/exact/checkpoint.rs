use crate::production::{AdmissionFault, ProductionContent, SceneContent, Selection, System};
use crate::{IntroState, ModeState, State};
use canonical::CheckpointBytes;
use flow::modes::OpeningMusicState;
use flow::modes::SavedOpeningMusicState;

pub(crate) fn restore_seed(
    content: &ProductionContent,
    state: &CheckpointBytes,
    selection: Selection,
) -> Result<Box<State<OpeningMusicState>>, AdmissionFault> {
    let world = canonical::from_bytes::<Box<State<SavedOpeningMusicState>>>(state)
        .map_err(AdmissionFault::Checkpoint)?;
    let mut restored_world = restore_music(*world, content)?;
    if selection.contains(System::Scene) {
        match (&content.scene, &mut restored_world.mode) {
            (
                Some(SceneContent::IntroRooms(intro_content)),
                Some(ModeState::Intro(IntroState::Rooms(rooms_state))),
            ) => {
                let movement = restored_world
                    .movement
                    .as_ref()
                    .ok_or(AdmissionFault::MissingSystemState(System::Movement))?;
                rooms_state
                    .restore_movement(movement, intro_content)
                    .map_err(AdmissionFault::IntroRooms)?;
            }
            (
                Some(SceneContent::FrontEnd(front_end_content)),
                Some(ModeState::FrontEnd(front_end_state)),
            ) => front_end_state
                .reattach(front_end_content)
                .map_err(AdmissionFault::FrontEnd)?,
            _ => {}
        }
    }
    Ok(Box::new(restored_world))
}

pub(crate) fn save_world(
    world: &State<OpeningMusicState>,
) -> Result<CheckpointBytes, canonical::EncodeError> {
    canonical::try_to_bytes(world)
}

fn restore_music(
    world: State<SavedOpeningMusicState>,
    content: &ProductionContent,
) -> Result<State<OpeningMusicState>, AdmissionFault> {
    let State {
        movement,
        figure,
        mode,
        appearance,
        camera,
        progress,
        projectiles,
        audio,
        video,
        cartridge,
        frame_clock,
    } = world;
    let active_mode = restore_mode_music(mode, content.scene.as_ref())?;
    Ok(State {
        movement,
        figure,
        mode: active_mode,
        appearance,
        camera,
        progress,
        projectiles,
        audio,
        video,
        cartridge,
        frame_clock,
    })
}

fn restore_mode_music(
    mode: Option<ModeState<SavedOpeningMusicState>>,
    scene: Option<&SceneContent>,
) -> Result<Option<ModeState<OpeningMusicState>>, AdmissionFault> {
    match (mode, scene) {
        (None, _) => Ok(None),
        (Some(ModeState::Intro(intro)), intro_scene) => Ok(Some(ModeState::Intro(
            restore_intro_music(intro, intro_scene)?,
        ))),
        (Some(ModeState::FrontEnd(state)), Some(SceneContent::FrontEnd(front_end))) => {
            Ok(Some(ModeState::FrontEnd(Box::new(
                state
                    .restore_music(front_end)
                    .map_err(AdmissionFault::FrontEnd)?,
            ))))
        }
        (Some(ModeState::CeresFlight(state)), Some(SceneContent::CeresFlight(flight))) => Ok(Some(
            ModeState::CeresFlight(Box::new(state.restore_music(flight)?)),
        )),
        (Some(ModeState::Escape(state)), _) => Ok(Some(ModeState::Escape(state))),
        (Some(ModeState::Played(state)), _) => Ok(Some(ModeState::Played(state))),
        (Some(ModeState::Blackout(state)), _) => Ok(Some(ModeState::Blackout(state))),
        (Some(ModeState::FrontEnd(_) | ModeState::CeresFlight(_)), _) => {
            Err(AdmissionFault::WrongScope)
        }
    }
}

fn restore_intro_music(
    intro: IntroState<SavedOpeningMusicState>,
    scene: Option<&SceneContent>,
) -> Result<IntroState<OpeningMusicState>, AdmissionFault> {
    Ok(match intro {
        IntroState::Missiles(state) => IntroState::Missiles(state),
        IntroState::Rooms(state) => IntroState::Rooms(state),
        IntroState::Flashback(state) => IntroState::Flashback(state),
        IntroState::Discovery(state) => IntroState::Discovery(state),
        IntroState::Playback(state) => IntroState::Playback(state),
        IntroState::Script(state) => {
            let Some(SceneContent::Intro(_, bank)) = scene else {
                return Err(AdmissionFault::WrongScope);
            };
            let restored = state
                .restore_music(bank)
                .map_err(|_| AdmissionFault::WrongScope)?;
            IntroState::Script(Box::new(restored))
        }
    })
}

#[cfg(test)]
mod tests;

pub(crate) mod station;
