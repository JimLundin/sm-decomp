use super::{Content, Fault};
use crate::exact::direct_dma::Transfer;
use crate::exact::encode::{display, dma, ridley, room, tiles};
pub use crate::exact::enemy_tiles::EnemyStaging;
use crate::exact::enemy_tiles::{self, EnemyUploads};
use crate::exact::vram_map::{RoomRegion, RoomTarget, VideoLayout::Room, place, room_region};
use crate::production::blackout::Platform;
use crate::production::hud;
use crate::production::systems::shaft_picture::{self, ShaftDraw};
use crate::state::video::{DmaChannel, VRAM_WORDS, Video, VramTransfer};
use crate::state::video::{RoomEffects, ShaftRaster, Sprites};
use ::hud::HudState;
use actors::bosses::ridley::flyby::GetawayView;
use actors::shaft::look::AlternatingLook;
use data::assets::actors::{DoorEnemyTiles, EnemyTilePatch};
use data::assets::art::TileSheet;
use data::assets::landing_site::Graphics as StandardGraphics;
use data::assets::ridley_flyby::Art as FlybyArt;
use data::assets::shaft::Shaft;
use data::dma::Graphics;
use render::level_lines::{BackScroll, BackgroundPicture};
use rooms::doors::PassagePublication;
use serde::{Deserialize, Serialize};

const SHADOW_WORDS: usize = 1024;

const fn flyby_fault() -> Fault {
    Fault::Actor(super::station::ActorFault::RIDLEY_PICTURE)
}

pub struct ShaftOverlay;

impl ShaftOverlay {
    #[must_use]
    pub fn publish(video: &mut Video, content: &Shaft) -> Option<()> {
        Self::install(video, content, super::RoomDisplay::Encode)
    }

    pub(super) fn install(
        video: &mut Video,
        content: &Shaft,
        display: super::RoomDisplay,
    ) -> Option<()> {
        room::shaft::install_overlay(video, &content.overlay, display)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomVideo {
    pub video: Box<Video>,
    #[serde(skip)]
    pub published_light: Option<render::light::ScreenLight>,
    #[serde(skip)]
    pub clock_picture: super::clock_picture::ClockPicture,
    standard_objects: Option<Transfer>,
    pending_platform: Option<Platform>,
    sprite_pending: Sprites,
    pub picture: BackgroundPicture,
    shaft_raster: ShaftRaster,
    shaft_bg2: Option<Box<[u16]>>,
    enemy_uploads: Option<EnemyUploads>,
    effects: RoomEffects,
    door_enemy_tiles: Vec<DoorEnemyTiles>,
    flyby: Option<ridley::FlybyBatch>,
}

impl Default for RoomVideo {
    fn default() -> Self {
        let mut video = Box::<Video>::default();
        dma::prepare_room(&mut video);
        Self {
            video,
            published_light: None,
            clock_picture: super::clock_picture::ClockPicture::default(),
            picture: BackgroundPicture::fresh(crate::state::video::Scroll::default().pixels()),
            standard_objects: None,
            pending_platform: None,
            sprite_pending: Sprites::Published,
            shaft_raster: ShaftRaster::Pending,
            shaft_bg2: None,
            enemy_uploads: None,
            effects: RoomEffects::Uninitialized,
            door_enemy_tiles: Vec::new(),
            flyby: None,
        }
    }
}

impl RoomVideo {
    pub(crate) fn published_light(&self) -> Option<render::light::ScreenLight> {
        self.published_light
            .or_else(|| crate::exact::light::read(&self.video.committed))
    }

    pub(super) fn draw_clock(
        &self,
        content: &super::Content,
        countdown: ::hud::CountdownPicture,
        timing: super::passage::Timing,
    ) -> Result<super::clock_picture::ClockPicture, Fault> {
        self.clock_picture
            .play(&content.clock_figures, countdown, timing)
            .ok_or(Fault::Hud)
    }

    pub(super) fn back_scroll(&mut self, scroll: BackScroll, publication: PassagePublication) {
        if let Some(prepared) = scroll.prepared {
            display::prepare_back_scroll(&mut self.video, prepared);
        }
        if let Some(publishable) = scroll.publishable.filter(|_| publication.publishes()) {
            self.video.publish_back_scroll(publishable);
        }
    }

    pub(super) fn prepare_flyby(
        &mut self,
        view: GetawayView,
        art: Option<&FlybyArt>,
    ) -> Result<(), Fault> {
        ridley::prepare_flyby(&mut self.video, &mut self.flyby, view, art).ok_or_else(flyby_fault)
    }

    pub(super) fn publish_flyby(&mut self) -> Result<(), Fault> {
        ridley::publish_flyby(&mut self.video, &mut self.flyby).ok_or_else(flyby_fault)
    }

    pub(super) fn reset_ridley_main_screen(&mut self) {
        dma::reset_ridley_main_screen(&mut self.video);
    }

    pub(super) fn finish_ridley_main_screen(&mut self, raster: data::dma::DirectHdmaProgram) {
        dma::finish_ridley_main_screen(&mut self.video, raster);
    }

    #[must_use]
    pub const fn pending_platform(&self) -> Option<Platform> {
        self.pending_platform
    }

    pub(super) fn prepare_shaft_picture(
        &mut self,
        platform: Option<AlternatingLook>,
        draws: Vec<ShaftDraw<'_>>,
        content: &Content,
    ) -> Result<(), Fault> {
        let art = &content.graphics.as_deref().ok_or(Fault::Escape)?.shaft;
        if self.video.memory.vram.len() != VRAM_WORDS {
            return Err(Fault::Escape);
        }
        let mut batch = self.video.batch.clone();
        batch.restart_sprites();
        batch.clear_high_oam();
        shaft_picture::encode(&mut batch, draws, content)?;
        self.pending_platform = platform.map(|look| {
            let [first, second] = art.platform;
            Platform {
                start: place(Room(RoomTarget::ShaftPlatform)),
                tiles: match look {
                    AlternatingLook::First => first,
                    AlternatingLook::Second => second,
                },
            }
        });
        self.video.batch = batch;
        self.sprite_pending = Sprites::Pending;
        Ok(())
    }

    pub(super) fn finish_shaft_hdma(
        &mut self,
        display: super::RoomDisplay,
        programs: &[data::assets::countdown::IndirectHdmaProgram; 3],
    ) {
        display.stage(|| self.video.finish_shaft_hdma(programs));
        self.shaft_raster = ShaftRaster::Installed;
    }

    #[must_use]
    pub const fn shaft_raster_finished(&self) -> bool {
        self.shaft_raster.installed()
    }

    pub(super) fn initialize_effects(&mut self) {
        self.video.reset_room_hdma();
        self.effects = RoomEffects::Initialized;
    }

    #[must_use]
    pub const fn idle_hdma(&self) -> Option<[DmaChannel; 2]> {
        if self.effects.initialized() {
            Some([self.video.dma()[5], self.video.dma()[6]])
        } else {
            None
        }
    }

    pub(super) fn offer_enemy_tiles(
        &mut self,
        staging: Option<EnemyStaging>,
        tiles: Vec<EnemyTilePatch>,
    ) {
        if let Some(uploads) = EnemyUploads::offer(staging, tiles) {
            self.enemy_uploads = Some(uploads);
        }
    }

    pub(super) fn prepare_enemy_tiles(&mut self) -> Option<()> {
        self.enemy_uploads.as_mut()?.prepare()
    }

    #[must_use]
    pub fn staged_enemy_tiles(&self) -> Option<&[u8]> {
        self.enemy_uploads.as_ref()?.staged()
    }

    pub(super) fn queue_enemy_tiles(&mut self) -> Option<()> {
        self.enemy_uploads.as_mut()?.queue(&mut self.video.batch)
    }

    #[must_use]
    pub fn uploaded_enemy_tiles(&self) -> Option<&[u16]> {
        self.enemy_uploads
            .as_ref()?
            .uploaded(&self.video.memory.vram)
    }

    pub(super) fn queue_beam_tiles(&mut self, sheet: &TileSheet) -> Option<()> {
        room::shaft::queue_beam(&mut self.video.batch, sheet)
    }

    pub(super) fn queue_overlay_tiles(&mut self, sheet: &TileSheet) -> Option<()> {
        room::shaft::queue_overlay(&mut self.video.batch, sheet)
    }

    pub(super) fn room_loaded(&mut self, door_enemy_tiles: Vec<DoorEnemyTiles>) {
        self.door_enemy_tiles = door_enemy_tiles;
    }

    pub(super) fn install_door_enemy_tiles(&mut self, display: super::RoomDisplay) -> Option<()> {
        enemy_tiles::install_door_tiles(&mut self.video, &self.door_enemy_tiles, display)
    }

    #[must_use]
    pub fn standard_graphics(&mut self, graphics: &StandardGraphics, accepted: u16) -> Option<()> {
        self.standard_graphics_with_display(graphics, (accepted, super::RoomDisplay::Encode))
    }

    pub(super) fn standard_graphics_with_display(
        &mut self,
        graphics: &StandardGraphics,
        (accepted, display): (u16, super::RoomDisplay),
    ) -> Option<()> {
        if self.standard_objects.is_some() {
            return None;
        }
        self.standard_objects = Some(room::standard_graphics(
            &mut self.video,
            graphics,
            (accepted, display),
        )?);
        Some(())
    }

    pub(super) fn tileset(&mut self, sheet: &TileSheet, display: super::RoomDisplay) -> Option<()> {
        room::tileset(&mut self.video, sheet, (&mut self.shaft_bg2, display))
    }

    #[must_use]
    pub fn shaft_bg2_shadow(&self) -> Option<&[u16]> {
        self.shaft_bg2.as_deref()
    }

    pub(super) fn opening_hud(
        &mut self,
        opening: &::hud::NewFileHud,
        display: super::RoomDisplay,
    ) -> Result<(), Fault> {
        let lower = hud::entries(&opening.state).map_err(|_| Fault::HudStartup)?;
        let upper = opening.upper_row.iter().map(|&cell| hud::entry(cell));
        room::opening_hud(&mut self.video, upper.chain(lower.iter().copied()), display)
            .ok_or(Fault::HudStartup)
    }

    pub(super) fn prepare_play_hud(&mut self, hud: &HudState) -> Result<(), Fault> {
        let cells = hud::entries(hud).map_err(|_| Fault::Hud)?;
        tiles::queue_overlay(&mut self.video.batch, 1, &cells);
        Ok(())
    }

    pub(super) fn begin_ordinary_sprites(&mut self) {
        self.video.batch.restart_sprites();
        self.video.batch.clear_high_oam();
        self.sprite_pending = Sprites::Pending;
    }

    pub(super) fn append_ordinary_body(
        &mut self,
        body: &[player::appearance::BodyDraw],
    ) -> Result<core::ops::Range<usize>, Fault> {
        let start = usize::from(self.video.batch.sprites.0);
        self.video.batch.append_body(body).map_err(Fault::Sprites)?;
        Ok(start..usize::from(self.video.batch.sprites.0))
    }

    pub(super) fn publish_sprites(&mut self) -> Result<(), Fault> {
        let Sprites::Pending = self.sprite_pending else {
            return Ok(());
        };
        self.video.batch.finalise_oam().map_err(Fault::Sprites)?;
        self.video.upload_oam();
        self.sprite_pending = Sprites::Published;
        Ok(())
    }

    pub(super) fn publish_room(
        &mut self,
        standing: Option<&crate::content::StandingArt>,
        display: super::RoomDisplay,
    ) -> Result<Vec<VramTransfer>, Fault> {
        display.receive((), || self.publish_picture(standing))?;
        let serviced = self
            .video
            .service_vram_writes(&Graphics::default(), display);
        display.stage(|| tiles::commit_exposures(&mut self.video));
        Ok(serviced)
    }

    fn publish_picture(
        &mut self,
        standing: Option<&crate::content::StandingArt>,
    ) -> Result<(), Fault> {
        self.video
            .publish_standing_strips(standing)
            .map_err(Fault::StandingPicture)?;
        if let Some(platform) = self.pending_platform.take() {
            platform
                .publish(&mut self.video)
                .map_err(|_| Fault::Escape)?;
        }
        Ok(())
    }

    /// Continues the encoded object sheet with any supplied bytes mapped after the bank wraps.
    #[must_use]
    pub fn finish_standard_objects(&mut self, sheet: &TileSheet, mapped_ram: &[u8]) -> Option<()> {
        self.finish_standard_objects_with_display((sheet, mapped_ram), super::RoomDisplay::Encode)
    }

    pub(super) fn finish_standard_objects_with_display(
        &mut self,
        source: (&TileSheet, &[u8]),
        display: super::RoomDisplay,
    ) -> Option<()> {
        let mut transfer = self.standard_objects?;
        room::finish_standard_objects(&mut self.video, &mut transfer, source, display)?;
        self.standard_objects = Some(transfer);
        Some(())
    }

    #[must_use]
    pub const fn standard_objects(&self) -> Option<&Transfer> {
        self.standard_objects.as_ref()
    }

    #[must_use]
    pub fn standard_bg3(&self) -> Option<&[u16]> {
        self.standard_objects?;
        self.video
            .memory
            .vram
            .get(room_region(RoomRegion::StandardBg3))
    }
}

impl super::State {
    #[must_use]
    pub fn departure_shadows(
        &self,
        room_video: &RoomVideo,
    ) -> Option<super::landing_site::ShadowTilemaps> {
        use super::ShaftBackground;
        if self.room_tiles != ShaftBackground::BackgroundTransferred {
            return None;
        }
        Some(super::landing_site::ShadowTilemaps {
            bg1: vec![self.room_tiles.shadow_word()?; SHADOW_WORDS],
            bg2: room_video.shaft_bg2_shadow()?.to_vec(),
        })
    }
}

pub(super) fn show_affine(entry: &mut crate::production::shaft_entry::State) {
    let view = entry.view;
    if view.hud.is_mode7() || view.mode().is_mode7() {
        let transform = view.transform();
        entry.displayed.matrix = transform.matrix;
        entry.displayed.centre = transform.centre;
    }
}

#[cfg(test)]
mod tests;
