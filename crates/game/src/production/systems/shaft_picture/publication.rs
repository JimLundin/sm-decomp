use super::{Content, Fault, NmiBatch, ShaftPictureSink};
use crate::production::blackout::{self, Platform};
use crate::production::played::{PictureSinks, RoomDisplay};
use crate::state::video::{Oam, SAMUS_TILE_HALVES, SamusTileUploads, StandingStrips, Video};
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
pub(crate) struct Deferred {
    shown: Option<Oam>,
    prepared: Option<Prepared>,
    standing: StandingStrips,
    art: [Option<TileUpload>; SAMUS_TILE_HALVES],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Prepared {
    oam: Oam,
    cursor: Cursor,
    platform: Option<Platform>,
}

impl Sprites {
    pub(crate) fn has_rules(&self, rules: Rules) -> bool {
        match self {
            Self::Deferred(state) => match &state.prepared {
                Some(draw) => draw.cursor.rules == rules,
                None => true,
            },
            Self::Published | Self::Pending => true,
        }
    }

    pub(crate) fn route(
        &mut self,
        video: &mut Video,
        platform: &mut Option<Platform>,
        shaft: Option<PictureSinks>,
    ) {
        match shaft {
            Some(PictureSinks {
                display: RoomDisplay::Discard,
                shaft: ShaftPictureSink::Discard,
                ..
            }) => {
                self.defer(&video.batch, platform);
            }
            Some(PictureSinks {
                display: RoomDisplay::Encode,
                shaft: ShaftPictureSink::Encode,
                ..
            }) => self.resume(video, platform),
            _ if matches!(self, Self::Deferred(_)) => *self = Self::Published,
            _ => {}
        }
    }

    fn defer(&mut self, batch: &NmiBatch, platform: &mut Option<Platform>) {
        if matches!(self, Self::Deferred(_)) || batch.check_sprite_table().is_err() {
            return;
        }
        let prepared = match self {
            Self::Deferred(_) | Self::Published => None,
            Self::Pending => Some(Prepared {
                oam: batch.oam,
                cursor: batch.sprites,
                platform: platform.take(),
            }),
        };
        *self = Self::Deferred(Box::new(Deferred {
            shown: None,
            prepared,
            standing: batch.standing_strips,
            art: [None, None],
        }));
    }

    fn resume(&mut self, video: &mut Video, platform: &mut Option<Platform>) {
        if let Self::Deferred(state) = self {
            *self = state.resume(video, platform);
        }
    }

    pub(crate) fn prepare(
        &mut self,
        sink: ShaftPictureSink,
        (batch, platform): (&mut NmiBatch, &mut Option<Platform>),
        draw: impl FnOnce(&mut NmiBatch) -> Result<Option<Platform>, Fault>,
    ) -> Result<(), Fault> {
        let mut next = batch.shaft_sprite_scratch();
        match (sink, &mut *self) {
            (ShaftPictureSink::Discard, Self::Deferred(state)) => {
                state.seed(&mut next);
                let prepared = draw(&mut next)?;
                state.stage(&next, prepared);
            }
            (ShaftPictureSink::Discard, _) => {}
            (ShaftPictureSink::Encode, _) => {
                platform.clone_from(&draw(&mut next)?);
                batch.install_shaft_sprites(&next);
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
            oam: next.oam,
            cursor: next.sprites,
            platform,
        });
        self.standing = next.standing_strips;
    }

    fn publish(&mut self, batch: &mut NmiBatch, content: &Content) -> Result<(), Fault> {
        if let Some(prepared) = &self.prepared {
            let mut drawn = NmiBatch {
                oam: prepared.oam,
                sprites: prepared.cursor,
                ..NmiBatch::default()
            };
            drawn.finalise_oam().map_err(Fault::Sprites)?;
            self.shown = Some(drawn.oam);
            self.prepared = None;
        }
        if let Some(uploads) = &content.samus_uploads {
            self.apply_ordinary(batch.samus_tiles, uploads)?;
            batch.queue_samus_tiles(SamusTileUploads::default());
        }
        self.apply_standing(content)
    }

    fn seed(&self, next: &mut NmiBatch) {
        if let Some(previous) = self
            .prepared
            .as_ref()
            .map(|picture| &picture.oam)
            .or(self.shown.as_ref())
        {
            next.stage_oam(previous);
            next.clear_high_oam();
        }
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

    fn resume(&self, video: &mut Video, platform: &mut Option<Platform>) -> Sprites {
        if let Some(shown) = &self.shown {
            video.batch.stage_oam(shown);
            video.batch.restart_sprites();
            video.upload_oam();
        }
        video.publish_samus_tiles(self.art.each_ref().map(Option::as_ref));
        video.batch.queue_standing_strips(self.standing);
        let Some(prepared) = &self.prepared else {
            return Sprites::Published;
        };
        video.batch.stage_oam(&prepared.oam);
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
