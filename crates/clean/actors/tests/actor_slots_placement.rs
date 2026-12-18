use std::cell::Cell;

use actors::slots::{Family, Placement, Slots, TurnOrder};

const PLACEMENTS: [Placement; 2] = [Placement::LowestFree, Placement::HighestFree];

const fn family(placement: Placement) -> Family {
    Family {
        placement,
        turns: TurnOrder::Ascending,
    }
}

fn counted<'c>(
    polls: &'c Cell<u32>,
    names: &'c [&'static str],
) -> impl Iterator<Item = &'static str> + 'c {
    let mut names = names.iter().copied();
    std::iter::from_fn(move || {
        polls.set(polls.get().saturating_add(1));
        names.next()
    })
}

#[test]
fn a_full_pool_draws_no_arrival() {
    for placement in PLACEMENTS {
        let mut pool = Slots::restored(family(placement), [Some("old"), Some("older")]);
        let polls = Cell::new(0);
        pool.place(counted(&polls, &["lost", "also lost"]));
        assert_eq!(polls.get(), 0, "{placement:?}");
        assert_eq!(pool.places(), &[Some("old"), Some("older")]);
    }
}

#[test]
fn filling_the_last_free_slot_ends_the_draws() {
    for (placement, after) in [
        (
            Placement::LowestFree,
            [Some("first"), Some("old"), Some("second")],
        ),
        (
            Placement::HighestFree,
            [Some("second"), Some("old"), Some("first")],
        ),
    ] {
        let mut pool = Slots::restored(family(placement), [None, Some("old"), None]);
        let polls = Cell::new(0);
        pool.place(counted(&polls, &["first", "second", "lost"]));
        assert_eq!(polls.get(), 2, "{placement:?}");
        assert_eq!(pool.places(), &after, "{placement:?}");
    }
}

#[test]
fn arrivals_that_run_out_leave_the_rest_free() {
    for (placement, after) in [
        (Placement::LowestFree, [Some("first"), None, None]),
        (Placement::HighestFree, [None, None, Some("first")]),
    ] {
        let mut pool = Slots::new(family(placement));
        let polls = Cell::new(0);
        pool.place(counted(&polls, &["first"]));
        assert_eq!(polls.get(), 2, "{placement:?}");
        assert_eq!(pool.places(), &after, "{placement:?}");
    }
}
