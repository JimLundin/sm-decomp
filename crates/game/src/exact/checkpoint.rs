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
    if selection.has(System::Scene) {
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

pub(crate) mod departure {
    use flow::modes::{DepartureScene, DepartureState, NextCut};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::borrow::Borrow;
    use types::DoorwayId;

    #[derive(Serialize, Deserialize)]
    enum Door {
        Entered(DoorwayId),
        NoDoor,
    }

    #[derive(Serialize, Deserialize)]
    struct StoredDeparture {
        scene: DepartureScene,
        next_cut: NextCut,
        entry_door: Door,
    }

    const fn stored_door(entry: Option<DoorwayId>) -> Door {
        let Some(door) = entry else {
            return Door::NoDoor;
        };
        Door::Entered(door)
    }

    pub(crate) fn serialize<S: Serializer>(
        state: impl Borrow<DepartureState>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let borrowed = state.borrow();
        StoredDeparture {
            scene: borrowed.scene,
            next_cut: borrowed.next_cut,
            entry_door: stored_door(borrowed.entry_door),
        }
        .serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<DepartureState, D::Error> {
        let stored = StoredDeparture::deserialize(deserializer)?;
        Ok(DepartureState {
            scene: stored.scene,
            next_cut: stored.next_cut,
            entry_door: match stored.entry_door {
                Door::Entered(door) => Some(door),
                Door::NoDoor => None,
            },
        })
    }
}

pub(crate) mod station;
