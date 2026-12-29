use crate::discovery::state::{FlyingFragment, Fragments, PieceId};
use types::Pair;

use crate::discovery::scene::FragmentContent;

#[must_use]
pub(crate) fn scatter(cohort: &[FragmentContent]) -> Fragments {
    Fragments::gathered(
        cohort
            .iter()
            .enumerate()
            .map_while(|(index, content)| scattered(index, content))
            .collect(),
    )
}

fn scattered(index: usize, content: &FragmentContent) -> Option<FlyingFragment> {
    Some(FlyingFragment {
        identity: PieceId(u8::try_from(index).ok()?),
        place: content.anchor,
        steps: 0,
    })
}

#[must_use]
pub(crate) fn flying(fragments: &Fragments, cohort: &[FragmentContent], floor_y: i32) -> Fragments {
    fragments.updated(|&fragment| flown(fragment, cohort, floor_y))
}

fn flown(
    fragment: FlyingFragment,
    cohort: &[FragmentContent],
    floor_y: i32,
) -> Option<FlyingFragment> {
    let content = fragment.fragment_content(cohort)?;
    let fall = content.track.at(fragment.steps)?;
    let place = Pair {
        x: fragment.place.x.moved(content.drift),
        y: fragment.place.y.moved(fall),
    };
    if place.y.whole() >= floor_y {
        None
    } else {
        Some(FlyingFragment {
            place,
            steps: fragment.steps.saturating_add(1),
            ..fragment
        })
    }
}
