mod admission;
#[cfg(test)]
mod tests;

use super::AdmissionFault;
use audio_transport::frame::FrameCadence;
use audio_transport::{Admission, Inadmissible, Offer, State};
use data::assets::audio::ResidentAudio;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Invalid(&'static str),
    Refused(Inadmissible),
    ContentIdentity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    graph: audio_transport::Content,
    admission: Admission,
    music_reply: Option<audio_transport::ResidentMusicReply>,
}

impl Content {
    pub fn resident(bank: ResidentAudio) -> Result<Self, AdmissionFault> {
        admission::validate_bank(&bank).map_err(AdmissionFault::Audio)?;
        let checked = Self::checked(bank.content, bank.instruments.len(), bank.echo_delay)?;
        Ok(Self {
            music_reply: Some(bank.music_reply),
            ..checked
        })
    }

    pub fn checked(
        graph: audio_transport::Content,
        timbres: usize,
        echo_delay: u8,
    ) -> Result<Self, AdmissionFault> {
        let admission = Admission {
            timbres,
            echo_delay,
        };
        admission.content(&graph).map_err(refused)?;
        Ok(Self {
            graph,
            admission,
            music_reply: None,
        })
    }

    #[must_use]
    pub const fn silent() -> Self {
        Self {
            graph: audio_transport::Content {
                effects: std::collections::BTreeMap::new(),
                tracks: Vec::new(),
            },
            admission: Admission {
                timbres: 0,
                echo_delay: 0,
            },
            music_reply: None,
        }
    }

    #[must_use]
    pub const fn graph(&self) -> &audio_transport::Content {
        &self.graph
    }
}

const fn refused(reason: Inadmissible) -> AdmissionFault {
    AdmissionFault::Audio(Fault::Refused(reason))
}

pub fn validate(state: &State, content: &Content) -> Result<(), AdmissionFault> {
    if content
        .music_reply
        .as_ref()
        .is_some_and(|reply| *reply != state.resident_music_reply)
    {
        return Err(AdmissionFault::Audio(Fault::ContentIdentity));
    }
    content
        .admission
        .state(state, &content.graph)
        .map_err(refused)
}

pub(super) fn play(state: &mut State, content: &Content, offers: &[Offer], cadence: FrameCadence) {
    audio_transport::frame::play(state, &content.graph, offers, cadence);
}
