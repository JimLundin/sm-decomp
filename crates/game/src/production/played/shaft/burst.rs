use super::EscapeShaft;
use crate::production::played::Fault;
use crate::production::played::station::ActorFault;
use crate::state::video::NmiBatch;
use actors::shaft::overlay::{RumbleBurst, RumbleParticle};
use actors::{
    effect::{Burst, BurstKind, EffectClip, EffectClips, EffectShow, EffectSlots},
    shaft::picture::{
        Displacement, DrawView, FigureId, FigureRequest, PreScrollView, ShaftPictureOrder,
    },
};
use data::assets::{
    fingerprint::ContentFingerprint,
    room_effects::{Picture, ShaftBurst},
};
use data::spritemap::Spritemap;
use render::budget::Placing;
use render::sprite::{SpriteDrawRequest, SpriteFigure, SpriteLayer};
use serde::{Deserialize, Serialize};
use types::{Pair, Px, program::Frames};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BurstArt {
    art: ShaftBurst,
    clips: EffectClips,
    fingerprint: ContentFingerprint,
}

#[derive(Serialize)]
struct BurstArtWire<'art> {
    art: &'art ShaftBurst,
    fingerprint: &'art ContentFingerprint,
}

impl Serialize for BurstArt {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        BurstArtWire {
            art: &self.art,
            fingerprint: &self.fingerprint,
        }
        .serialize(serializer)
    }
}

#[derive(Debug)]
pub enum BurstArtEncoding {
    SmokeLength,
    Fingerprint,
}

impl BurstArt {
    pub fn new(art: ShaftBurst) -> Result<Self, BurstArtEncoding> {
        let [smoke, smoke_rest @ ..] = &art.smoke;
        let [explosion, explosion_rest @ ..] = &art.small_explosion;
        let explosion_start =
            u16::try_from(art.smoke.len()).map_err(|_| BurstArtEncoding::SmokeLength)?;
        let clips = enum_map::EnumMap::from_array([
            effect_clip(0, smoke, smoke_rest),
            effect_clip(explosion_start, explosion, explosion_rest),
        ]);
        let fingerprint =
            ContentFingerprint::of(&art).map_err(|_| BurstArtEncoding::Fingerprint)?;
        Ok(Self {
            art,
            clips,
            fingerprint,
        })
    }

    pub fn draw(&self, batch: &mut NmiBatch, figure: FigureRequest) -> Result<(), Fault> {
        match figure.order {
            ShaftPictureOrder::Effect(_) => Ok(()),
            ShaftPictureOrder::Countdown
            | ShaftPictureOrder::Overlay
            | ShaftPictureOrder::Dust
            | ShaftPictureOrder::Body(_)
            | ShaftPictureOrder::Vent(_)
            | ShaftPictureOrder::HeldBody => Err(Fault::Escape),
        }?;
        let FigureId(shown) = figure.figure;
        let picture = self
            .art
            .smoke
            .iter()
            .chain(&self.art.small_explosion)
            .nth(usize::from(shown))
            .ok_or(Fault::Escape)?;
        let origin = Pair {
            x: i32::from(figure.origin.x),
            y: i32::from(figure.origin.y),
        };
        batch
            .append_sprite_request(
                &data::assets::actors::BASE_COLOURS,
                &burst_picture(&picture.sprites, origin).ok_or(Fault::Sprites(
                    crate::production::sprite_budget::Refusal::Pieces,
                ))?,
            )
            .map_err(Fault::Sprites)
    }
}

#[must_use]
pub fn burst_picture(picture: &Spritemap, origin: Pair<i32>) -> Option<SpriteDrawRequest> {
    let pieces = picture
        .entries
        .iter()
        .map(|entry| burst_piece(*entry, origin));
    let figure = SpriteFigure::new(pieces.collect::<Option<Vec<_>>>()?, Vec::new())?;
    Some(SpriteDrawRequest::unclipped(
        SpriteLayer::Bursts,
        figure,
        Pair { x: 0, y: 0 },
        Placing::Wrapping,
    ))
}

fn burst_piece(
    entry: data::spritemap::SpritemapEntry,
    origin: Pair<i32>,
) -> Option<render::sprite::SpritePiece> {
    let x = origin.x.wrapping_add(i32::from(entry.x));
    let row = origin.y.wrapping_add(i32::from(entry.y.cast_signed()));
    let [low, high, ..] = x.to_le_bytes();
    let [y, ..] =
        FigureRequest::burst_piece_row(row, crate::exact::sprites::HIDDEN_Y).to_le_bytes();
    data::spritemap::SpritemapEntry {
        x: i16::from_le_bytes([low, high]),
        y,
        ..entry
    }
    .wrapping_piece()
}

fn effect_clip(next: u16, first: &Picture, rest: &[Picture]) -> EffectClip {
    EffectClip::showing(
        effect_show(next, first),
        &rest
            .iter()
            .scan(next.saturating_add(1), |figure, picture| {
                Some(numbered_show(figure, picture))
            })
            .collect::<Vec<EffectShow>>(),
    )
}

fn numbered_show(figure: &mut u16, picture: &Picture) -> EffectShow {
    let after = figure.saturating_add(1);
    effect_show(core::mem::replace(figure, after), picture)
}

fn effect_show(figure: u16, picture: &Picture) -> EffectShow {
    EffectShow {
        figure: FigureId(figure),
        hold: Frames::new(picture.hold.get()).unwrap_or(Frames::ONE),
    }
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

    const fn adopt_art(&mut self, art: ContentFingerprint) {
        self.art = Some(art);
    }

    fn has_no_bursts(&self) -> bool {
        self.slots().places().iter().all(Option::is_none)
    }

    pub(in crate::production) fn validate(&self, art: Option<&BurstArt>) -> Result<(), Fault> {
        match (self.art, art) {
            (None, _) if self.has_no_bursts() => Ok(()),
            (Some(expected), Some(supplied))
                if expected == supplied.fingerprint
                    && self.slots.is_admitted_by(&supplied.clips) =>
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
        if arrival.is_none() && self.effects.has_no_bursts() {
            return Ok(());
        }
        let effects = art.ok_or(Fault::Actor(ActorFault::SHAFT_EFFECT_CONTENT))?;
        self.effects.adopt_art(effects.fingerprint);
        let arriving = arrival.map(|burst| Burst {
            kind: match burst.particle {
                RumbleParticle::Smoke => BurstKind::Smoke,
                RumbleParticle::SmallExplosion => BurstKind::SmallExplosion,
            },
            centre: burst.centre.into(),
        });
        self.effects.slots.accept(arriving.as_slice());
        self.effects
            .slots
            .advance(PreScrollView(view.into()), &effects.clips);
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
                DrawView(view.into()),
                Displacement {
                    dx: shake.x,
                    dy: shake.y,
                },
                &art.clips,
            )
            .into_iter()
            .collect())
    }

    pub fn restore_effects(
        &mut self,
        bytes: &canonical::CheckpointBytes,
        art: Option<&BurstArt>,
    ) -> Result<(), Fault> {
        let restored: ShaftEffects = canonical::from_bytes(bytes)
            .map_err(|_| Fault::Actor(ActorFault::SHAFT_EFFECT_CONTENT))?;
        restored.validate(art)?;
        self.effects = restored;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
