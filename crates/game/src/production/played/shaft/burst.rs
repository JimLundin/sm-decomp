use super::{EscapeShaft, actor_picture::room_point};
use crate::exact::oam::HIDDEN_Y;
use crate::intent::{ScreenPoint, SpriteDraw};
use crate::production::played::Fault;
use crate::production::played::station::ActorFault;
use crate::state::video::NmiBatch;
use actors::shaft::overlay::{RumbleBurst, RumbleParticle};
use actors::{
    effect::{Burst, BurstKind, EffectClip, EffectClips, EffectSlots},
    shaft::picture::{
        Displacement, DrawView, FigureId, FigureRequest, PreScrollView, ShaftPictureOrder,
    },
};
use data::assets::{
    fingerprint::ContentFingerprint,
    room_effects::{Picture, ShaftBurst},
};
use data::spritemap::{SpriteSize, Spritemap};
use render::budget::Placing;
use serde::{Deserialize, Serialize};
use types::{Pair, Px, program::Frames};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct BurstArt {
    art: ShaftBurst,
    #[serde(skip_serializing)]
    clips: EffectClips,
    #[serde(skip_serializing)]
    fingerprint: ContentFingerprint,
}

#[derive(Debug)]
pub struct BurstArtEncoding;

impl BurstArt {
    pub fn new(art: ShaftBurst) -> Result<Self, BurstArtEncoding> {
        let [smoke, smoke_rest @ ..] = &art.smoke;
        let [explosion, explosion_rest @ ..] = &art.small_explosion;
        let explosion_start = u16::try_from(art.smoke.len()).unwrap_or(u16::MAX);
        let clips = enum_map::enum_map! {
            BurstKind::Smoke => effect_clip(0, smoke, smoke_rest),
            BurstKind::SmallExplosion => effect_clip(explosion_start, explosion, explosion_rest),
        };
        let fingerprint = fingerprint(&art)?;
        Ok(Self {
            art,
            clips,
            fingerprint,
        })
    }

    pub fn draw(&self, batch: &mut NmiBatch, figure: FigureRequest) -> Result<(), Fault> {
        if !matches!(figure.order, ShaftPictureOrder::Effect(_)) {
            return Err(Fault::Escape);
        }
        let picture = self
            .art
            .smoke
            .iter()
            .chain(&self.art.small_explosion)
            .nth(usize::from(figure.figure.0))
            .ok_or(Fault::Escape)?;
        let origin = Pair {
            x: i32::from(figure.origin.x),
            y: i32::from(figure.origin.y),
        };
        batch
            .draw_sprites(Placing::Wrapping, &burst_picture(&picture.sprites, origin))
            .map_err(Fault::Sprites)
    }
}

#[must_use]
pub fn burst_picture(picture: &Spritemap, origin: ScreenPoint) -> SpriteDraw {
    let mut draw = SpriteDraw::default();
    draw.place_with_rows(picture, origin, |row| {
        FigureRequest::burst_piece_row(row, HIDDEN_Y)
    });
    draw
}

fn effect_clip(mut next: u16, first: &Picture, rest: &[Picture]) -> EffectClip {
    let mut show = |picture: &Picture| {
        let figure = FigureId(next);
        next = next.saturating_add(1);
        (
            figure,
            Frames::new(picture.hold.get()).unwrap_or(Frames::ONE),
        )
    };
    EffectClip::showing(show(first), rest.iter().map(show))
}

fn fingerprint(art: &ShaftBurst) -> Result<ContentFingerprint, BurstArtEncoding> {
    let mut bytes = Vec::new();
    for picture in art.smoke.iter().chain(&art.small_explosion) {
        bytes.extend(picture.hold.get().to_le_bytes());
        let len = u64::try_from(picture.sprites.entries.len()).map_err(|_| BurstArtEncoding)?;
        bytes.extend(len.to_le_bytes());
        for entry in &picture.sprites.entries {
            bytes.extend(entry.x.to_le_bytes());
            bytes.push(entry.y);
            bytes.push(u8::from(entry.size == SpriteSize::Large));
            bytes.extend(entry.attributes.tile.to_le_bytes());
            let axes = entry.attributes.flip.axes();
            bytes.extend([
                entry.attributes.palette,
                entry.attributes.priority,
                u8::from(axes.x),
                u8::from(axes.y),
            ]);
        }
    }
    ContentFingerprint::of(&bytes).map_err(|_| BurstArtEncoding)
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ShaftEffects {
    slots: EffectSlots,
    art: Option<ContentFingerprint>,
}

impl ShaftEffects {
    #[must_use]
    pub const fn slots(&self) -> &EffectSlots {
        &self.slots
    }

    fn empty(&self) -> bool {
        self.slots().places().iter().all(Option::is_none)
    }

    pub(in crate::production) fn validate(&self, art: Option<&BurstArt>) -> Result<(), Fault> {
        match (self.art, art) {
            (None, _) if self.empty() => Ok(()),
            (Some(expected), Some(art))
                if expected == art.fingerprint && self.slots.admitted_by(&art.clips) =>
            {
                Ok(())
            }
            _ => Err(Fault::Actor(ActorFault::SHAFT_EFFECT_CONTENT)),
        }
    }
}

impl EscapeShaft {
    pub(in crate::production::played) fn advance_effects(
        &mut self,
        arrival: Option<RumbleBurst>,
        view: Pair<Px>,
        art: Option<&BurstArt>,
    ) -> Result<(), Fault> {
        self.effects.validate(art)?;
        if arrival.is_none() && self.effects.empty() {
            return Ok(());
        }
        let art = art.ok_or(Fault::Actor(ActorFault::SHAFT_EFFECT_CONTENT))?;
        self.effects.art = Some(art.fingerprint);
        self.effects.slots.accept(arrival.map(|burst| Burst {
            kind: match burst.particle {
                RumbleParticle::Smoke => BurstKind::Smoke,
                RumbleParticle::SmallExplosion => BurstKind::SmallExplosion,
            },
            centre: room_point(burst.centre),
        }));
        self.effects
            .slots
            .advance(PreScrollView(room_point(view)), &art.clips);
        Ok(())
    }

    pub fn effect_pictures(
        &self,
        art: &BurstArt,
        view: Pair<Px>,
        shake: effects::quake::Offset,
    ) -> Result<Vec<FigureRequest>, Fault> {
        self.effects.validate(Some(art))?;
        Ok(self
            .effects
            .slots()
            .pictures(
                DrawView(room_point(view)),
                Displacement {
                    dx: shake.x,
                    dy: shake.y,
                },
                &art.clips,
            )
            .collect())
    }

    pub fn restore_effects(&mut self, bytes: &[u8], art: Option<&BurstArt>) -> Result<(), Fault> {
        let restored: ShaftEffects = canonical::from_bytes(bytes)
            .map_err(|_| Fault::Actor(ActorFault::SHAFT_EFFECT_CONTENT))?;
        restored.validate(art)?;
        self.effects = restored;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
