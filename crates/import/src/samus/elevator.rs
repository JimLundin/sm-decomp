//! Select the two standing pictures from the imported body sheet.

use std::collections::BTreeMap;

use super::body::body_piece;
use data::assets::samus::body::StandingArt;
use data::assets::samus::{Frame, SamusAssets, SpriteId, TilesId, map};
use data::dma::RomWords;
use samus_appearance::{
    ArtDisplacement, BodyHalf, ElevatorArt, StandingLook, StandingPoseArt, StandingStepArt, Step,
};
use types::Side;

use super::Tables;
use super::rom_tables::records::animation::DelayItem;
use crate::reader::{Refused, Why};

pub(super) fn from_tables(
    tables: &Tables,
    body: &SamusAssets,
) -> Result<StandingArt<ElevatorArt<RomWords>>, Refused> {
    let bad = || Refused::new("Samus locked standing art", Why::Layout);
    let mut uploads = BTreeMap::new();
    let mut standing = |side| {
        let (map, pictures) = map::MAP
            .iter()
            .zip(&body.clips)
            .find(|(entry, _)| {
                StandingLook::from_pose(entry.key, Step(0)).is_some_and(|look| look.side == side)
            })
            .ok_or_else(bad)?;
        let list = tables.delays.of(map.id).ok_or_else(bad)?;
        let steps = list
            .steps()
            .enumerate()
            .filter(|(_, (_, item))| matches!(item, DelayItem::Delay(_)))
            .map(|(index, (frame, _))| {
                let step = Step(u8::try_from(index).map_err(|_| bad())?);
                let frame = pictures.frames.get(usize::from(frame.0)).ok_or_else(bad)?;
                Ok((step, step_art(body, frame, &mut uploads).ok_or_else(bad)?))
            })
            .collect::<Result<BTreeMap<_, _>, Refused>>()?;
        if steps.is_empty() {
            return Err(bad());
        }
        let first = pictures.frames.first().ok_or_else(bad)?;
        Ok(StandingPoseArt {
            displacement: ArtDisplacement(i32::from(first.origin_y)),
            steps,
        })
    };
    Ok(StandingArt {
        pictures: ElevatorArt {
            left: standing(Side::Left)?,
            right: standing(Side::Right)?,
        },
        uploads,
    })
}

fn step_art(
    body: &SamusAssets,
    frame: &Frame,
    uploads: &mut BTreeMap<RomWords, Box<[u8]>>,
) -> Option<StandingStepArt<RomWords>> {
    let tiles = frame.tiles?;
    Some(StandingStepArt {
        upper: half_art(body, frame.top?, tiles.top, uploads)?,
        lower: half_art(body, frame.bottom?, tiles.bottom?, uploads)?,
    })
}

fn half_art(
    body: &SamusAssets,
    sprite: SpriteId,
    tiles: TilesId,
    uploads: &mut BTreeMap<RomWords, Box<[u8]>>,
) -> Option<BodyHalf<RomWords>> {
    let map = body.sheet.sprite(sprite)?;
    let upload = body.sheet.upload(tiles)?;
    let &source = body.upload_sources.get(usize::from(tiles.0))?;
    let mut strip = |from: data::dma::BusAddress, bytes: &[u8]| {
        let count = u16::try_from(bytes.len()).ok()?;
        if count == 0 || count > 256 || !count.is_multiple_of(2) {
            return None;
        }
        let descriptor = RomWords {
            from: data::dma::GraphicsRef {
                bank: from.bank,
                offset: from.offset,
            },
            words: count / 2,
        };
        uploads.entry(descriptor).or_insert_with(|| bytes.into());
        Some(descriptor)
    };
    let first = strip(source, &upload.first)?;
    Some(BodyHalf {
        pieces: map.entries.iter().map(body_piece).collect(),
        first_strip: first,
        second_strip: if upload.second.is_empty() {
            None
        } else {
            Some(strip(
                source.advanced(first.words.wrapping_mul(2)),
                &upload.second,
            )?)
        },
    })
}
