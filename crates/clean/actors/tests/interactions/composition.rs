use std::cmp::Reverse;

use actors::shaft::picture::{
    BodyChoice, EffectSlot, ElevatorAtStart, OverlayVisit, ShaftContribution, ShaftPicture,
    ShaftPictureOpportunity, ShaftPictureOrder, ShaftPreparation, ShaftRoomWork, ShaftRoute,
};
use serde::Deserialize;

use crate::Entry;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Vector {
    id: String,
    source: String,
    entries: Vec<Entry>,
    input: Input,
    after: After,
}

#[derive(Deserialize)]
enum Route {
    Play,
    Passage,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    route: Route,
    work: ShaftRoomWork,
    overlay_turn: OverlayVisit,
    elevator_at_start: Option<ElevatorAtStart>,
    #[serde(rename = "publishes")]
    _publishes: Option<PicturePublication>,
    timer: Option<String>,
    #[serde(default)]
    effects: Vec<(usize, String)>,
    overlay: Option<String>,
    dust: Option<String>,
    body: Option<String>,
    standing: Option<String>,
    #[serde(default)]
    vents: Vec<(usize, String)>,
    held: Option<String>,
}

#[derive(Deserialize)]
enum PicturePublication {
    Held,
    Publishes,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum PicturePlan {
    Hold,
    Prepare,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum DustVisit {
    Skipped,
    Visited,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    dust_visit: DustVisit,
    prepare: PicturePlan,
    order: Option<Vec<String>>,
}

const fn sprite<T, H>(order: ShaftPictureOrder, draw: T) -> ShaftContribution<T, H> {
    ShaftContribution::Sprite { order, draw }
}

fn prepared_dust(preparation: ShaftPreparation) -> DustVisit {
    if preparation.dust_visit() {
        DustVisit::Visited
    } else {
        DustVisit::Skipped
    }
}

fn vent_sprite(position: usize, art: &str) -> Option<ShaftContribution<&str>> {
    super::shaft::station_slot(position).map(|slot| sprite(ShaftPictureOrder::Vent(slot), art))
}

fn effect_sprite(slot: usize, art: &str) -> ShaftContribution<&str> {
    let effect_slot = EffectSlot::new(slot).expect("vector effect slot is in range");
    sprite(ShaftPictureOrder::Effect(Reverse(effect_slot)), art)
}

impl Input {
    fn opportunity(&self) -> ShaftPictureOpportunity {
        let route = match self.route {
            Route::Play => ShaftRoute::Play(self.work),
            Route::Passage => ShaftRoute::Passage,
        };
        let elevator = self.elevator_at_start.unwrap_or(ElevatorAtStart::Unlocked);
        ShaftPictureOpportunity::for_turn(route, self.overlay_turn, elevator)
    }

    fn contributions(&self) -> impl Iterator<Item = ShaftContribution<&str>> {
        struct OwnerRow<'a> {
            order: ShaftPictureOrder,
            sprite: Option<&'a str>,
        }

        let overlay = self
            .overlay
            .as_deref()
            .map(|art| sprite(ShaftPictureOrder::Overlay, art));
        let owner_rows = [
            OwnerRow {
                order: ShaftPictureOrder::HeldBody,
                sprite: self.held.as_deref(),
            },
            OwnerRow {
                order: ShaftPictureOrder::Body(BodyChoice::Standing),
                sprite: self.standing.as_deref(),
            },
            OwnerRow {
                order: ShaftPictureOrder::Body(BodyChoice::Ordinary),
                sprite: self.body.as_deref(),
            },
            OwnerRow {
                order: ShaftPictureOrder::Countdown,
                sprite: self.timer.as_deref(),
            },
        ]
        .into_iter()
        .filter_map(|OwnerRow { order, sprite: art }| Some(sprite(order, art?)));
        let actors = self
            .vents
            .iter()
            .filter_map(|(position, art)| vent_sprite(*position, art));
        let bursts = self
            .effects
            .iter()
            .map(|(slot, art)| effect_sprite(*slot, art));
        let dust = self.dust.as_deref().map(|art| match art {
            "horizontal-only" => ShaftContribution::HorizontalDust(art),
            _ => sprite(ShaftPictureOrder::Dust, art),
        });
        actors
            .chain(overlay)
            .chain(dust)
            .chain(owner_rows)
            .chain(bursts)
    }
}

impl Vector {
    pub(crate) fn run(&self) {
        assert_ne!(self.source.len(), 0, "{} source", self.id);
        assert_ne!(self.entries.len(), 0, "{} entries", self.id);
        let opportunity = self.input.opportunity();
        let dust_visit = match opportunity {
            ShaftPictureOpportunity::Prepare(preparation) => prepared_dust(preparation),
            ShaftPictureOpportunity::Hold => DustVisit::Skipped,
        };
        let picture = opportunity.compose(self.input.contributions());
        assert_eq!(dust_visit, self.after.dust_visit, "{} dust_visit", self.id);
        let plan = match &picture {
            ShaftPicture::Hold => PicturePlan::Hold,
            ShaftPicture::Prepare(_) => PicturePlan::Prepare,
        };
        assert_eq!(plan, self.after.prepare, "{} prepare", self.id);
        if let Some(expected) = &self.after.order {
            let rows = match &picture {
                ShaftPicture::Hold => [].as_slice(),
                ShaftPicture::Prepare(rows) => rows.as_slice(),
            };
            let order: Vec<&str> = rows
                .iter()
                .map(|&row| match row {
                    ShaftContribution::Sprite { draw, .. }
                    | ShaftContribution::HorizontalDust(draw) => draw,
                })
                .collect();
            assert_eq!(&order, expected, "{} order", self.id);
        }
    }
}

#[test]
fn same_row_keeps_owner_order_and_budget() {
    let opportunity = ShaftPictureOpportunity::for_turn(
        ShaftRoute::Play(ShaftRoomWork::Continued),
        OverlayVisit::Visited,
        ElevatorAtStart::Unlocked,
    );
    let body = ShaftPictureOrder::Body(BodyChoice::Ordinary);
    let top = sprite(body, ("top", 7));
    let bottom = sprite(body, ("bottom", 4));
    let timer = sprite(ShaftPictureOrder::Countdown, ("time", 1));
    let dust = ShaftContribution::HorizontalDust(10);
    assert_eq!(
        opportunity.compose([top, dust, timer, bottom]),
        ShaftPicture::Prepare(Vec::from([timer, dust, top, bottom]))
    );
}

#[test]
fn passage_selects_the_starting_lock_and_hold_does_not_visit_contributors() {
    let opportunity = ShaftPictureOpportunity::for_turn(
        ShaftRoute::Passage,
        OverlayVisit::Visited,
        ElevatorAtStart::Locked,
    );
    let preparation = ShaftPreparation::Passage(BodyChoice::Standing);
    assert_eq!(
        opportunity,
        ShaftPictureOpportunity::Prepare(preparation),
        "passage with an overlay turn prepares independently of ordinary room work"
    );

    assert_eq!(preparation.body_choice(), BodyChoice::Standing);
    let orders = [
        ShaftPictureOrder::Body(BodyChoice::Standing),
        ShaftPictureOrder::Body(BodyChoice::Ordinary),
        ShaftPictureOrder::HeldBody,
        ShaftPictureOrder::Countdown,
    ];
    assert_eq!(
        orders
            .into_iter()
            .filter(|&order| preparation.includes(order))
            .collect::<Vec<_>>(),
        [
            ShaftPictureOrder::Body(BodyChoice::Standing),
            ShaftPictureOrder::HeldBody
        ]
    );
    assert_eq!(
        Some(preparation).filter(|prepared| prepared.dust_visit()),
        None
    );

    check_idle_hold();
}

fn check_idle_hold() {
    let held = ShaftPictureOpportunity::for_turn(
        ShaftRoute::Passage,
        OverlayVisit::Skipped,
        ElevatorAtStart::Locked,
    );
    let draws = std::iter::from_fn::<ShaftContribution<()>, _>(|| panic!("hold requested a draw"));
    assert_eq!(held.compose(draws), ShaftPicture::Hold);
}
