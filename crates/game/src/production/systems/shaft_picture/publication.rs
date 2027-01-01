use super::{Content, Fault, NmiBatch};
use crate::production::blackout::{self, Platform};
use crate::production::played::RoomDisplay;
use crate::state::video::{SAMUS_TILE_HALVES, SamusTileUploads, StandingStrips, Video};
use data::assets::art::TileSheet;
use data::assets::samus::{TileStrip, TileUpload};
use render::budget::{Cursor, Rules};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Sprites {
    Published,
    Pending,
    Deferred(Box<Deferred>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Visibility {
    Unchanged,
    Published,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Deferred {
    shown: Visibility,
    prepared: Option<Prepared>,
    standing: StandingStrips,
    art: [Option<TileUpload>; SAMUS_TILE_HALVES],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Prepared {
    cursor: Cursor,
    platform: Option<Platform>,
}

impl Sprites {
    pub(crate) fn has_rules(&self, rules: Rules, tables: Option<&blackout::Tables>) -> bool {
        match self {
            Self::Deferred(state) if tables.is_none() => {
                state.shown == Visibility::Unchanged && state.prepared.is_none()
            }
            Self::Deferred(state) => match &state.prepared {
                Some(draw) => draw.cursor.rules == rules,
                None => true,
            },
            Self::Published | Self::Pending => true,
        }
    }

    pub(crate) fn route(
        &mut self,
        (video, platform): (&mut Video, &mut Option<Platform>),
        shaft: Option<RoomDisplay>,
        tables: Option<&blackout::Tables>,
    ) {
        match shaft {
            Some(RoomDisplay::Discard) => {
                self.defer(&video.batch, platform);
            }
            Some(RoomDisplay::Encode) => self.resume(video, platform, tables),
            None if matches!(self, Self::Deferred(_)) => *self = Self::Published,
            None => {}
        }
    }

    fn resume(
        &mut self,
        video: &mut Video,
        platform: &mut Option<Platform>,
        tables: Option<&blackout::Tables>,
    ) {
        if let Self::Deferred(state) = &*self {
            *self = state.resume((video, platform), tables);
        }
    }
    fn defer(&mut self, batch: &NmiBatch, platform: &mut Option<Platform>) {
        if matches!(self, Self::Deferred(_)) || batch.check_sprite_table().is_err() {
            return;
        }
        let prepared = match self {
            Self::Deferred(_) | Self::Published => None,
            Self::Pending => Some(Prepared {
                cursor: batch.sprites,
                platform: platform.take(),
            }),
        };
        *self = Self::Deferred(Box::new(Deferred {
            shown: Visibility::Unchanged,
            prepared,
            standing: batch.standing_strips,
            art: [None, None],
        }));
    }

    pub(crate) fn prepare(
        &mut self,
        sink: RoomDisplay,
        (batch, platform): (&mut NmiBatch, &mut Option<Platform>),
        draw: impl FnOnce(&mut NmiBatch) -> Result<Option<Platform>, Fault>,
    ) -> Result<(), Fault> {
        let mut next = batch.begin_frame();
        match (sink, &mut *self) {
            (RoomDisplay::Discard, Self::Deferred(state)) => {
                state.seed(&mut next);
                let prepared = draw(&mut next)?;
                state.stage(&next, prepared);
            }
            (RoomDisplay::Discard, _) => {}
            (RoomDisplay::Encode, _) => {
                platform.clone_from(&draw(&mut next)?);
                batch.stage_sprite_frame(&next);
                *self = Self::Pending;
            }
        }
        Ok(())
    }

    pub(crate) fn publish(&mut self, batch: &mut NmiBatch, content: &Content) -> Result<(), Fault> {
        let Self::Deferred(state) = self else {
            return Ok(());
        };
        state.publish(batch, content)
    }
}

impl Deferred {
    const fn stage(&mut self, next: &NmiBatch, platform: Option<Platform>) {
        self.prepared = Some(Prepared {
            cursor: next.sprites,
            platform,
        });
        self.standing = next.standing_strips;
    }

    fn publish(&mut self, batch: &mut NmiBatch, content: &Content) -> Result<(), Fault> {
        if self.prepared.take().is_some() {
            self.shown = Visibility::Published;
        }
        if let Some(uploads) = &content.samus_uploads {
            self.apply_ordinary(batch.samus_tiles, uploads)?;
            batch.queue_samus_tiles(SamusTileUploads::default());
        }
        self.apply_standing(content)
    }

    const fn seed(&self, next: &mut NmiBatch) {
        next.queue_standing_strips(self.standing);
    }

    fn apply_ordinary(
        &mut self,
        tiles: SamusTileUploads,
        uploads: &[TileUpload],
    ) -> Result<(), Fault> {
        let [upper, lower] = tiles.resolve(uploads).map_err(Fault::SamusTileUpload)?;
        let [top, bottom] = &mut self.art;
        if let Some(upload) = upper {
            apply(top, &upload.first, upload.second.as_ref())?;
        }
        if let Some(upload) = lower {
            apply(bottom, &upload.first, upload.second.as_ref())?;
        }
        Ok(())
    }

    fn apply_standing(&mut self, content: &Content) -> Result<(), Fault> {
        if self.standing != StandingStrips::default() {
            let uploads = content
                .standing
                .as_ref()
                .and_then(|standing| self.standing.uploads(standing))
                .ok_or(Fault::StandingPicture(blackout::Fault::StandingPicture))?;
            let [top, bottom] = &mut self.art;
            apply(top, uploads.upper_first, uploads.upper_second)?;
            apply(bottom, uploads.lower_first, uploads.lower_second)?;
        }
        Ok(())
    }

    fn resume(
        &self,
        (video, platform): (&mut Video, &mut Option<Platform>),
        tables: Option<&blackout::Tables>,
    ) -> Sprites {
        use crate::exact::sprites::table::encode;
        if let (Visibility::Published, Some(history)) = (&self.shown, tables) {
            video
                .batch
                .stage_oam(&encode(&history.published, &video.batch.oam));
            video.batch.restart_sprites();
            video.upload_oam();
        }
        video.publish_samus_tiles(self.art.each_ref().map(Option::as_ref));
        video.batch.queue_standing_strips(self.standing);
        let (Some(prepared), Some(history)) = (&self.prepared, tables) else {
            return Sprites::Published;
        };
        video
            .batch
            .stage_oam(&encode(&history.prepared, &video.batch.oam));
        video.batch.reserve_sprites(prepared.cursor.used);
        platform.clone_from(&prepared.platform);
        Sprites::Pending
    }
}

fn apply(
    stored: &mut Option<TileUpload>,
    leading: &TileStrip,
    following: Option<&TileStrip>,
) -> Result<(), Fault> {
    let old = stored.as_ref();
    let first = retain_tail(old.map(|upload| &upload.first), leading)?;
    let prior = old.and_then(|upload| upload.second.as_ref());
    let second = match following {
        Some(source) => Some(retain_tail(prior, source)?),
        None => prior.cloned(),
    };
    let _ = stored.replace(TileUpload { first, second });
    Ok(())
}

fn retain_tail(previous: Option<&TileStrip>, source: &TileStrip) -> Result<TileStrip, Fault> {
    let prefix = source.tiles().as_slice();
    let tail = previous.and_then(|strip| strip.tiles().as_slice().get(prefix.len()..));
    match tail {
        None | Some([]) => Ok(source.clone()),
        Some(tiles) => {
            let joined = prefix.iter().chain(tiles).copied().collect();
            TileStrip::new(TileSheet(joined)).ok_or(Fault::VideoMemory)
        }
    }
}
