#[cfg(test)]
mod tests;

use super::{AdmissionFault, ProductionFault, Unsupported};
use data::assets::audio::ResidentAudio;
use sound::frame::{AudioContent, AudioFrameError, AudioFrameReport, FrameCadence, PlayedAudio};
use sound::{Admission, EffectBank, EffectWork, Inadmissible, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Bank(data::assets::audio::Unfit),
    Refused(Inadmissible),
    Frame(AudioFrameError),
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(transparent)]
pub struct Content(AudioContent);

impl Content {
    pub fn resident(bank: ResidentAudio) -> Result<Self, AdmissionFault> {
        bank.fits()
            .map_err(|unfit| AdmissionFault::Audio(Fault::Bank(unfit)))?;
        let admission = Admission {
            timbres: bank.instruments.len(),
            echo_delay: bank.echo_delay,
        };
        AudioContent::admit(bank.content, admission, Some(bank.music_reply))
            .map(Self)
            .map_err(refused)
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
        AudioContent::admit(graph, admission, None)
            .map(Self)
            .map_err(refused)
    }

    #[must_use]
    pub const fn silent(effect_bank: EffectBank) -> Self {
        Self(AudioContent::silent(effect_bank))
    }

    #[must_use]
    pub const fn graph(&self) -> &sound::Content {
        self.0.graph()
    }
}

const fn refused(reason: Inadmissible) -> AdmissionFault {
    AdmissionFault::Audio(Fault::Refused(reason))
}

pub fn validate(state: &State, Content(content): &Content) -> Result<(), AdmissionFault> {
    content.validate(state).map_err(refused)
}

pub(super) fn play(
    state: &mut State,
    Content(content): &Content,
    work: &[EffectWork],
    cadence: FrameCadence,
) -> Result<AudioFrameReport, ProductionFault> {
    let PlayedAudio {
        state: played,
        report,
    } = content
        .restore(state.clone())
        .map_err(|reason| unsupported(Fault::Refused(reason)))?
        .play_once(work, cadence)
        .map_err(|reason| unsupported(Fault::Frame(reason)))?;
    state.commit(played);
    Ok(report)
}

const fn unsupported(fault: Fault) -> ProductionFault {
    ProductionFault::Unsupported(Unsupported::Audio(fault))
}
