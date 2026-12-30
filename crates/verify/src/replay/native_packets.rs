use super::audio::{AudioPacket, NativeAudioArm, ReplayContract};
use super::index::{Borrowed, Case, InputProvider, Start};
use super::result::Outcome;
use super::sender_offer::SenderPacket;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum NativePacket {
    Sender(SenderPacket),
    Audio(AudioPacket),
}

impl NativePacket {
    pub(crate) fn is_valid(&self) -> bool {
        match self {
            Self::Sender(packet) => packet.is_valid(),
            Self::Audio(packet) => packet.is_valid(),
        }
    }

    pub(crate) fn is_applicable_to(&self, case: &Case<Borrowed>) -> bool {
        match self {
            Self::Audio(_) => case.inputs == InputProvider::NativeFrameInputs,
            Self::Sender(_) => {
                matches!(case.start, Start::NativeSenderOffer { .. })
                    || case.inputs == InputProvider::NativeTouchdownInputs
            }
        }
    }
}

impl Case<Borrowed> {
    fn native_packet(&self) -> Result<&NativePacket, Outcome> {
        self.native_packet
            .as_ref()
            .filter(|packet| packet.is_applicable_to(self) && packet.is_valid())
            .ok_or_else(|| super::data_failure(None, "native packet declaration"))
    }

    pub(crate) fn sender_packet(&self) -> Result<&SenderPacket, Outcome> {
        let NativePacket::Sender(packet) = self.native_packet()? else {
            return Err(super::data_failure(None, "native sender packet"));
        };
        Ok(packet)
    }

    pub(crate) fn audio_declaration(&self) -> Result<ReplayContract, Outcome> {
        let NativePacket::Audio(packet) = self.native_packet()? else {
            return Err(super::data_failure(None, "native audio packet"));
        };
        Ok(ReplayContract {
            packet: packet.clone(),
            arm: NativeAudioArm::from_row(&self.row)?,
        })
    }
}
