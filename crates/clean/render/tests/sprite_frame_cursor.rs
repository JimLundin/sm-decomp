use render::budget::{PastTheReach, Pieces, Placement, Placing, Rules, SlotsUsed, TableSize};
use render::piece::PieceOffset;
use render::sprite::{
    SpriteContributionRefused, SpriteDrawRequest, SpriteFigure, SpriteFrame, SpriteFrameInputs,
    SpriteFrameOrder, SpriteLayer, SpriteLook, SpritePicture, SpritePiece, SpritePriority,
    SpriteRequestOutcome, SpriteSize, contribution, frame,
};
use render::{OwnerSets, SpriteSet};
use types::{Flip, Pair};

const SETS: OwnerSets = OwnerSets {
    beam: SpriteSet::FIRST,
    suit: SpriteSet::FIRST,
    flashing: SpriteSet::FIRST,
    common: SpriteSet::FIRST,
    actors_by_number: Vec::new(),
};

fn small() -> Result<Rules, &'static str> {
    Ok(Rules {
        slots: TableSize::new(16).ok_or("16 slots form one setting")?,
    })
}

fn request(mode: Placing, count: usize) -> Result<SpriteDrawRequest, &'static str> {
    let piece = SpritePiece {
        offset: PieceOffset::new(0, 0).ok_or("zero offset")?,
        look: SpriteLook {
            size: SpriteSize::Small,
            picture: SpritePicture::new(1).ok_or("picture one")?,
            colour_row: SpriteSet::FIRST,
            priority: SpritePriority::new(0).ok_or("lowest priority")?,
            flip: Flip::None,
        },
    };
    Ok(SpriteDrawRequest::unclipped(
        SpriteLayer::Effects,
        SpriteFigure::new(vec![piece; count], Vec::new()).ok_or("valid piece count")?,
        Pair { x: 10, y: 10 },
        mode,
    ))
}

const fn admitted(written: u16, capped: u16, refused: u16) -> SpriteRequestOutcome {
    SpriteRequestOutcome::Admitted {
        clipped: Pieces(0),
        written: Pieces(written),
        capped: Pieces(capped),
        refused: Pieces(refused),
    }
}

struct Expected<'a> {
    next: u16,
    hidden: Option<(u16, u16)>,
    outcomes: &'a [SpriteRequestOutcome],
    refusal: Option<PastTheReach>,
}

fn check(
    rules: Rules,
    requests: &[SpriteDrawRequest],
    Expected {
        next,
        hidden,
        outcomes,
        refusal,
    }: Expected<'_>,
    expected: impl IntoIterator<Item = Result<u16, u16>>,
) -> Result<SpriteFrame, &'static str> {
    let result = frame(
        rules,
        &SETS,
        &SpriteFrameOrder::only(SpriteLayer::Effects),
        requests,
    )
    .map_err(|_| "pieces use their own colours")?;
    assert_eq!(result.rules, rules);
    assert_eq!(result.next, SlotsUsed(next));
    assert_eq!(
        result
            .hidden
            .map(|range| (range.first.get(), range.last.get())),
        hidden
    );
    assert_eq!(result.outcomes, outcomes);
    assert_eq!(result.refusal(), refusal);
    let placements = result
        .writes
        .iter()
        .map(|write| match write.placement {
            Placement::Slot(slot) => Ok(slot.get()),
            Placement::Beyond(setting) => Err(setting.get()),
        })
        .collect::<Vec<_>>();
    assert_eq!(placements, expected.into_iter().collect::<Vec<_>>());
    Ok(result)
}

#[test]
fn cleanup_uses_the_selected_budget_and_each_frame_starts_empty() -> Result<(), &'static str> {
    let mut excluded = request(Placing::Capped, 1)?;
    excluded.layer = SpriteLayer::Samus;
    let requests = [excluded, request(Placing::Capped, 3)?];
    for (rules, last) in [(small()?, 15), (Rules::REFERENCE, 127)] {
        let _ = check(
            rules,
            &requests,
            Expected {
                next: 3,
                hidden: Some((3, last)),
                outcomes: &[SpriteRequestOutcome::MissingLayer, admitted(3, 0, 0)],
                refusal: None,
            },
            (0..3).map(Ok),
        )?;
        let _ = check(
            rules,
            &[],
            Expected {
                next: 0,
                hidden: Some((0, last)),
                outcomes: &[],
                refusal: None,
            },
            (0..0).map(Ok),
        )?;
    }
    Ok(())
}

#[test]
fn capped_full_and_wrapped_zero_have_different_cleanup() -> Result<(), &'static str> {
    for (count, capped) in [(16, 0), (17, 1)] {
        let full = check(
            small()?,
            &[request(Placing::Capped, count)?],
            Expected {
                next: 16,
                hidden: None,
                outcomes: &[admitted(16, capped, 0)],
                refusal: None,
            },
            (0..16).map(Ok),
        )?;
        assert_eq!(full.ordinary_points().count(), 16);
    }
    let wrapped = check(
        small()?,
        &[request(Placing::Wrapping, 16)?],
        Expected {
            next: 0,
            hidden: Some((0, 15)),
            outcomes: &[admitted(16, 0, 0)],
            refusal: None,
        },
        (0..16).map(Ok),
    )?;
    assert_eq!(wrapped.ordinary_points().count(), 0);
    let reused = check(
        small()?,
        &[request(Placing::Wrapping, 17)?],
        Expected {
            next: 1,
            hidden: Some((1, 15)),
            outcomes: &[admitted(17, 0, 0)],
            refusal: None,
        },
        (0..16).chain([0]).map(Ok),
    )?;
    assert_eq!(
        reused
            .ordinary_points()
            .map(|write| write.piece.0)
            .collect::<Vec<_>>(),
        [16]
    );
    Ok(())
}

#[test]
fn refusal_keeps_the_trial_cursor_but_blocks_publication() -> Result<(), &'static str> {
    let mut requests = vec![request(Placing::Lone, 1)?; 16];
    let mut outcomes = vec![admitted(1, 0, 0); 16];
    let _ = check(
        small()?,
        &requests,
        Expected {
            next: 16,
            hidden: None,
            outcomes: &outcomes,
            refusal: None,
        },
        (0..16).map(Ok),
    )?;
    requests.push(request(Placing::Lone, 1)?);
    outcomes.push(admitted(1, 0, 0));
    let _ = check(
        small()?,
        &requests,
        Expected {
            next: 17,
            hidden: None,
            outcomes: &outcomes,
            refusal: None,
        },
        (0..16).map(Ok).chain([Err(0)]),
    )?;
    requests.push(request(Placing::Lone, 1)?);
    outcomes.push(admitted(0, 0, 1));
    let trial = check(
        small()?,
        &requests,
        Expected {
            next: 17,
            hidden: None,
            outcomes: &outcomes,
            refusal: Some(PastTheReach),
        },
        (0..16).map(Ok).chain([Err(0)]),
    )?;
    assert!(trial.refusal().is_some());
    assert_eq!(
        contribution(
            SpriteFrameInputs {
                rules: small()?,
                sets: &SETS
            },
            &SpriteFrameOrder::only(SpriteLayer::Effects),
            SlotsUsed::NONE,
            &requests
        ),
        Err(SpriteContributionRefused::PastTheReach { outcomes })
    );
    Ok(())
}
