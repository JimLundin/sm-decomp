//! Read the Ceres shaft's fixed overlay uploads and ordered rotation track.

pub mod vent;

use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::assets::shaft::{OVERLAY_BYTES, ROTATION_SAMPLES, RotationSample, Shaft};
use data::spritemap::Spritemap;

const OVERLAY_RADIUS: RomAddress = RomAddress::new(0xa0, 0xe247);
const OVERLAY: RomAddress = RomAddress::new(
    data::assets::shaft::OVERLAY_SOURCE.bank,
    data::assets::shaft::OVERLAY_SOURCE.offset,
);
const FIGURE: RomAddress = RomAddress::new(0xa6, 0xf921);
const PLATFORM: RomAddress = RomAddress::new(0xa6, 0xf918);
const ROTATION: RomAddress = RomAddress::new(0x89, 0xad5f);

/// Read the overlay strip, both platform looks and the signed rotation samples.
///
/// # Errors
/// An incomplete asset is refused.
pub fn import(rom: Lorom<'_>) -> Result<Shaft, Refused> {
    let read = Reader::new(rom, "shaft overlay strip");
    let overlay = read.array::<OVERLAY_BYTES>(OVERLAY)?;
    let bytes: [u8; 8] = read.record("shaft platform looks").array(PLATFORM)?;
    let (platform, _) = bytes.as_chunks::<4>();

    let mut rotation = [RotationSample::default(); ROTATION_SAMPLES];
    let (samples, _) = read
        .record("shaft rotation track")
        .bytes(ROTATION, ROTATION_SAMPLES * 6)?
        .as_chunks::<6>();
    for (
        sample,
        &[
            hold_lo,
            hold_hi,
            cross_lo,
            cross_hi,
            diagonal_lo,
            diagonal_hi,
        ],
    ) in rotation.iter_mut().zip(samples)
    {
        *sample = RotationSample {
            hold: u16::from_le_bytes([hold_lo, hold_hi]),
            cross: i16::from_le_bytes([cross_lo, cross_hi]),
            diagonal: i16::from_le_bytes([diagonal_lo, diagonal_hi]),
        };
    }

    Ok(Shaft {
        overlay,
        figure: overlay_figure(rom)?,
        overlay_radius: read.record("shaft overlay radius").word(OVERLAY_RADIUS)?,
        platform: platform
            .try_into()
            .map_err(|_| read.refused(crate::reader::Why::Layout))?,
        rotation,
    })
}

/// Read the stationary figure shown during the overlay's rumble.
///
/// # Errors
/// An incomplete spritemap is refused.
pub fn overlay_figure(rom: Lorom<'_>) -> Result<Spritemap, Refused> {
    Reader::new(rom, "shaft overlay figure").spritemap(FIGURE)
}

#[cfg(test)]
mod tests;
