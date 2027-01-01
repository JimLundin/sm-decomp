use std::collections::{BTreeMap, HashMap};

use super::body::body_piece;
use crate::dma::RomWords;
use data::assets::samus::body::{Standing, StandingStripId};
use data::assets::samus::{Frame, SamusAssets, SpriteId, TileStrip, TilesId, map};
use data::pose::PoseId;
use player::appearance::{
    ArtDisplacement, BodyHalf, ElevatorArt, Figure, StandingLook, StandingPoseArt, StandingStepArt,
    Step,
};
use player::pose::Sprite;
use types::Side;

use super::rom_tables::records::animation::{DelayItem, DelayStep};
use super::rom_tables::records::tiles::TileDefinitionId;
use super::{StandingArt, Tables};
use crate::reader::{Refused, Why};

#[derive(Default)]
struct Strips {
    art: BTreeMap<StandingStripId, TileStrip>,
    ids: HashMap<RomWords, StandingStripId>,
}

impl Strips {
    fn add(
        &mut self,
        source: crate::rom::RomAddress,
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
        let id = self.ids.get(&words_source).copied().unwrap_or(next);
        let _ = self.ids.insert(words_source, id);
        let _ = self.art.entry(id).or_insert_with(|| strip.clone());
        Some(id)
    }

    fn intern_standing(
        &mut self,
        tables: &Tables,
        body: &SamusAssets,
        admitted: &StandingFigure,
    ) -> Result<StandingPoseArt<StandingStripId>, Refused> {
        let &StandingFigure { figure, id } = admitted;
        let pictures = body.clip(figure).ok_or_else(bad_layout)?;
        let list = tables.delays.of(id).ok_or_else(bad_layout)?;
        let source = StandingSource {
            tables,
            body,
            frames: &pictures.frames,
        };
        let steps = list
            .steps()
            .enumerate()
            .filter(|(_, step)| matches!(step.item, DelayItem::Delay(_)))
            .map(|(index, delay)| Ok((standing_step(index)?, source.art(self, delay)?)))
            .collect::<Result<BTreeMap<_, _>, Refused>>()?;
        if steps.is_empty() {
            Err(bad_layout())
        } else {
            let first = pictures.frames.first().ok_or_else(bad_layout)?;
            Ok(StandingPoseArt {
                displacement: ArtDisplacement(i32::from(first.origin_y)),
                steps,
            })
        }
    }
}

struct StandingSource<'a> {
    tables: &'a Tables,
    body: &'a SamusAssets,
    frames: &'a [Frame],
}

impl StandingSource<'_> {
    fn art(
        &self,
        strips: &mut Strips,
        delay: DelayStep,
    ) -> Result<StandingStepArt<StandingStripId>, Refused> {
        let picture = self
            .frames
            .get(delay.frame.index())
            .ok_or_else(bad_layout)?;
        step_art(self.tables, self.body, picture, strips).ok_or_else(bad_layout)
    }
}

fn standing_step(index: usize) -> Result<Step, Refused> {
    u8::try_from(index).map(Step).map_err(|_| bad_layout())
}

struct StandingFigure {
    figure: Figure,
    id: PoseId,
}

impl StandingFigure {
    fn admit(native: &map::NativeFigures, side: Side) -> Result<Self, Refused> {
        let figure = Figure {
            pose: StandingLook::pose(side),
            sprite: Sprite::Plain,
        };
        let id = native.id_of(figure).ok_or_else(bad_layout)?;
        Ok(Self { figure, id })
    }
}

fn bad_layout() -> Refused {
    Refused::new("Samus locked standing art", Why::Layout)
}

pub(super) fn from_tables(tables: &Tables, body: &SamusAssets) -> Result<StandingArt, Refused> {
    let native = map::NativeFigures::from_map().map_err(|_| bad_layout())?;
    let mut strips = Strips::default();
    let pictures = ElevatorArt {
        left: strips.intern_standing(tables, body, &StandingFigure::admit(&native, Side::Left)?)?,
        right: strips.intern_standing(
            tables,
            body,
            &StandingFigure::admit(&native, Side::Right)?,
        )?,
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
    let TilesId(tiles) = frame.tiles;
    let original = tables.tiles.definition(TileDefinitionId(tiles))?;
    let first_strip = strips.add(original.source, &upload.first)?;
    let second_strip = match &upload.second {
        Some(strip) => Some(strips.add(original.second_source(), strip)?),
        None => None,
    };
    Some(BodyHalf {
        pieces: Option::from_iter(map.entries.iter().map(body_piece))?,
        first_strip,
        second_strip,
    })
}
