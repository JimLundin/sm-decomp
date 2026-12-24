use player::health::{EnergyAmount, ProtectionFrames, Warning};
use types::WholeEnergy;

use crate::source::SAMUS_HIT_PROTECTION;

use super::{data_failure, result::Outcome};

#[cfg(test)]
mod hud_inputs;
mod observations;
#[cfg(test)]
mod tests;
pub(crate) use observations::{Expected, load};

fn word(wram: &[u8], at: usize, cut: Option<u64>) -> Result<u16, Outcome> {
    wram.get(at..)
        .and_then(<[u8]>::first_chunk::<2>)
        .copied()
        .map(u16::from_le_bytes)
        .ok_or_else(|| data_failure(cut, "Health record field"))
}

struct EnergyWords {
    whole: usize,
    fraction: usize,
}

const ENERGY: EnergyWords = EnergyWords {
    whole: 0x09c2,
    fraction: 0x0a4c,
};
const PENDING_LOSS: EnergyWords = EnergyWords {
    whole: 0x0a50,
    fraction: 0x0a4e,
};

const WARNING: usize = 0x0a6a;

impl EnergyWords {
    fn read(&self, wram: &[u8], cut: Option<u64>) -> Result<EnergyAmount, Outcome> {
        let whole = WholeEnergy::new(word(wram, self.whole, cut)?)
            .ok_or_else(|| data_failure(cut, "Health record energy range"))?;
        Ok(EnergyAmount {
            whole,
            fraction: word(wram, self.fraction, cut)?,
        })
    }
}

pub(crate) fn decode(wram: &[u8], cut: Option<u64>) -> Result<player::health::State, Outcome> {
    let energy = ENERGY.read(wram, cut)?;
    let pending_loss = PENDING_LOSS.read(wram, cut)?;
    let warning = match word(wram, WARNING, cut)? {
        0 => Warning::Off,
        1 => Warning::On,
        _ => return Err(data_failure(cut, "Health record warning range")),
    };
    let protection = u8::try_from(word(wram, usize::from(SAMUS_HIT_PROTECTION.offset), cut)?)
        .ok()
        .and_then(ProtectionFrames::new)
        .ok_or_else(|| data_failure(cut, "Health record protection range"))?;
    Ok(player::health::State {
        energy,
        pending_loss,
        warning,
        protection,
    })
}
