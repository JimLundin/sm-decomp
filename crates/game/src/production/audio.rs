mod admission;
#[cfg(test)]
mod tests;

use super::AdmissionFault;
use audio_transport::frame::FrameCadence;
use audio_transport::{Offer, State};
use data::assets::audio::ResidentAudio;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Invalid(&'static str),
    ContentIdentity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    graph: audio_transport::Content,
    timbres: usize,
    echo_delay: u8,
    music_reply: Option<audio_transport::ResidentMusicReply>,
}

impl Content {
    pub fn resident(bank: ResidentAudio) -> Result<Self, AdmissionFault> {
        admission::validate_bank(&bank).map_err(AdmissionFault::Audio)?;
        Ok(Self {
            timbres: bank.instruments.len(),
            echo_delay: bank.echo_delay,
            music_reply: Some(bank.music_reply),
            graph: bank.content,
        })
    }

    pub fn checked(
        graph: audio_transport::Content,
        timbres: usize,
        echo_delay: u8,
    ) -> Result<Self, AdmissionFault> {
        admission::validate_graph(&graph, timbres, echo_delay).map_err(AdmissionFault::Audio)?;
        Ok(Self {
            graph,
            timbres,
            echo_delay,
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
            timbres: 0,
            echo_delay: 0,
            music_reply: None,
        }
    }

    #[must_use]
    pub const fn graph(&self) -> &audio_transport::Content {
        &self.graph
    }
}

pub fn validate(state: &State, content: &Content) -> Result<(), AdmissionFault> {
    if content
        .music_reply
        .as_ref()
        .is_some_and(|reply| *reply != state.resident_music_reply)
    {
        return Err(AdmissionFault::Audio(Fault::ContentIdentity));
    }
    admission::validate_state(state, &content.graph, content.timbres, content.echo_delay)
        .map_err(AdmissionFault::Audio)
}

pub(super) fn play(state: &mut State, content: &Content, offers: &[Offer], cadence: FrameCadence) {
    audio_transport::frame::play(state, &content.graph, offers, cadence);
}
