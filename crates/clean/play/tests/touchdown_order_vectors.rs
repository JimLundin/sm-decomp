#![cfg(test)]

use core::num::Wrapping;
use play::TouchdownPublication;
use player::State;
use player::appearance::{
    Air, AppearanceMoves, Figure, LandingAtmosphereCleared, TouchdownGraphics, UnsupportedAir,
};
use player::pose::Sprite;
use serde::Deserialize;
use sound::{CueId, EffectOccasion, EffectOffer};
use types::{Facing, Pair, WholeEnergy, ZERO};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    touchdown_publication: Vec<TouchdownVector>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ContactCase {
    Land,
    Empty,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum GraphicsCase {
    Clear,
    Empty,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Exchange {
    Contact,
    Graphics,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TouchdownVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "cut")]
    _cut: Option<u32>,
    contact: ContactCase,
    graphics: GraphicsCase,
    visits: Vec<Exchange>,
    published: Vec<Exchange>,
    refusal: Option<Exchange>,
}

#[derive(Debug, PartialEq, Eq)]
enum ReceiverRefusal {
    Contact,
    Graphics(UnsupportedAir),
}

impl ReceiverRefusal {
    const fn exchange(&self) -> Exchange {
        match self {
            Self::Contact => Exchange::Contact,
            Self::Graphics(_) => Exchange::Graphics,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct LandingGraphics {
    moves: AppearanceMoves,
    completed: Figure,
}

struct Receivers {
    contact: ContactCase,
    air: Air,
    visits: Vec<Exchange>,
    offered: Vec<EffectOffer>,
    graphics: Option<LandingGraphics>,
    cleared: Option<LandingAtmosphereCleared>,
}

impl Receivers {
    fn publish(&mut self, publication: &TouchdownPublication) -> Result<(), ReceiverRefusal> {
        publication
            .contact(|offers| self.contact(offers))?
            .landing_graphics(|moves, completed| self.landing_graphics(moves, completed))
    }

    fn published(&self) -> Vec<Exchange> {
        let contact = self.offered.first().map(|_| Exchange::Contact);
        let graphics = self.cleared.map(|_| Exchange::Graphics);
        contact.into_iter().chain(graphics).collect()
    }
}

impl Receivers {
    fn contact(&mut self, offers: &[EffectOffer]) -> Result<(), ReceiverRefusal> {
        self.visits.push(Exchange::Contact);
        if self.contact == ContactCase::Refused {
            Err(ReceiverRefusal::Contact)
        } else {
            self.offered = offers.to_vec();
            Ok(())
        }
    }

    fn landing_graphics(
        &mut self,
        moves: AppearanceMoves,
        completed: Figure,
    ) -> Result<(), ReceiverRefusal> {
        self.visits.push(Exchange::Graphics);
        self.graphics = Some(LandingGraphics { moves, completed });
        self.cleared = moves
            .landing_atmosphere(self.air, completed)
            .map_err(ReceiverRefusal::Graphics)?;
        Ok(())
    }
}

const LANDING: EffectOffer = EffectOffer::usual(CueId::Land);

fn vectors() -> Vec<TouchdownVector> {
    let text = vector_file::read("touchdown-order").expect("expected the touchdown vectors");
    let file: VectorFile = toml::from_str(&text).expect("expected the vectors to parse");
    file.touchdown_publication
}

fn before_figure() -> Figure {
    let centre = Pair { x: ZERO, y: ZERO };
    State::appears(centre, Facing::Right, WholeEnergy::ZERO).figure
}

fn completed_figure() -> Figure {
    Figure {
        sprite: Sprite::SpaceJump,
        ..before_figure()
    }
}

const fn offers(case: ContactCase) -> Option<EffectOffer> {
    match case {
        ContactCase::Land | ContactCase::Refused => Some(LANDING),
        ContactCase::Empty => None,
    }
}

fn moves(case: GraphicsCase) -> AppearanceMoves {
    let touchdown = match case {
        GraphicsCase::Clear | GraphicsCase::Refused => TouchdownGraphics::Published,
        GraphicsCase::Empty => TouchdownGraphics::Held,
    };
    AppearanceMoves::Moved {
        pose_change: Some(before_figure()),
        centre: Pair {
            x: Wrapping(0),
            y: Wrapping(0),
        },
        touchdown,
    }
}

fn air(case: GraphicsCase) -> Air {
    match case {
        GraphicsCase::Clear | GraphicsCase::Empty => Air::Dry,
        GraphicsCase::Refused => Air::Other,
    }
}

#[test]
fn the_fixture_tells_the_before_figure_from_the_completed_one() {
    assert_ne!(before_figure(), completed_figure());
}

#[test]
fn each_touchdown_visits_contact_then_landing_graphics_with_its_values() {
    for row in vectors() {
        let id = &row.id;
        let offered = offers(row.contact);
        let publication = TouchdownPublication {
            offers: Vec::from_iter(offered),
            moves: moves(row.graphics),
            completed: completed_figure(),
        };
        let mut receivers = Receivers {
            contact: row.contact,
            air: air(row.graphics),
            visits: Vec::new(),
            offered: Vec::new(),
            graphics: None,
            cleared: None,
        };
        let refusal = receivers
            .publish(&publication)
            .err()
            .map(|refusal| refusal.exchange());
        assert_eq!(receivers.visits, row.visits, "{id}: visits");
        assert_eq!(receivers.published(), row.published, "{id}: published");
        assert_eq!(refusal, row.refusal, "{id}: refusal");
        if refusal != Some(Exchange::Contact) {
            assert_eq!(receivers.offered, publication.offers, "{id}: offers");
        }
        if row.visits.contains(&Exchange::Graphics) {
            assert_eq!(
                receivers.graphics,
                Some(LandingGraphics {
                    moves: publication.moves,
                    completed: publication.completed,
                }),
                "{id}: moves and completed figure"
            );
        }
    }
}

#[test]
fn a_touchdown_forwards_action_and_contact_offers_in_producer_order() {
    let offers = [
        EffectOffer::new(CueId::SpinEnded, EffectOccasion::Touchdown),
        LANDING,
    ];
    let publication = TouchdownPublication {
        offers: Vec::from(offers),
        moves: moves(GraphicsCase::Clear),
        completed: completed_figure(),
    };
    let mut receivers = Receivers {
        contact: ContactCase::Land,
        air: Air::Dry,
        visits: Vec::new(),
        offered: Vec::new(),
        graphics: None,
        cleared: None,
    };
    receivers.publish(&publication).unwrap();
    assert_eq!(receivers.offered, offers);
    assert_eq!(receivers.visits, [Exchange::Contact, Exchange::Graphics]);
}
