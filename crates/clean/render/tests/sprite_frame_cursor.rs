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

#[derive(Debug)]
enum SetupError {
    Budget,
    Offset,
    Picture,
    Priority,
    Figure,
    Frame,
}

fn small() -> Result<Rules, SetupError> {
    Ok(Rules {
        slots: TableSize::new(16).ok_or(SetupError::Budget)?,
    })
}

fn request(mode: Placing, count: usize) -> Result<SpriteDrawRequest, SetupError> {
    let piece = SpritePiece {
        offset: PieceOffset::new(0, 0).ok_or(SetupError::Offset)?,
        look: SpriteLook {
            size: SpriteSize::Small,
            picture: SpritePicture::new(1).ok_or(SetupError::Picture)?,
            colour_row: SpriteSet::FIRST,
            priority: SpritePriority::new(0).ok_or(SetupError::Priority)?,
            flip: Flip::None,
        },
    };
    Ok(SpriteDrawRequest::unclipped(
        SpriteLayer::Effects,
        SpriteFigure::new(std::iter::repeat_n(piece, count).collect(), Vec::new())
            .ok_or(SetupError::Figure)?,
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

#[derive(Debug, PartialEq, Eq)]
struct ExpectedHidden {
    first: u16,
    last: u16,
}

struct Expected<'a> {
    next: u16,
    hidden: Option<ExpectedHidden>,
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
) -> Result<SpriteFrame, SetupError> {
    let result = frame(
        rules,
        &SETS,
        &SpriteFrameOrder::only(SpriteLayer::Effects),
        requests,
    )
    .map_err(|_| SetupError::Frame)?;
    assert_eq!(result.rules(), rules);
    assert_eq!(result.next().count(), next);
    assert_eq!(
        result.hidden.map(|range| ExpectedHidden {
            first: range.first.get(),
            last: range.last.get()
        }),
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
fn cleanup_uses_the_selected_budget_and_each_frame_starts_empty() -> Result<(), SetupError> {
    let excluded = SpriteDrawRequest {
        layer: SpriteLayer::Samus,
        ..request(Placing::Capped, 1)?
    };
    let requests = [excluded, request(Placing::Capped, 3)?];
    check_cleanup(small()?, 15, &requests)?;
    check_cleanup(Rules::REFERENCE, 127, &requests)?;
    Ok(())
}

fn check_cleanup(
    rules: Rules,
    last: u16,
    requests: &[SpriteDrawRequest],
) -> Result<(), SetupError> {
    let _ = check(
        rules,
        requests,
        Expected {
            next: 3,
            hidden: Some(ExpectedHidden { first: 3, last }),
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
            hidden: Some(ExpectedHidden { first: 0, last }),
            outcomes: &[],
            refusal: None,
        },
        (0..0).map(Ok),
    )?;
    Ok(())
}

#[test]
fn capped_full_and_wrapped_zero_have_different_cleanup() -> Result<(), SetupError> {
    check_full(16, 0)?;
    check_full(17, 1)?;
    check_wrapped()?;
    check_reused()?;
    Ok(())
}

fn check_full(count: usize, capped: u16) -> Result<(), SetupError> {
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
    Ok(())
}

fn check_wrapped() -> Result<(), SetupError> {
    let wrapped = check(
        small()?,
        &[request(Placing::Wrapping, 16)?],
        Expected {
            next: 0,
            hidden: Some(ExpectedHidden { first: 0, last: 15 }),
            outcomes: &[admitted(16, 0, 0)],
            refusal: None,
        },
        (0..16).map(Ok),
    )?;
    assert_eq!(wrapped.ordinary_points().count(), 0);
    Ok(())
}

fn check_reused() -> Result<(), SetupError> {
    let reused = check(
        small()?,
        &[request(Placing::Wrapping, 17)?],
        Expected {
            next: 1,
            hidden: Some(ExpectedHidden { first: 1, last: 15 }),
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
fn refusal_keeps_the_trial_cursor_but_blocks_publication() -> Result<(), SetupError> {
    check_lone_prefixes()?;
    check_refused_trial(&lone_requests(18)?)?;
    Ok(())
}
fn lone_requests(count: usize) -> Result<Vec<SpriteDrawRequest>, SetupError> {
    Ok(std::iter::repeat_n(request(Placing::Lone, 1)?, count).collect())
}
fn check_lone_prefixes() -> Result<(), SetupError> {
    let _ = check(
        small()?,
        &lone_requests(16)?,
        Expected {
            next: 16,
            hidden: None,
            outcomes: &std::iter::repeat_n(admitted(1, 0, 0), 16).collect::<Vec<_>>(),
            refusal: None,
        },
        (0..16).map(Ok),
    )?;
    let _ = check(
        small()?,
        &lone_requests(17)?,
        Expected {
            next: 17,
            hidden: None,
            outcomes: &std::iter::repeat_n(admitted(1, 0, 0), 17).collect::<Vec<_>>(),
            refusal: None,
        },
        (0..16).map(Ok).chain([Err(0)]),
    )?;
    Ok(())
}

fn check_refused_trial(requests: &[SpriteDrawRequest]) -> Result<(), SetupError> {
    let outcomes = std::iter::repeat_n(admitted(1, 0, 0), 17)
        .chain([admitted(0, 0, 1)])
        .collect::<Vec<_>>();
    let trial = check(
        small()?,
        requests,
        Expected {
            next: 17,
            hidden: None,
            outcomes: &outcomes,
            refusal: Some(PastTheReach),
        },
        (0..16).map(Ok).chain([Err(0)]),
    )?;
    assert_eq!(trial.refusal(), Some(PastTheReach));
    assert_eq!(
        contribution(
            SpriteFrameInputs {
                rules: small()?,
                sets: &SETS
            },
            &SpriteFrameOrder::only(SpriteLayer::Effects),
            SlotsUsed::NONE,
            requests
        ),
        Err(SpriteContributionRefused::PastTheReach { outcomes })
    );
    Ok(())
}

#[test]
fn a_larger_budget_cannot_admit_a_cursor_for_a_smaller_one() -> Result<(), SetupError> {
    let rules = small()?;
    let mut used = SlotsUsed::restore(Rules::REFERENCE, 18).unwrap();
    let invalid = render::budget::InvalidCursor { raw: 18 };
    assert_eq!(
        contribution(
            SpriteFrameInputs { rules, sets: &SETS },
            &SpriteFrameOrder::only(SpriteLayer::Effects),
            used,
            &[],
        ),
        Err(SpriteContributionRefused::InvalidCursor(invalid))
    );
    assert_eq!(
        render::budget::finish_checked(rules, &mut used),
        Err(invalid)
    );
    assert_eq!(used.count(), 18);
    Ok(())
}
