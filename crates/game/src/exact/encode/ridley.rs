use crate::exact::art::{VideoFault, affine_map_patch, planar_tile};
use crate::exact::encode::plane;
use crate::exact::vram_map::RIDLEY_RIBS;
use crate::state::video::{
    BgMode, Mode7, Mode7Select, NmiBatch, Registers, Scroll, Video, VramStep, VramTransfer,
};
use actors::bosses::ridley::fight::RibLook;
use actors::bosses::ridley::flyby::GetawayView;
use core::ops::Range;
use data::assets::ridley_flyby::{self, MapPatch};
use data::assets::ridley_ribs::Art;
use render::plane::{PlaneMatrix, PlaneTransform};

pub fn queue_ribs(batch: &mut NmiBatch, look: RibLook, art: &Art) -> Result<(), VideoFault> {
    let strips = match look {
        RibLook::Closed => &art.closed,
        RibLook::PartlyOpen => &art.partly_open,
        RibLook::Wide => &art.wide,
    };
    if strips
        .iter()
        .flatten()
        .all(data::assets::art::Tile::is_4bpp)
    {
        batch.vram.extend(
            RIDLEY_RIBS
                .into_iter()
                .zip(strips)
                .map(|(to, strip)| VramTransfer {
                    to,
                    step: VramStep::Row,
                    words: strip.iter().flat_map(planar_tile).collect(),
                }),
        );
        Ok(())
    } else {
        Err(VideoFault::ArtRejected)
    }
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
        let plane = plane::PlaneRegisters {
            mode7: self.mode7,
            scroll: self.scroll,
        };
        registers.fly_by(&plane, self.mode);
    }
}

impl Registers {
    const fn fly_by(&mut self, plane: &plane::PlaneRegisters, mode: BgMode) {
        self.mode = mode;
        self.show_plane(plane);
    }
}

fn flyby_plane(view: GetawayView, select: Mode7Select) -> Option<plane::PlaneRegisters> {
    let transform = view.transform();
    let [a, b, c, d] = transform.matrix.map(i16::try_from);
    Some(plane::prepare(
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
        select,
    ))
}

pub(crate) struct StagedFlyby {
    patches: Vec<MapPatch>,
    mode: BgMode,
    plane: plane::PlaneRegisters,
}

pub(crate) fn stage_flyby(
    video: &Video,
    view: GetawayView,
    art: Option<&ridley_flyby::Art>,
) -> Result<StagedFlyby, VideoFault> {
    let FlybyPicture {
        patches,
        mode,
        select,
    } = flyby_picture(view, art).ok_or(VideoFault::ArtMissing)?;
    for patch in &patches {
        let _ = patch_span(video.memory.vram.as_slice(), patch)?;
    }
    let plane = flyby_plane(view, select).ok_or(VideoFault::DisplayUnsupported)?;
    Ok(StagedFlyby {
        patches,
        mode,
        plane,
    })
}

impl StagedFlyby {
    pub(crate) fn after(self, pending: Option<FlybyBatch>, video: &mut Video) -> FlybyBatch {
        let Self {
            mut patches,
            mode,
            plane,
        } = self;
        let mut staged = pending.map(|batch| batch.patches).unwrap_or_default();
        staged.append(&mut patches);
        let batch = FlybyBatch {
            patches: staged,
            mode,
            mode7: plane.mode7,
            scroll: plane.scroll,
        };
        batch.prepare_registers(&mut video.batch.registers);
        batch
    }
}

fn patch_span(vram: &[u16], patch: &MapPatch) -> Result<Range<usize>, VideoFault> {
    let span = patch.span().ok_or(VideoFault::OutsideVram)?;
    match vram.get(span.clone()) {
        Some(_) => Ok(span),
        None => Err(VideoFault::OutsideVram),
    }
}

pub(crate) fn publish_flyby(
    video: &mut Video,
    pending: Option<&FlybyBatch>,
) -> Result<(), VideoFault> {
    let Some(batch) = pending else {
        return Ok(());
    };
    let vram = video.memory.vram.as_mut_slice();
    for patch in &batch.patches {
        let _ = patch_span(vram, patch)?;
    }
    for patch in &batch.patches {
        let start = patch_span(vram, patch)?.start;
        affine_map_patch(vram, start, &patch.tiles)?;
    }

    batch.prepare_registers(&mut video.batch.registers);
    let physical = if batch.mode.is_mode7() {
        batch.mode7
    } else {
        Mode7 {
            select: batch.mode7.select,
            matrix: video.published.mode7.matrix,
            centre: video.published.mode7.centre,
        }
    };
    let displayed = plane::PlaneRegisters {
        mode7: physical,
        scroll: batch.scroll.latched(),
    };
    video.committed.fly_by(&displayed, batch.mode);
    video.published.fly_by(&displayed, BgMode::TILED);
    Ok(())
}

struct FlybyPicture {
    patches: Vec<MapPatch>,
    mode: BgMode,
    select: Mode7Select,
}

fn flyby_picture(view: GetawayView, art: Option<&ridley_flyby::Art>) -> Option<FlybyPicture> {
    match view {
        GetawayView::Flyby {
            baby_look,
            wing_look,
            ..
        } => {
            let available = art?;
            let looked = [
                baby_look.map(|look| available.baby.get(usize::from(look.index()))),
                wing_look.map(|look| available.wings.get(usize::from(look.index()))),
            ];
            Some(FlybyPicture {
                patches: looked
                    .into_iter()
                    .flatten()
                    .collect::<Option<Vec<&Vec<MapPatch>>>>()?
                    .into_iter()
                    .flatten()
                    .cloned()
                    .collect(),
                mode: BgMode::AFFINE,
                select: Mode7Select(0x80),
            })
        }
        GetawayView::Room => Some(FlybyPicture {
            patches: Vec::new(),
            mode: BgMode::TILED,
            select: Mode7Select(0),
        }),
    }
}

#[cfg(test)]
mod tests;
