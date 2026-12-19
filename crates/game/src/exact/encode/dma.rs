use crate::commit::VRAM_CHANNEL;
use crate::exact::direct_dma::Transfer;
use crate::state::video::{
    BBusRegister, DMA_CHANNELS, DmaChannel, DmaControl, NmiBatch, Registers, Video, VideoMemory,
};
use data::assets::countdown::IndirectHdmaStart;
use data::dma::DirectHdmaProgram;

pub(crate) fn power_on() -> Video {
    with_snapshot(Video::default(), [DmaChannel::AT_POWER_ON; DMA_CHANNELS])
}

#[must_use]
pub fn seeded(
    memory: VideoMemory,
    committed: Registers,
    dma: [DmaChannel; DMA_CHANNELS],
    batch: NmiBatch,
) -> Video {
    let mut video = with_snapshot(Video::default(), dma);
    video.memory = memory;
    video.committed = committed;
    video.published = committed;
    video.batch = batch;
    video
}

#[must_use]
pub const fn with_snapshot(mut video: Video, dma: [DmaChannel; DMA_CHANNELS]) -> Video {
    *video.dma_mut() = dma;
    video
}

pub(crate) const fn boot_oam(video: &mut Video) {
    video.dma_mut()[0].upload_oam();
}

pub(crate) fn prepare_room(video: &mut Video) {
    video.dma_mut()[4..=6].fill(DmaChannel::AT_POWER_ON);
}

pub(crate) fn reset_ridley_main_screen(video: &mut Video) {
    video.dma_mut()[4].clear_room_effect();
}

pub(crate) const fn finish_ridley_main_screen(video: &mut Video, raster: DirectHdmaProgram) {
    let channel = &mut video.dma_mut()[4];
    channel.control = DmaControl::from_byte(raster.control);
    channel.destination = BBusRegister::from_byte(raster.destination);
    channel.source = raster.source.offset;
    channel.source_bank = raster.source.bank;
    channel.table = raster.terminal_cursor;
    channel.line_counter = 0;
}

pub(crate) const fn project_vram_channel(video: &mut Video, transfer: &Transfer) {
    transfer.project_channel(&mut video.dma_mut()[VRAM_CHANNEL]);
}

pub(crate) fn restart_indirect(
    video: &mut Video,
    opening: &[Option<IndirectHdmaStart>; DMA_CHANNELS],
) -> Option<()> {
    for (channel, header) in video.dma_mut().iter_mut().zip(opening) {
        if let Some(header) = header
            && !channel.restart_indirect_hdma(*header)
        {
            return None;
        }
    }
    Some(())
}

impl Video {
    pub fn finish_shaft_hdma(
        &mut self,
        programs: &[data::assets::countdown::IndirectHdmaProgram; 3],
    ) {
        let [_, _, haze, mode, _, _, _, scroll] = self.dma_mut();
        for (registers, raster) in [haze, mode, scroll].into_iter().zip(programs) {
            *registers = DmaChannel {
                control: DmaControl::from_byte(raster.control),
                destination: BBusRegister::from_byte(raster.destination),
                source: raster.opening.source.offset,
                source_bank: raster.opening.source.bank,
                indirect_bank: raster.data_bank,
                count: raster.terminal_address,
                table: raster.terminal_cursor,
                line_counter: 0,
            };
        }
    }

    pub fn reset_room_hdma(&mut self) {
        for channel in self.dma_mut().iter_mut().skip(2) {
            channel.clear_room_effect();
        }
    }
}
