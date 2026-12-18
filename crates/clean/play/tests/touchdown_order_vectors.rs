#![cfg(test)]

use core::num::Wrapping;
use play::{TouchdownPublication, TouchdownReceivers};
use player::State;
use player::appearance::{
    Air, AppearanceMoves, Figure, LandingAtmosphereCleared, TouchdownGraphics, UnsupportedAir,
};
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
enum Source {
    #[serde(rename = "recorded")]
    Recorded,
    #[serde(rename = "constructed")]
    Constructed,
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
    source: Source,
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
    published: Vec<Exchange>,
    cleared: Option<LandingAtmosphereCleared>,
}

impl TouchdownReceivers for Receivers {
    type Refusal = ReceiverRefusal;

    fn contact(&mut self, requests: &[SoundRequest]) -> Result<(), Self::Refusal> {
        self.visits.push(Exchange::Contact);
        if self.contact == ContactCase::Refused {
            return Err(ReceiverRefusal::Contact);
        }
        if !requests.is_empty() {
            self.published.push(Exchange::Contact);
        }
        Ok(())
    }

    fn landing_graphics(
        &mut self,
        moves: AppearanceMoves,
        completed: Figure,
    ) -> Result<(), Self::Refusal> {
        self.visits.push(Exchange::Graphics);
        self.cleared = moves
            .landing_atmosphere(self.air, completed)
            .map_err(ReceiverRefusal::Graphics)?;
        if self.cleared.is_some() {
            self.published.push(Exchange::Graphics);
        }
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

fn completed_figure() -> Figure {
    let centre = Pair { x: ZERO, y: ZERO };
    State::appears(centre, Facing::Right, WholeEnergy::ZERO).figure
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
        pose_change: None,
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
fn each_constructed_touchdown_visits_contact_then_landing_graphics() {
    let rows = vectors();
    let constructed: Vec<_> = rows
        .iter()
        .filter(|row| row.source == Source::Constructed)
        .collect();
    assert!(!constructed.is_empty(), "expected constructed vectors");
    for row in constructed {
        let id = &row.id;
        let completed = completed_figure();
        let publication = TouchdownPublication {
            requests: requests(row.contact),
            moves: moves(row.graphics),
            completed,
        };
        let mut receivers = Receivers {
            contact: row.contact,
            air: air(row.graphics),
            visits: Vec::new(),
            published: Vec::new(),
            cleared: None,
        };
        let refusal = publication
            .publish(&mut receivers)
            .err()
            .map(|refusal| refusal.exchange());
        assert_eq!(receivers.visits, row.visits, "{id}: visits");
        assert_eq!(receivers.published, row.published, "{id}: published");
        assert_eq!(refusal, row.refusal, "{id}: refusal");
        let expected_clear = if row.published.contains(&Exchange::Graphics) {
            Some(LandingAtmosphereCleared(completed))
        } else {
            None
        };
        assert_eq!(receivers.cleared, expected_clear, "{id}: completed figure");
    }
}

#[test]
fn each_recorded_touchdown_is_left_to_the_production_entry() {
    let recorded = vectors()
        .into_iter()
        .filter(|row| row.source == Source::Recorded)
        .count();
    assert!(recorded > 0, "expected recorded vectors for integration");
}
