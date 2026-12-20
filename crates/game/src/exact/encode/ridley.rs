use crate::exact::art::{affine_map_patch, planar_tile};
use crate::exact::encode::plane;
use crate::exact::vram_map::RIDLEY_RIBS;
use crate::state::video::{
    BgMode, Mode7, Mode7Select, NmiBatch, Registers, Scroll, Video, VramSource, VramStep,
    VramTransfer,
};
use actors::bosses::ridley::fight::RibLook;
use actors::bosses::ridley::flyby::GetawayView;
use data::assets::ridley_flyby::{Art as FlybyArt, MAP_SIDE, MapPatch};
use data::assets::ridley_ribs::Art;
use data::dma::{self, BusAddress};
use render::plane::{PlaneMatrix, PlaneTransform};
use std::ops::Range;

/// Queue both object strips and project their stock cartridge bus receipts.
#[must_use]
pub fn queue_ribs(batch: &mut NmiBatch, look: RibLook, art: &Art) -> Option<()> {
    let (strips, offsets) = match look {
        RibLook::Closed => (&art.closed, dma::RIBS_CLOSED),
        RibLook::PartlyOpen => (&art.partly_open, dma::RIBS_PARTLY_OPEN),
        RibLook::Wide => (&art.wide, dma::RIBS_WIDE),
    };
    if !strips
        .iter()
        .flatten()
        .all(data::assets::art::Tile::fits_4bpp)
    {
        return None;
    }
    batch
        .vram
        .extend(
            RIDLEY_RIBS
                .into_iter()
                .zip(strips)
                .zip(offsets)
                .map(|((to, strip), offset)| VramTransfer {
                    to,
                    step: VramStep::Row,
                    source: VramSource::Words {
                        from: BusAddress {
                            bank: dma::RIBS_TILE_BANK,
                            offset,
                        },
                        words: strip.iter().flat_map(planar_tile).collect(),
                    },
                }),
        );
    Some(())
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct FlybyBatch {
    patches: Vec<MapPatch>,
    mode: BgMode,
    mode7: Mode7,
    scroll: Scroll,
}

impl FlybyBatch {
    const fn prepare_registers(&self, registers: &mut Registers) {
        registers.mode = self.mode;
        registers.mode7 = self.mode7;
        registers.scroll[0] = self.scroll;
    }
}

pub(crate) fn prepare_flyby(
    video: &mut Video,
    pending: &mut Option<FlybyBatch>,
    view: GetawayView,
    art: Option<&FlybyArt>,
) -> Option<()> {
    let mut patches = Vec::new();
    let (mode, select) = match view {
        GetawayView::Flyby {
            baby_look,
            wing_look,
            ..
        } => {
            let art = art?;
            for (look, pictures) in [
                (baby_look, art.baby.as_slice()),
                (wing_look, art.wings.as_slice()),
            ] {
                if let Some(look) = look {
                    patches.extend_from_slice(pictures.get(usize::from(look.index()))?);
                }
            }
            (BgMode::AFFINE, Mode7Select(0x80))
        }
        GetawayView::Room => (BgMode::TILED, Mode7Select(0)),
    };
    for patch in &patches {
        video.memory.vram.get(patch_span(patch)?)?;
    }
    let transform = view.transform();
    let [a, b, c, d] = transform.matrix.map(i16::try_from);
    let mut registers = Registers::default();
    plane::write(
        &mut registers,
        PlaneTransform {
            matrix: PlaneMatrix {
                a: a.ok()?,
                b: b.ok()?,
                c: c.ok()?,
                d: d.ok()?,
            },
            scroll: transform.scroll,
        },
        transform.pivot,
    );
    let mut staged = pending.take().map_or_else(Vec::new, |batch| batch.patches);
    staged.append(&mut patches);
    let batch = FlybyBatch {
        patches: staged,
        mode,
        mode7: Mode7 {
            select,
            ..registers.mode7
        },
        scroll: registers.scroll[0],
    };
    batch.prepare_registers(&mut video.batch.registers);
    *pending = Some(batch);
    Some(())
}

pub(crate) fn publish_flyby(video: &mut Video, pending: &mut Option<FlybyBatch>) -> Option<()> {
    let Some(batch) = pending.as_ref() else {
        return Some(());
    };
    let vram = &mut video.memory.vram;
    let starts = batch
        .patches
        .iter()
        .map(|patch| {
            let span = patch_span(patch)?;
            vram.get(span.clone())?;
            Some(span.start)
        })
        .collect::<Option<Vec<_>>>()?;
    for (patch, start) in batch.patches.iter().zip(starts) {
        affine_map_patch(vram, start, patch.tiles.iter().copied())?;
    }

    batch.prepare_registers(&mut video.batch.registers);
    let physical = if batch.mode.is_mode7() {
        batch.mode7
    } else {
        Mode7 {
            select: batch.mode7.select,
            ..video.published.mode7
        }
    };
    video.committed.mode = batch.mode;
    video.committed.mode7 = physical;
    video.committed.scroll[0] = batch.scroll.latched();
    // The room's observed BGMODE at NMI stays tiled during the flyby.
    video.published.mode = BgMode::TILED;
    video.published.mode7 = physical;
    video.published.scroll[0] = video.committed.scroll[0];
    *pending = None;
    Some(())
}

fn patch_span(patch: &MapPatch) -> Option<Range<usize>> {
    let side = usize::from(MAP_SIDE);
    let x = usize::from(patch.first.x);
    let y = usize::from(patch.first.y);
    let start = y.wrapping_mul(side).wrapping_add(x);
    let end = start.checked_add(patch.tiles.len())?;
    (x < side && y < side && end <= side.wrapping_mul(side) && start != end).then_some(start..end)
}

#[cfg(test)]
mod tests;
