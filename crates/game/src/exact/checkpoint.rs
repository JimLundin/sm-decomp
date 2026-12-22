pub(crate) mod discovery;

use crate::production::{AdmissionFault, ProductionContent, SceneContent, Selection, System};
use crate::{IntroState, ModeState, State};
use flow::modes::SavedOpeningMusicState;

pub(crate) fn restore_seed(
    content: &ProductionContent,
    state: &[u8],
    selection: Selection,
) -> Result<Box<State>, AdmissionFault> {
    let (world, published_light) = decode_world(state)?;
    let mut restored_world = restore_music(*world, content)?;
    if let (Some(ModeState::Played(room)), Some(video)) =
        (&mut restored_world.mode, &mut restored_world.video)
        && let Some(room_video) = video.room_mut()
    {
        room_video.clock_picture = core::mem::take(&mut room.saved_clock_picture);
        room_video.published_light = published_light;
    }
    if selection.contains(System::Scene)
        && let Some(SceneContent::IntroRooms(intro_content)) = &content.scene
        && let Some(ModeState::Intro(IntroState::Rooms(rooms_state))) = &mut restored_world.mode
    {
        let movement = restored_world
            .movement
            .as_ref()
            .ok_or(AdmissionFault::MissingSystemState(System::Movement))?;
        rooms_state
            .restore_movement(movement, intro_content)
            .map_err(AdmissionFault::IntroRooms)?;
    }
    if selection.contains(System::Scene)
        && let Some(SceneContent::FrontEnd(front_end_content)) = &content.scene
        && let Some(ModeState::FrontEnd(front_end_state)) = &mut restored_world.mode
    {
        front_end_state
            .reattach(front_end_content)
            .map_err(AdmissionFault::FrontEnd)?;
    }
    Ok(Box::new(restored_world))
}

pub(crate) fn save_world(world: &State) -> Result<Vec<u8>, canonical::EncodeError> {
    if let (Some(ModeState::Played(_)), Some(video)) = (&world.mode, &world.video)
        && let Some(room_video) = video.room()
    {
        let mut stored = world.clone();
        if let Some(ModeState::Played(room)) = &mut stored.mode {
            room.saved_clock_picture = room_video.clock_picture.clone();
        }
        let bytes = canonical::try_to_bytes(&stored)?;
        if let Some(light) = room_video.published_light {
            let mut checkpoint = LIGHT_CHECKPOINT.to_vec();
            checkpoint.extend(canonical::try_to_bytes(&(light, bytes))?);
            return Ok(checkpoint);
        }
        return Ok(bytes);
    }
    canonical::try_to_bytes(world)
}

const LIGHT_CHECKPOINT: &[u8] = b"\xffSM-room-light-1";

fn decode_world(
    state: &[u8],
) -> Result<
    (
        Box<State<SavedOpeningMusicState>>,
        Option<render::light::ScreenLight>,
    ),
    AdmissionFault,
> {
    if let Some(payload) = state.strip_prefix(LIGHT_CHECKPOINT) {
        let (light, world): (_, Vec<u8>) = decode(payload)?;
        return Ok((decode(&world)?, Some(light)));
    }
    Ok((decode(state)?, None))
}

fn restore_music(
    world: State<SavedOpeningMusicState>,
    content: &ProductionContent,
) -> Result<State, AdmissionFault> {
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
    let active_mode = match (mode, &content.scene) {
        (None, _) => None,
        (Some(ModeState::Intro(intro)), scene) => Some(ModeState::Intro(match intro {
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
        })),
        (Some(ModeState::FrontEnd(state)), Some(SceneContent::FrontEnd(front_end))) => {
            Some(ModeState::FrontEnd(Box::new(
                state
                    .restore_music(front_end)
                    .map_err(AdmissionFault::FrontEnd)?,
            )))
        }
        (Some(ModeState::CeresFlight(state)), Some(SceneContent::CeresFlight(flight))) => Some(
            ModeState::CeresFlight(Box::new(state.restore_music(flight)?)),
        ),
        (Some(ModeState::Escape(state)), _) => Some(ModeState::Escape(state)),
        (Some(ModeState::Played(state)), _) => Some(ModeState::Played(state)),
        (Some(ModeState::Blackout(state)), _) => Some(ModeState::Blackout(state)),
        (Some(ModeState::FrontEnd(_) | ModeState::CeresFlight(_)), _) => {
            return Err(AdmissionFault::WrongScope);
        }
    };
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

fn decode<S: serde::de::DeserializeOwned>(state: &[u8]) -> Result<S, AdmissionFault> {
    canonical::from_bytes(state).map_err(AdmissionFault::Checkpoint)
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
