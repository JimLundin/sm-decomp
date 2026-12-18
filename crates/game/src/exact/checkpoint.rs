use crate::production::escape_departure::{Cinematics, Shaft, State as Escape};
use crate::production::{
    AdmissionFault, OwnedState, ProductionContent, SceneContent, Selection, System,
};
use crate::{IntroState, ModeState, State};

pub fn save_state(
    state: &OwnedState,
) -> Result<(Vec<u8>, Option<Selection>), canonical::EncodeError> {
    Ok(match state {
        OwnedState::FrontEnd(state) => (canonical::try_to_bytes(state)?, None),
        OwnedState::Played(state) => (canonical::try_to_bytes(state)?, None),
        OwnedState::Escape(state) => (escape_bytes(state)?, None),
        OwnedState::Blackout(state) => (canonical::try_to_bytes(state)?, None),
        OwnedState::Systems { world, selection } => {
            (canonical::try_to_bytes(world)?, Some(*selection))
        }
    })
}

fn escape_bytes(state: &Escape) -> Result<Vec<u8>, canonical::EncodeError> {
    match state {
        Escape::Departure(run) => canonical::try_to_bytes(run),
        Escape::Zebes(flight) => canonical::try_to_bytes(flight),
        Escape::LandingSite(receiving) => canonical::try_to_bytes(receiving),
        Escape::Shaft(_) | Escape::Cinematics(_) => canonical::try_to_bytes(state),
    }
}

#[derive(serde::Deserialize)]
#[serde(rename = "State")]
enum LiveEscape {
    Shaft(Box<Shaft>),
    Cinematics(Box<Cinematics>),
}

fn restore_live_escape(state: &[u8]) -> Result<Escape, AdmissionFault> {
    Ok(match decode(state)? {
        LiveEscape::Shaft(shaft) => Escape::Shaft(shaft),
        LiveEscape::Cinematics(cinematics) => Escape::Cinematics(cinematics),
    })
}

pub fn restore_seed(
    content: &ProductionContent,
    state: &[u8],
    selection: Option<Selection>,
) -> Result<OwnedState, AdmissionFault> {
    Ok(match content {
        ProductionContent::FrontEnd(content) => {
            let mut state: Box<crate::production::played::front_end::Continuation> = decode(state)?;
            state.reattach(content).map_err(AdmissionFault::FrontEnd)?;
            OwnedState::FrontEnd(state)
        }
        ProductionContent::Played(_) => OwnedState::Played(decode(state)?),
        ProductionContent::Escape(_) => OwnedState::Escape(Box::new(restore_live_escape(state)?)),
        ProductionContent::Blackout(_) => OwnedState::Blackout(decode(state)?),
        ProductionContent::Departure(_) => {
            OwnedState::Escape(Box::new(Escape::Departure(decode(state)?)))
        }
        ProductionContent::LandingSite(_) => {
            OwnedState::Escape(Box::new(Escape::LandingSite(decode(state)?)))
        }
        ProductionContent::Zebes(_) => OwnedState::Escape(Box::new(Escape::Zebes(decode(state)?))),
        ProductionContent::Systems(content) => {
            let selection = selection.ok_or(AdmissionFault::WrongScope)?;
            let mut world: Box<State> = decode(state)?;
            if selection[System::Scene]
                && let Some(SceneContent::IntroRooms(content)) = &content.scene
                && let Some(ModeState::Intro(IntroState::Rooms(state))) = &mut world.mode
            {
                let movement = world
                    .movement
                    .as_ref()
                    .ok_or(AdmissionFault::MissingSystemState(System::Movement))?;
                state
                    .restore_movement(movement, content)
                    .map_err(AdmissionFault::IntroRooms)?;
            }
            OwnedState::Systems { world, selection }
        }
    })
}

fn decode<S: serde::de::DeserializeOwned>(state: &[u8]) -> Result<S, AdmissionFault> {
    canonical::from_bytes(state).map_err(AdmissionFault::Checkpoint)
}

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "bool", into = "bool")]
pub(crate) struct StoredSubtitles(pub scenes::zebes::content::SubtitleChoice);

impl From<bool> for StoredSubtitles {
    fn from(enabled: bool) -> Self {
        use scenes::zebes::content::SubtitleChoice;
        Self(if enabled {
            SubtitleChoice::WithJapanese
        } else {
            SubtitleChoice::EnglishOnly
        })
    }
}

impl From<StoredSubtitles> for bool {
    fn from(subtitles: StoredSubtitles) -> Self {
        matches!(
            subtitles.0,
            scenes::zebes::content::SubtitleChoice::WithJapanese
        )
    }
}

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
        let state = state.borrow();
        StoredDeparture {
            scene: state.scene,
            next_cut: state.next_cut,
            entry_door: stored_door(state.entry_door),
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
