#![cfg(test)]

use core::num::Wrapping;
use play::{TouchdownPublication, TouchdownReceivers};
use player::State;
use player::appearance::{
    Air, AppearanceMoves, Figure, LandingAtmosphereCleared, TouchdownGraphics, UnsupportedAir,
};
use player::pose::Sprite;
use serde::Deserialize;
use types::{
    Facing, Pair, QueueAllowance, SoundIdentity, SoundLibrary, SoundRequest, WholeEnergy, ZERO,
};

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

struct Receivers {
    contact: ContactCase,
    air: Air,
    visits: Vec<Exchange>,
    offered: Vec<SoundRequest>,
    graphics: Option<(AppearanceMoves, Figure)>,
    cleared: Option<LandingAtmosphereCleared>,
}

impl Receivers {
    fn published(&self) -> Vec<Exchange> {
        let contact = self.offered.first().map(|_| Exchange::Contact);
        let graphics = self.cleared.map(|_| Exchange::Graphics);
        contact.into_iter().chain(graphics).collect()
    }
}

impl TouchdownReceivers for Receivers {
    type Refusal = ReceiverRefusal;

    fn contact(&mut self, requests: &[SoundRequest]) -> Result<(), Self::Refusal> {
        self.visits.push(Exchange::Contact);
        if self.contact == ContactCase::Refused {
            return Err(ReceiverRefusal::Contact);
        }
        self.offered = requests.to_vec();
        Ok(())
    }

    fn landing_graphics(
        &mut self,
        moves: AppearanceMoves,
        completed: Figure,
    ) -> Result<(), Self::Refusal> {
        self.visits.push(Exchange::Graphics);
        self.graphics = Some((moves, completed));
        self.cleared = moves
            .landing_atmosphere(self.air, completed)
            .map_err(ReceiverRefusal::Graphics)?;
        Ok(())
    }
}

const LANDING_ALLOWANCE: QueueAllowance = QueueAllowance(6);

const LANDING: SoundRequest = SoundRequest {
    identity: SoundIdentity::SamusLandedOrWallJumped,
    library: SoundLibrary::Samus,
    queue_allowance: LANDING_ALLOWANCE,
};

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

fn requests(case: ContactCase) -> &'static [SoundRequest] {
    match case {
        ContactCase::Land | ContactCase::Refused => &[LANDING],
        ContactCase::Empty => &[],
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
        let publication = TouchdownPublication {
            requests: requests(row.contact),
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
        let refusal = publication
            .publish(&mut receivers)
            .err()
            .map(|refusal| refusal.exchange());
        assert_eq!(receivers.visits, row.visits, "{id}: visits");
        assert_eq!(receivers.published(), row.published, "{id}: published");
        assert_eq!(refusal, row.refusal, "{id}: refusal");
        if refusal != Some(Exchange::Contact) {
            assert_eq!(receivers.offered, publication.requests, "{id}: requests");
        }
        if row.visits.contains(&Exchange::Graphics) {
            assert_eq!(
                receivers.graphics,
                Some((publication.moves, publication.completed)),
                "{id}: moves and completed figure"
            );
        }
    }
}
