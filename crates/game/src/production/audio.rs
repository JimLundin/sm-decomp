#[cfg(test)]
mod tests;

use super::AdmissionFault;
use data::assets::audio::ResidentAudio;
use sound::frame::FrameCadence;
use sound::{Admission, Inadmissible, Offer, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Bank(data::assets::audio::Unfit),
    Refused(Inadmissible),
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Content {
    graph: sound::Content,
    admission: Admission,
    music_reply: Option<sound::ResidentMusicReply>,
}

impl Content {
    pub fn resident(bank: ResidentAudio) -> Result<Self, AdmissionFault> {
        bank.fits()
            .map_err(|unfit| AdmissionFault::Audio(Fault::Bank(unfit)))?;
        let checked = Self::checked(bank.content, bank.instruments.len(), bank.echo_delay)?;
        Ok(Self {
            music_reply: Some(bank.music_reply),
            ..checked
        })
    }

    pub fn checked(
        graph: sound::Content,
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
            graph: sound::Content {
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
    pub const fn graph(&self) -> &sound::Content {
        &self.graph
    }
}

const fn refused(reason: Inadmissible) -> AdmissionFault {
    AdmissionFault::Audio(Fault::Refused(reason))
}

pub fn validate(state: &State, content: &Content) -> Result<(), AdmissionFault> {
    content
        .admission
        .state(state, &content.graph, content.music_reply.as_ref())
        .map_err(refused)
}

pub(super) fn play(state: &mut State, content: &Content, offers: &[Offer], cadence: FrameCadence) {
    sound::frame::play(state, &content.graph, offers, cadence);
}
