use crate::exact::vram_map::{RoomRegion, room_region};
use crate::state::video::Video;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ShaftBackground {
    #[default]
    Pending,
    EffectsPrepared,
    EffectsTransferred,
    BackgroundTransferred,
}

impl ShaftBackground {
    pub fn advance(&mut self, work: Self) {
        if work != Self::Pending {
            *self = work;
        }
    }

    #[must_use]
    pub const fn shadow_word(self) -> Option<u16> {
        match self {
            Self::Pending => None,
            Self::EffectsPrepared | Self::EffectsTransferred => Some(0x184e),
            Self::BackgroundTransferred => Some(0x0338),
        }
    }

    #[must_use]
    pub fn install_background(
        self,
        video: &mut Video,
        effects: &[u16],
        display: super::super::display::RoomDisplay,
    ) -> Option<()> {
        let (span, fill) = match self {
            Self::Pending => return Some(()),
            Self::EffectsPrepared => (room_region(RoomRegion::EffectsPreparation), Some(0x184e)),
            Self::EffectsTransferred if effects.len() == 0x420 => {
                (room_region(RoomRegion::EffectsTransfer), None)
            }
            Self::EffectsTransferred => return None,
            Self::BackgroundTransferred => (room_region(RoomRegion::ShaftBackground), Some(0x0338)),
        };
        let words = video.memory.vram.get_mut(span)?;
        display.stage(|| match fill {
            Some(fill) => words.fill(fill),
            None => words.copy_from_slice(effects),
        });
        Some(())
    }
}
