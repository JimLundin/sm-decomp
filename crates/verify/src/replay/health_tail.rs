use player::health::{EnergyAmount, ProtectionFrames, Warning};
use types::WholeEnergy;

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

fn whole(wram: &[u8], at: usize, cut: Option<u64>) -> Result<WholeEnergy, Outcome> {
    WholeEnergy::new(word(wram, at, cut)?)
        .ok_or_else(|| data_failure(cut, "Health record energy range"))
}

pub(crate) fn decode(wram: &[u8], cut: Option<u64>) -> Result<player::health::State, Outcome> {
    let energy = EnergyAmount {
        whole: whole(wram, 0x09c2, cut)?,
        fraction: word(wram, 0x0a4c, cut)?,
    };
    let pending_loss = EnergyAmount {
        whole: whole(wram, 0x0a50, cut)?,
        fraction: word(wram, 0x0a4e, cut)?,
    };
    let warning = match word(wram, 0x0a6a, cut)? {
        0 => Warning::Off,
        1 => Warning::On,
        _ => return Err(data_failure(cut, "Health record warning range")),
    };
    let protection = u8::try_from(word(wram, 0x18a8, cut)?)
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
