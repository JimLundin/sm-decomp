use crate::production::blackout;
use crate::production::hud::countdown_art;
use crate::production::played::shaft::dust;
use crate::production::played::{Content, Fault};
use crate::production::sprite_budget::Refusal;
use crate::state::video::{NmiBatch, StandingStrips};
use actors::shaft::picture::{FigureRequest, ShaftContribution, ShaftPictureOrder};

use data::assets::shaft::Shaft;
use hud::{CountdownPicture, CountdownRefusal};
use player::appearance::{BodyDraw, DustPlacement};
use render::OwnerSets;
use render::budget::Placing;
use render::sprite::{
    SpriteActorDepth, SpriteColours, SpriteContributionRefused, SpriteDrawRequest, SpriteFrame,
    SpriteFrameOrder, SpriteLayer,
};
use types::Pair;

mod publication;
pub(crate) use publication::Sprites;

pub(crate) type ShaftDraw = ShaftContribution<ShaftSprite, u8>;

pub(crate) enum ShaftSprite {
    Countdown(CountdownPicture),
    Effect(FigureRequest),
    Overlay(FigureRequest),
    Dust(DustPlacement),
    Standing(blackout::StandingFrame),
    Body(Vec<BodyDraw>),
    Vent(SpriteDrawRequest),
}

pub(crate) const fn countdown_draw(picture: CountdownPicture) -> Option<ShaftDraw> {
    let CountdownPicture::Shown { .. } = picture else {
        return None;
    };
    Some(ShaftContribution::Sprite {
        order: ShaftPictureOrder::Countdown,
        draw: ShaftSprite::Countdown(picture),
    })
}

pub(crate) const fn dust_draw(dust: DustPlacement) -> Option<ShaftDraw> {
    match dust {
        DustPlacement::None => None,
        DustPlacement::HorizontalOnly { left } => Some(ShaftContribution::HorizontalDust(left)),
        DustPlacement::SmallSprite { .. } => Some(ShaftContribution::Sprite {
            order: ShaftPictureOrder::Dust,
            draw: ShaftSprite::Dust(dust),
        }),
    }
}

pub(crate) fn encode(
    (batch, table): (&mut NmiBatch, &mut render::sprite::SpriteTable),
    draws: Vec<ShaftDraw>,
    content: &Content,
    sets: &OwnerSets,
) -> Result<(), Fault> {
    let art = ShaftEncoding {
        shaft: &content.graphics.as_ref().ok_or(Fault::Escape)?.shaft,
        effects: content.shaft_burst_art.as_ref().ok_or(Fault::Escape)?,
        content,
    };
    let mut picture = Picture::default();
    for draw in draws {
        picture.add(draw, &art)?;
    }
    picture.draw((batch, table), sets)
}

struct ShaftEncoding<'a> {
    shaft: &'a Shaft,
    effects: &'a crate::production::played::shaft::BurstArt,
    content: &'a Content,
}

struct Horizontal {
    index: usize,
    left: u8,
}

struct Standing {
    index: usize,
    strips: StandingStrips,
}

#[derive(Default)]
struct Picture {
    requests: Vec<SpriteDrawRequest>,
    horizontal: Option<Horizontal>,
    standing: Option<Standing>,
}

impl Picture {
    fn add(&mut self, contribution: ShaftDraw, art: &ShaftEncoding<'_>) -> Result<(), Fault> {
        match contribution {
            ShaftContribution::Sprite { order, draw } => self.sprite(order, draw, art),
            ShaftContribution::HorizontalDust(left) => {
                self.horizontal = Some(Horizontal {
                    index: self.requests.len(),
                    left,
                });
                Ok(())
            }
        }
    }

    fn sprite(
        &mut self,
        order: ShaftPictureOrder,
        sprite: ShaftSprite,
        art: &ShaftEncoding<'_>,
    ) -> Result<(), Fault> {
        let content = art.content;
        match sprite {
            ShaftSprite::Countdown(picture) => {
                self.requests
                    .extend(countdown(picture, &content.clock_figures)?);
            }
            ShaftSprite::Effect(figure) => self.requests.push(art.effects.request(figure)?),
            ShaftSprite::Overlay(figure) => self.requests.push(art.overlay(figure)?),
            ShaftSprite::Dust(dust) => {
                self.requests
                    .extend(dust::request(dust, content.jump_dust_art.as_ref())?);
            }
            ShaftSprite::Standing(standing) => self.stand(standing, content)?,
            ShaftSprite::Body(body) => self.body(order, body)?,
            ShaftSprite::Vent(request) => self.requests.push(request),
        }
        Ok(())
    }

    fn body(&mut self, order: ShaftPictureOrder, body: Vec<BodyDraw>) -> Result<(), Fault> {
        let layer = if order == ShaftPictureOrder::HeldBody {
            SpriteLayer::HeldSamus
        } else {
            SpriteLayer::Samus
        };
        for draw in body {
            let group = draw.sprite_group().ok_or(Fault::Sprites(Refusal::Pieces))?;
            self.requests.push(SpriteDrawRequest {
                layer,
                ..group.request()
            });
        }
        Ok(())
    }

    fn stand(&mut self, standing: blackout::StandingFrame, content: &Content) -> Result<(), Fault> {
        let art = content
            .standing
            .as_ref()
            .ok_or(Fault::StandingPicture(blackout::Fault::StandingArt))?;
        let crate::exact::encode::standing::StandingRequest { request, strips } =
            blackout::body::request(standing, art).map_err(Fault::StandingPicture)?;
        self.standing = Some(Standing {
            index: self.requests.len(),
            strips,
        });
        self.requests.push(SpriteDrawRequest {
            layer: SpriteLayer::Samus,
            ..request
        });
        Ok(())
    }

    #[cfg(test)]
    fn encode(self, batch: &mut NmiBatch, sets: &OwnerSets) -> Result<(), Fault> {
        let mut table = crate::exact::sprites::table::admit(batch.sprites.rules(), &batch.oam)
            .map_err(Fault::Sprites)?;
        self.draw((batch, &mut table), sets)?;
        batch.stage_oam(&crate::exact::sprites::table::encode(&table, &batch.oam));
        Ok(())
    }

    fn draw(
        self,
        (batch, table): (&mut NmiBatch, &mut render::sprite::SpriteTable),
        sets: &OwnerSets,
    ) -> Result<(), Fault> {
        let layers = self
            .requests
            .iter()
            .map(|request| request.layer)
            .collect::<Vec<_>>();
        let order = layer_order(layers).ok_or(Fault::Escape)?;
        let frame = render::sprite::frame(batch.sprites.rules(), sets, &order, &self.requests)
            .map_err(|owner| Fault::Sprites(Refusal::NoOwnerSet(owner)))?;
        if let Some(standing) = &self.standing {
            let request = self.requests.get(standing.index).ok_or(Fault::Escape)?;
            standing.check(&frame, request)?;
        }
        let mut next = batch.begin_frame();
        let reset = self.standing.as_ref().map(|standing| standing.index);
        crate::exact::sprites::table::apply(table, &frame, reset).map_err(Fault::Sprites)?;
        next.reserve_sprites(frame.next()).map_err(Fault::Sprites)?;
        if let Some(Horizontal { index, left }) = self.horizontal {
            horizontal(table, &frame, index, left).map_err(Fault::Sprites)?;
        }
        if let Some(Standing { strips, .. }) = self.standing {
            next.queue_standing_strips(strips);
        }

        batch.stage_sprite_frame(&next);
        Ok(())
    }
}

impl Standing {
    fn check(&self, frame: &SpriteFrame, request: &SpriteDrawRequest) -> Result<(), Fault> {
        let start = crate::exact::sprites::requests::cursor_at(frame, self.index)
            .map_err(Fault::Sprites)?;
        if frame
            .rules()
            .slots
            .can_reach_end(start, request.figure.count())
        {
            Err(Fault::StandingPicture(blackout::Fault::StandingPicture))
        } else {
            Ok(())
        }
    }
}

fn layer_order(mut layers: Vec<SpriteLayer>) -> Option<SpriteFrameOrder> {
    layers.dedup();
    SpriteFrameOrder::new(layers)
}

fn horizontal(
    table: &mut render::sprite::SpriteTable,
    frame: &SpriteFrame,
    index: usize,
    left: u8,
) -> Result<(), Refusal> {
    if let Some(piece) = frame.writes.iter().find(|write| write.request.0 >= index) {
        return piece
            .placement
            .slot()
            .map(|_| ())
            .ok_or(Refusal::PastTheEnd);
    }
    table
        .horizontal(frame.next(), left)
        .map_err(|_| Refusal::PastTheEnd)?;
    table
        .finish(frame.next())
        .map_err(|_| Refusal::InvalidCursor)
}

impl ShaftEncoding<'_> {
    fn overlay(&self, figure: FigureRequest) -> Result<SpriteDrawRequest, Fault> {
        let depths = &self.content.depths;
        let request = overlay(
            self.shaft,
            figure,
            depths.overlay,
            self.content.ceres_colours.owners,
        )
        .map_err(Fault::Sprites)?;
        if depths.overlay == depths.vent {
            Ok(SpriteDrawRequest {
                layer: SpriteLayer::ActorsDuringTurns,
                ..request
            })
        } else {
            Ok(request)
        }
    }
}

fn overlay(
    art: &Shaft,
    draw: FigureRequest,
    depth: SpriteActorDepth,
    owners: actors::colour::PaletteOwners,
) -> Result<SpriteDrawRequest, Refusal> {
    let figure = art.overlay_figure(draw.figure).ok_or(Refusal::Pieces)?;
    let at = draw.origin;
    let layer = SpriteLayer::Actors(depth);
    Ok(SpriteDrawRequest {
        colours: SpriteColours::Owner(owners.of(actors::population::stage::DoorOwner::Doors)),
        ..SpriteDrawRequest::unclipped(
            layer,
            figure.clone(),
            Pair { x: at.x, y: at.y },
            Placing::Wrapping,
        )
    })
}

fn countdown(
    picture: CountdownPicture,
    art: &data::assets::countdown::Figures,
) -> Result<Vec<SpriteDrawRequest>, Fault> {
    picture
        .sprite_requests(|| countdown_art(art))
        .map_err(|fault| match fault {
            CountdownRefusal::Art(_) => Fault::Hud,
            CountdownRefusal::TooManyPieces => Fault::Sprites(Refusal::Pieces),
            CountdownRefusal::Budget(SpriteContributionRefused::NoOwnerSet(owner)) => {
                Fault::Sprites(Refusal::NoOwnerSet(owner))
            }
            CountdownRefusal::Budget(_) => Fault::Sprites(Refusal::PastTheReach),
        })?
        .ok_or(Fault::Hud)
}

pub(crate) const fn tilt(
    direction: rooms::shaft_entry::state::RotationDirection,
) -> actors::shaft::rotation::TiltDirection {
    use actors::shaft::rotation::TiltDirection;
    use rooms::shaft_entry::state::RotationDirection;
    match direction {
        RotationDirection::Clockwise => TiltDirection::Forward,
        RotationDirection::Counterclockwise => TiltDirection::Backward,
    }
}

pub(crate) const fn direction(
    tilt: actors::shaft::rotation::TiltDirection,
) -> rooms::shaft_entry::state::RotationDirection {
    use actors::shaft::rotation::TiltDirection;
    use rooms::shaft_entry::state::RotationDirection;
    match tilt {
        TiltDirection::Forward => RotationDirection::Clockwise,
        TiltDirection::Backward => RotationDirection::Counterclockwise,
    }
}

#[cfg(test)]
mod tests;
