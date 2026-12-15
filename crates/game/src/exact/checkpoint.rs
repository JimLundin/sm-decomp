use crate::production::escape_departure::{Cinematics, Shaft, State as Escape};
use crate::production::{AdmissionFault, ProductionContent, ProductionSeed, Selection};
use crate::state::owned::OwnedState;

pub fn save_state(state: &OwnedState) -> Option<(Vec<u8>, Option<Selection>)> {
    Some(match state {
        OwnedState::Playback(phase) => (canonical::to_bytes(phase), None),
        OwnedState::Escape(state) => (escape_bytes(state), None),
        OwnedState::Blackout(state) => (canonical::to_bytes(state), None),
        OwnedState::IntroRooms(state) => (canonical::to_bytes(state), None),
        OwnedState::Flashback(state) => (canonical::to_bytes(state), None),
        OwnedState::Discovery(state) => (canonical::to_bytes(state), None),
        OwnedState::Audio(state) => (canonical::to_bytes(state), None),
        OwnedState::MovementTouchdown(state) => (canonical::to_bytes(state), None),
        OwnedState::WeaponsContact(state) => (canonical::to_bytes(state), None),
        OwnedState::IntroMissiles(state) => (canonical::to_bytes(state), None),
        OwnedState::Systems { world, selection } => (canonical::to_bytes(world), Some(*selection)),
        OwnedState::Progress(state) => (canonical::to_bytes(state), None),
        OwnedState::Intro(_) => return None,
    })
}

fn escape_bytes(state: &Escape) -> Vec<u8> {
    match state {
        Escape::Departure(run) => canonical::to_bytes(run),
        Escape::Zebes(flight) => canonical::to_bytes(flight),
        Escape::LandingSite(receiving) => canonical::to_bytes(receiving),
        Escape::Shaft(_) | Escape::Cinematics(_) => canonical::to_bytes(state),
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
) -> Result<ProductionSeed, AdmissionFault> {
    Ok(match content {
        ProductionContent::Escape(_) => {
            ProductionSeed::Escape(Box::new(restore_live_escape(state)?))
        }
        ProductionContent::Blackout(_) => ProductionSeed::Blackout(decode(state)?),
        ProductionContent::IntroRooms(content) => {
            let mut state: Box<crate::production::played::intro_rooms::Scoped> = decode(state)?;
            state
                .rooms
                .restore_movement(&content.rooms)
                .map_err(AdmissionFault::IntroRooms)?;
            ProductionSeed::IntroRooms(state)
        }
        ProductionContent::Flashback(_) => ProductionSeed::Flashback(decode(state)?),
        ProductionContent::Playback(_) => ProductionSeed::Playback(decode(state)?),
        ProductionContent::IntroMissiles(_) => ProductionSeed::IntroMissiles(decode(state)?),
        ProductionContent::Discovery(_) => ProductionSeed::Discovery(decode(state)?),
        ProductionContent::Departure(_) => {
            ProductionSeed::Escape(Box::new(Escape::Departure(decode(state)?)))
        }
        ProductionContent::LandingSite(_) => {
            ProductionSeed::Escape(Box::new(Escape::LandingSite(decode(state)?)))
        }
        ProductionContent::Zebes(_) => {
            ProductionSeed::Escape(Box::new(Escape::Zebes(decode(state)?)))
        }
        ProductionContent::MovementTouchdown(..) => {
            ProductionSeed::MovementTouchdown(decode(state)?)
        }
        ProductionContent::Audio(_) => ProductionSeed::Audio(decode(state)?),
        ProductionContent::WeaponsContact(_) => ProductionSeed::WeaponsContact(decode(state)?),
        ProductionContent::Systems(_) => {
            ProductionSeed::Systems(decode(state)?, selection.ok_or(AdmissionFault::WrongScope)?)
        }
        ProductionContent::Progress => ProductionSeed::Progress(decode(state)?),
        ProductionContent::Intro(_) => return Err(AdmissionFault::WrongScope),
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
