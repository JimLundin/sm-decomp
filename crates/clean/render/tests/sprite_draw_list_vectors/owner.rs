use render::budget::{InvalidCursor, Placing, Rules, SlotsUsed};
use render::sprite::{
    SpriteArtBase, SpriteColours, SpriteContributionRefused, SpriteDrawRequest, SpriteFrameInputs,
    SpriteFrameOrder, SpriteLayer, SpriteRequestOutcome, SpriteSpan, SpriteWindow, contribution,
    frame,
};
use render::{
    ActorOwner, ActorSet, Colour, ColourOwner, NoOwnerSet, PALETTE_SLOTS, Palette, SEEN_COLOURS,
    SpriteSet, TileSet,
};
use serde::Deserialize;
use types::Pair;

use super::{PieceRow, figure, fixtures, vector_sets};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OwnerVector {
    id: String,
    entries: Vec<String>,
    pieces: Vec<PieceRow>,
    art_base: SpriteArtBase,
    assignments: vector_file::NonEmpty<Assignment>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Assignment {
    common: SpriteSet,
    placed: Vec<SpriteSet>,
    first_visible: usize,
}

impl OwnerVector {
    fn check(&self) {
        assert_ne!(self.entries.len(), 0, "{}", self.id);
        let order = SpriteFrameOrder::only(SpriteLayer::Effects);
        let request = SpriteDrawRequest {
            colours: SpriteColours::JoinedOwner(ColourOwner::Common),
            art_base: self.art_base,
            ..SpriteDrawRequest::unclipped(
                SpriteLayer::Effects,
                figure(&self.pieces),
                Pair { x: 0, y: 0 },
                Placing::Wrapping,
            )
        };
        for assignment in &self.assignments {
            assignment.check(&order, &request, &self.id);
        }
        check_refusals(&order, &request);
    }
}

impl Assignment {
    fn check(&self, order: &SpriteFrameOrder, request: &SpriteDrawRequest, id: &str) {
        let requests = core::slice::from_ref(request);
        let colour = Colour::from_channels([9, 4, 2]);
        let visible = [colour; SEEN_COLOURS];
        let transparent = Colour::from_channels([1, 2, 3]);
        let initial = Palette([transparent; PALETTE_SLOTS]);
        let sets = render::OwnerSets {
            common: self.common,
            ..vector_sets()
        };
        let mut palette = initial.clone();
        palette.lay(&sets, ColourOwner::Common, &visible).unwrap();
        let picture = frame(Rules::REFERENCE, &sets, order, requests).unwrap();
        let placed: Vec<_> = picture
            .writes
            .iter()
            .map(|write| write.look.colour_row)
            .collect();
        assert_eq!(placed, self.placed, "{id}: placed sets");
        let first = self.first_visible;
        let end = first.strict_add(visible.len());
        let Palette(mut expected) = initial;
        expected
            .get_mut(first..end)
            .unwrap()
            .copy_from_slice(&visible);
        assert_eq!(
            palette,
            Palette(expected),
            "{id}: palette and transparent entry"
        );
    }
}

fn check_refusals(order: &SpriteFrameOrder, request: &SpriteDrawRequest) {
    let mut sets = vector_sets();
    let tile_owner = ColourOwner::Actor(ActorOwner(8));
    sets.actors_by_number
        .push(Some(ActorSet::Tile(TileSet::new(2).unwrap())));
    assert_eq!(sets.holds(tile_owner), Ok(()));
    assert_eq!(sets.holds(ColourOwner::Tiles), Ok(()));

    for owner in [
        ColourOwner::Actor(ActorOwner(9)),
        tile_owner,
        ColourOwner::Tiles,
    ] {
        let unresolved = SpriteDrawRequest {
            colours: SpriteColours::Owner(owner),
            ..request.clone()
        };
        check_owner_refusal(&sets, order, &unresolved, owner);
        check_culled_owner(&sets, order, unresolved);
    }
}

fn check_owner_refusal(
    sets: &render::OwnerSets,
    order: &SpriteFrameOrder,
    request: &SpriteDrawRequest,
    owner: ColourOwner,
) {
    let requests = core::slice::from_ref(request);
    let rules = Rules::REFERENCE;
    let error = NoOwnerSet(owner);
    assert_eq!(frame(rules, sets, order, requests), Err(error));
    let accepted_then_refused = [
        SpriteDrawRequest {
            colours: SpriteColours::Own,
            ..request.clone()
        },
        request.clone(),
    ];
    assert_eq!(
        contribution(
            SpriteFrameInputs { rules, sets },
            order,
            SlotsUsed::restore(rules, 4).unwrap(),
            &accepted_then_refused
        ),
        Err(SpriteContributionRefused::NoOwnerSet(error))
    );
    let invalid = u16::MAX;
    assert_eq!(
        render::sprite::contribution_raw(
            SpriteFrameInputs { rules, sets },
            order,
            invalid,
            requests
        ),
        Err(SpriteContributionRefused::InvalidCursor(InvalidCursor {
            raw: invalid
        }))
    );
}

fn check_culled_owner(
    sets: &render::OwnerSets,
    order: &SpriteFrameOrder,
    request: SpriteDrawRequest,
) {
    let rules = Rules::REFERENCE;
    let other = SpriteFrameOrder::only(SpriteLayer::Samus);
    let missing = frame(rules, sets, &other, core::slice::from_ref(&request)).unwrap();
    assert_eq!(missing.outcomes, [SpriteRequestOutcome::MissingLayer]);
    let outside = SpriteDrawRequest {
        window: Some(SpriteWindow {
            rows: SpriteSpan::new(1, 3).unwrap(),
            columns: None,
        }),
        ..request
    };
    let culled = frame(rules, sets, order, &[outside]).unwrap();
    assert_eq!(culled.outcomes, [SpriteRequestOutcome::OutsideWindow]);
}

#[test]
fn vent_colours_follow_the_owner_assignment() {
    for vector in &fixtures().owner_assignment {
        vector.check();
    }
}
