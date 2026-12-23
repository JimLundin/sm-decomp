use std::collections::BTreeMap;

use super::body::body_piece;
use data::assets::samus::body::{Standing, StandingStripId};
use data::assets::samus::{Frame, SamusAssets, SpriteId, TileStrip, TilesId, map};
use data::dma::RomWords;
use player::appearance::{
    ArtDisplacement, BodyHalf, ElevatorArt, Figure, StandingLook, StandingPoseArt, StandingStepArt,
    Step,
};
use player::pose::Sprite;
use types::Side;

use super::rom_tables::records::animation::DelayItem;
use super::rom_tables::records::tiles::TileDefinitionId;
use super::{StandingArt, Tables};
use crate::reader::{Refused, Why};

#[derive(Default)]
struct Strips {
    art: BTreeMap<StandingStripId, TileStrip>,
    ids: BTreeMap<RomWords, StandingStripId>,
}

impl Strips {
    fn add(
        &mut self,
        source: data::dma::GraphicsRef,
        strip: &TileStrip,
    ) -> Option<StandingStripId> {
        let words = u16::try_from(strip.tiles().as_slice().len())
            .ok()?
            .wrapping_mul(16);
        let words_source = RomWords {
            from: source,
            words,
        };
        let next = StandingStripId(u16::try_from(self.art.len()).ok()?);
        let id = *self.ids.entry(words_source).or_insert(next);
        let _ = self.art.entry(id).or_insert_with(|| strip.clone());
        Some(id)
    }
}

pub(super) fn from_tables(tables: &Tables, body: &SamusAssets) -> Result<StandingArt, Refused> {
    let bad = || Refused::new("Samus locked standing art", Why::Layout);
    let native = map::NativeFigures::from_map().map_err(|_| bad())?;
    let mut strips = Strips::default();
    let mut standing = |side| {
        let figure = Figure {
            pose: StandingLook::pose(side),
            sprite: Sprite::Plain,
        };
        let id = native.id_of(figure).ok_or_else(bad)?;
        let pictures = body.clip(figure).ok_or_else(bad)?;
        let list = tables.delays.of(id).ok_or_else(bad)?;
        let steps = list
            .steps()
            .enumerate()
            .filter(|(_, (_, item))| matches!(item, DelayItem::Delay(_)))
            .map(|(index, (frame, _))| {
                let step = Step(u8::try_from(index).map_err(|_| bad())?);
                let picture = pictures.frames.get(usize::from(frame.0)).ok_or_else(bad)?;
                Ok((
                    step,
                    step_art(tables, body, picture, &mut strips).ok_or_else(bad)?,
                ))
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
    let pictures = ElevatorArt {
        left: standing(Side::Left)?,
        right: standing(Side::Right)?,
    };
    let sources = strips
        .ids
        .into_iter()
        .map(|(source, id)| (id, source))
        .collect();
    Ok(StandingArt {
        standing: Standing {
            pictures,
            uploads: strips.art,
        },
        sources,
    })
}

struct HalfFrame {
    sprite: SpriteId,
    tiles: TilesId,
}

fn step_art(
    tables: &Tables,
    body: &SamusAssets,
    frame: &Frame,
    strips: &mut Strips,
) -> Option<StandingStepArt<StandingStripId>> {
    let tiles = frame.tiles?;
    Some(StandingStepArt {
        upper: half_art(
            tables,
            body,
            &HalfFrame {
                sprite: frame.top?,
                tiles: tiles.top,
            },
            strips,
        )?,
        lower: half_art(
            tables,
            body,
            &HalfFrame {
                sprite: frame.bottom?,
                tiles: tiles.bottom?,
            },
            strips,
        )?,
    })
}

fn half_art(
    tables: &Tables,
    body: &SamusAssets,
    frame: &HalfFrame,
    strips: &mut Strips,
) -> Option<BodyHalf<StandingStripId>> {
    let map = body.sheet.sprite(frame.sprite)?;
    let upload = body.sheet.upload(frame.tiles)?;
    let original = tables.tiles.definition(TileDefinitionId(frame.tiles.0))?;
    let first_strip = strips.add(original.source, &upload.first)?;
    let second_strip = match &upload.second {
        Some(strip) => Some(strips.add(original.second_source(), strip)?),
        None => None,
    };
    Some(BodyHalf {
        pieces: map.entries.iter().map(body_piece).collect(),
        first_strip,
        second_strip,
    })
}
