use super::shaft::composition::SampledPicture;
use super::{Content, Fault};
use crate::exact::art::VideoFault;
use crate::exact::encode::{display, ridley, room, tiles};
pub use crate::exact::enemy_tiles::EnemyStaging;
use crate::exact::enemy_tiles::{self, EnemyUploads};
use crate::exact::vram_map::{RoomRegion, RoomTarget, VideoLayout::Room, place, room_region};
use crate::production::blackout::Platform;
use crate::production::hud;
use crate::production::systems::shaft_picture::{self, Sprites};
use crate::state::video::{NmiBatch, Video, VramTransfer};
use ::hud::HudState;
use actors::bosses::ridley::flyby::GetawayView;
use data::assets::actors::{DoorEnemyTiles, EnemySheets, EnemyTilePatch};
use data::assets::art::TileSheet;
use data::assets::ridley_flyby;
use data::assets::shaft::Shaft;
use render::OwnerSets;
use render::level_lines::{BackScroll, BackgroundPicture};
use rooms::doors::PassagePublication;
use serde::{Deserialize, Serialize};

const SHADOW_WORDS: usize = 1024;

const fn flyby_fault() -> Fault {
    Fault::Actor(super::station::ActorFault::RIDLEY_PICTURE)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StandardObjects {
    Loading,
    Published,
}

pub fn publish_shaft_overlay(video: &mut Video, content: &Shaft) -> Result<(), VideoFault> {
    room::shaft::install_overlay(video, &content.overlay, super::RoomDisplay::Encode)
}

pub(super) fn install_shaft_overlay(
    video: &mut Video,
    content: &Shaft,
    display: super::RoomDisplay,
) -> Result<(), Fault> {
    room::shaft::install_overlay(video, &content.overlay, display).map_err(|_| Fault::Escape)
}

impl SampledPicture {
    fn encode(
        self,
        batch: &mut NmiBatch,
        table: &mut render::sprite::SpriteTable,
        content: &Content,
        sets: &OwnerSets,
    ) -> Result<Option<Platform>, Fault> {
        let art = &content.graphics.as_ref().ok_or(Fault::Escape)?.shaft;
        shaft_picture::encode(batch, table, self.draws, content, sets)?;
        if matches!(self.sink, super::RoomDisplay::Encode) {
            batch.stage_oam(&crate::exact::sprites::table::encode(table, &batch.oam));
        }
        Ok(self
            .platform
            .map(|look| art.platform_tiles(look))
            .map(|&tiles| Platform {
                start: place(Room(RoomTarget::ShaftPlatform)),
                tiles,
            }))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomVideo {
    pub video: Box<Video>,
    pub sprite_tables: Option<crate::production::blackout::Tables>,
    pub published_palette: Option<render::Palette>,
    pub published_light: Option<render::light::ScreenLight>,
    pub published_back: Option<types::Pair<types::Px>>,
    pub(crate) pending_arrival_light: Option<render::light::ScreenLight>,
    pub(crate) opening_bar: Option<Box<crate::state::render::OpeningBar>>,
    pub clock_picture: super::clock_picture::ClockPicture,
    standard_objects: Option<StandardObjects>,
    pending_platform: Option<Platform>,
    sprite_pending: Sprites,
    pub picture: BackgroundPicture,
    shaft_bg2: Option<Vec<u16>>,
    enemy_uploads: Option<EnemyUploads>,
    door_enemy_tiles: Vec<DoorEnemyTiles>,
    flyby: Option<ridley::FlybyBatch>,
}

impl Default for RoomVideo {
    fn default() -> Self {
        let origin = types::Pair {
            x: core::num::Wrapping(0),
            y: core::num::Wrapping(0),
        };
        Self {
            video: Box::default(),
            sprite_tables: None,
            published_palette: None,
            published_light: None,
            published_back: None,
            pending_arrival_light: None,
            opening_bar: None,
            clock_picture: super::clock_picture::ClockPicture::default(),
            picture: BackgroundPicture::fresh(origin, origin),
            standard_objects: None,
            pending_platform: None,
            sprite_pending: Sprites::Published,
            shaft_bg2: None,
            enemy_uploads: None,
            door_enemy_tiles: Vec::new(),
            flyby: None,
        }
    }
}

impl RoomVideo {
    pub const fn show_picture(&mut self, picture: BackgroundPicture) {
        self.picture = picture;
    }

    pub fn restore_video(&mut self, video: Box<Video>) {
        self.video = video;
    }

    pub(crate) const fn record_published_light(&mut self, light: render::light::ScreenLight) {
        self.published_light = Some(light);
    }

    pub(crate) fn showing(self, video: Box<Video>) -> Self {
        Self { video, ..self }
    }

    pub(crate) const fn published_light(&self) -> Option<render::light::ScreenLight> {
        self.published_light
    }

    pub(super) fn draw_clock(
        &self,
        content: &super::Content,
        countdown: ::hud::CountdownPicture,
        sets: &render::OwnerSets,
    ) -> Result<Option<Vec<crate::production::played::clock_picture::ClockPiece>>, Fault> {
        super::clock_picture::ClockPicture::draw(
            &content.clock_figures,
            countdown,
            sets,
            self.video.batch.sprites.rules,
        )
    }

    pub(super) fn install_clock(
        &mut self,
        drawn: Option<Vec<crate::production::played::clock_picture::ClockPiece>>,
        publication: PassagePublication,
    ) {
        self.clock_picture.install(drawn, publication);
    }

    pub(super) fn back_scroll(
        &mut self,
        scroll: BackScroll,
        publication: PassagePublication,
        sink: super::RoomDisplay,
    ) {
        if let Some(prepared) = scroll.publishable {
            let back = crate::exact::encode::staged::Staged::retaining(
                &prepared,
                &mut self.published_back,
                publication,
            );
            sink.stage(|| display::stage_back_scroll(&mut self.video, back));
        }
    }

    pub(super) fn prepare_flyby(
        &mut self,
        view: GetawayView,
        art: Option<&ridley_flyby::Art>,
    ) -> Result<(), Fault> {
        let staged = ridley::stage_flyby(&self.video, view, art).map_err(|_| flyby_fault())?;
        self.flyby = Some(staged.after(self.flyby.take(), &mut self.video));
        Ok(())
    }

    pub(super) fn publish_flyby(&mut self) -> Result<(), Fault> {
        ridley::publish_flyby(&mut self.video, self.flyby.as_ref()).map_err(|_| flyby_fault())?;
        self.flyby = None;
        Ok(())
    }

    #[must_use]
    pub const fn pending_platform(&self) -> Option<Platform> {
        self.pending_platform
    }

    pub fn admit_sprites(&mut self) -> Result<(), Fault> {
        use crate::exact::sprites::table::admit;
        let rules = self.video.batch.sprites.rules;
        self.sprite_tables = Some(crate::production::blackout::Tables {
            prepared: admit(rules, &self.video.batch.oam).map_err(Fault::Sprites)?,
            published: admit(rules, &self.video.memory.oam).map_err(Fault::Sprites)?,
        });
        Ok(())
    }

    fn next_tables(&self) -> Result<crate::production::blackout::Tables, Fault> {
        if let Some(history) = &self.sprite_tables {
            return Ok(history.clone());
        }
        let empty = crate::exact::sprites::table::admit(
            self.video.batch.sprites.rules,
            &crate::state::video::Oam::default(),
        )
        .map_err(Fault::Sprites)?;
        Ok(crate::production::blackout::Tables {
            prepared: empty.clone(),
            published: empty,
        })
    }

    pub(super) fn route_shaft_sprites(&mut self, display: Option<super::RoomDisplay>) {
        self.sprite_pending.route(
            &mut self.video,
            &mut self.pending_platform,
            display,
            self.sprite_tables.as_ref(),
        );
    }

    pub(super) fn publish_deferred_shaft(&mut self, content: &Content) -> Result<(), Fault> {
        self.sprite_pending
            .publish(&mut self.video.batch, content)?;
        if let Some(history) = &mut self.sprite_tables {
            history.install(None, PassagePublication::Publishes);
        }
        Ok(())
    }

    pub(in crate::production) fn has_sprite_rules(&self, rules: render::budget::Rules) -> bool {
        self.video.has_sprite_rules(rules)
            && self.sprite_pending.has_rules(rules)
            && self.sprite_tables.as_ref().is_none_or(|tables| {
                tables.published.rules() == rules && tables.prepared.rules() == rules
            })
    }

    pub(super) fn prepare_shaft_picture(
        &mut self,
        sampled: SampledPicture,
        content: &Content,
        sets: &OwnerSets,
    ) -> Result<(), Fault> {
        let mut tables = self.next_tables()?;
        self.sprite_pending.prepare(
            sampled.sink,
            (&mut self.video.batch, &mut self.pending_platform),
            |batch| sampled.encode(batch, &mut tables.prepared, content, sets),
        )?;
        self.sprite_tables = Some(tables);
        Ok(())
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

    pub(super) fn prepare_enemy_tiles(&mut self, sheets: &EnemySheets) -> Result<(), VideoFault> {
        self.enemy_uploads
            .as_mut()
            .ok_or(VideoFault::OutOfOrder)?
            .prepare(sheets)
    }

    #[must_use]
    pub fn staged_enemy_tiles(&self) -> Option<&[u8]> {
        self.enemy_uploads.as_ref()?.staged()
    }

    pub(super) fn queue_enemy_tiles(&mut self) -> Result<(), VideoFault> {
        self.enemy_uploads
            .as_mut()
            .ok_or(VideoFault::OutOfOrder)?
            .queue(&mut self.video.batch)
    }

    #[must_use]
    pub fn uploaded_enemy_tiles(&self) -> Option<&[u16]> {
        let words = self.enemy_uploads.as_ref()?.uploaded()?;
        self.video.memory.vram.as_slice().get(words)
    }

    pub(super) fn queue_objects(
        &mut self,
        upload: room::shaft::ObjectUpload,
        sheet: &TileSheet,
    ) -> Result<(), VideoFault> {
        room::shaft::queue_objects(&mut self.video.batch, upload, sheet)
    }

    pub(super) fn room_loaded(&mut self, door_enemy_tiles: Vec<DoorEnemyTiles>) {
        self.door_enemy_tiles = door_enemy_tiles;
    }

    pub(super) fn install_door_tiles(
        &mut self,
        sheets: &EnemySheets,
        display: super::RoomDisplay,
    ) -> Result<(), Fault> {
        enemy_tiles::install_door_tiles(&mut self.video, &self.door_enemy_tiles, sheets, display)
            .map_err(|_| Fault::DoorEnemyGraphics)
    }

    pub fn standard_graphics(
        &mut self,
        graphics: &data::assets::landing_site::Graphics,
    ) -> Result<(), VideoFault> {
        self.prepare_display_graphics(graphics, super::RoomDisplay::Encode)
    }

    pub(super) fn prepare_display_graphics(
        &mut self,
        graphics: &data::assets::landing_site::Graphics,
        display: super::RoomDisplay,
    ) -> Result<(), VideoFault> {
        if self.standard_objects.is_some() {
            return Err(VideoFault::OutOfOrder);
        }
        room::standard_graphics(&mut self.video, graphics, display)?;
        self.standard_objects = Some(StandardObjects::Loading);
        Ok(())
    }

    pub(super) fn tileset(
        &mut self,
        sheet: &TileSheet,
        display: super::RoomDisplay,
    ) -> Result<(), Fault> {
        let source = room::tileset(&mut self.video, sheet, display)
            .ok_or(Fault::Load(super::LoadFault::Tileset))?;
        self.shaft_bg2 = source
            .get(room_region(RoomRegion::ShaftBg2Staging))
            .map(Vec::from);
        Ok(())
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
            .map_err(|_| Fault::HudStartup)?;
        self.raise_bar(opening.upper_row);
        Ok(())
    }

    pub(super) fn prepare_play_hud(&mut self, hud: &HudState) -> Result<(), Fault> {
        let cells = hud::entries(hud).map_err(|_| Fault::Hud)?;
        tiles::queue_overlay(&mut self.video.batch, 1, &cells);
        Ok(())
    }

    #[cfg(test)]
    fn begin_ordinary_sprites(&mut self) {
        let empty = self.video.batch.begin_frame();
        self.video.batch.stage_sprite_frame(&empty);
        self.sprite_pending = Sprites::Pending;
    }

    pub(super) fn prepare_ordinary_sprites(
        &mut self,
        draw: impl FnOnce(
            &mut NmiBatch,
            &mut render::sprite::SpriteTable,
        ) -> Result<super::ridley_picture::Spans, Fault>,
    ) -> Result<super::ridley_picture::Spans, Fault> {
        let mut batch = self.video.batch.begin_frame();
        let mut tables = self.next_tables()?;
        let drawn = draw(&mut batch, &mut tables.prepared)?;
        self.sprite_tables = Some(tables);
        self.video.batch.stage_sprite_frame(&batch);
        self.sprite_pending = Sprites::Pending;
        Ok(drawn)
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
        standing: Option<&data::assets::samus::body::Standing>,
        display: super::RoomDisplay,
    ) -> Result<Vec<VramTransfer>, Fault> {
        let light = self.publish_arrival_light();
        display.stage(|| crate::exact::encode::light::publish_arrival(&mut self.video, light));
        display.receive((), || self.publish_picture(standing))?;
        let serviced = self.video.service_vram_writes(display);
        display.stage(|| tiles::commit_exposures(&mut self.video));
        Ok(serviced)
    }

    fn publish_picture(
        &mut self,
        standing: Option<&data::assets::samus::body::Standing>,
    ) -> Result<(), Fault> {
        let _ = self
            .video
            .publish_standing_strips(standing)
            .map_err(Fault::StandingPicture)?;
        if let Some(platform) = self.pending_platform.take() {
            platform
                .publish(&mut self.video)
                .map_err(|_| Fault::Escape)?;
        }
        Ok(())
    }

    pub fn finish_standard_objects(&mut self, sheet: &TileSheet) -> Result<(), VideoFault> {
        self.finish_display_objects(sheet, super::RoomDisplay::Encode)
    }

    pub(super) fn finish_display_objects(
        &mut self,
        sheet: &TileSheet,
        display: super::RoomDisplay,
    ) -> Result<(), VideoFault> {
        let Some(StandardObjects::Loading) = self.standard_objects else {
            return Err(VideoFault::OutOfOrder);
        };
        room::finish_standard_objects(&mut self.video, sheet, display)?;
        self.standard_objects = Some(StandardObjects::Published);
        Ok(())
    }

    #[must_use]
    pub const fn standard_objects(&self) -> Option<StandardObjects> {
        self.standard_objects
    }

    #[must_use]
    pub fn standard_bg3(&self) -> Option<&[u16]> {
        let _ = self.standard_objects?;
        self.video
            .memory
            .vram
            .as_slice()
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
        if self.room_tiles == ShaftBackground::BackgroundTransferred {
            Some(super::landing_site::ShadowTilemaps {
                bg1: Vec::from_iter(std::iter::repeat_n(
                    self.room_tiles.shadow_word()?,
                    SHADOW_WORDS,
                )),
                bg2: room_video.shaft_bg2_shadow()?.to_vec(),
            })
        } else {
            None
        }
    }
}

impl crate::production::shaft_entry::State {
    pub(super) const fn show_affine(&mut self) {
        let view = self.view;
        if view.hud.is_mode7() || view.mode().is_mode7() {
            self.displayed = view.room.transform;
        }
    }
}

#[cfg(test)]
mod tests;
