use actors::slots::{Family, Placement, Slots, TurnOrder};

const PLACEMENTS: [Placement; 2] = [Placement::LowestFree, Placement::HighestFree];

const fn family(placement: Placement) -> Family {
    Family {
        placement,
        turns: TurnOrder::Ascending,
    }
}

fn counted<'c>(
    polls: &'c mut u32,
    names: &'c [&'static str],
) -> impl Iterator<Item = &'static str> + 'c {
    let mut unique_names = names.iter().copied();
    std::iter::from_fn(move || {
        *polls = polls.saturating_add(1);
        unique_names.next()
    })
}

#[test]
fn a_full_pool_draws_no_arrival() {
    for placement in PLACEMENTS {
        let mut pool = Slots::restored(family(placement), [Some("old"), Some("older")]);
        let mut polls = 0;
        pool.place(counted(&mut polls, &["lost", "also lost"]));
        assert_eq!(polls, 0, "{placement:?}");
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
        let mut polls = 0;
        pool.place(counted(&mut polls, &["first", "second", "lost"]));
        assert_eq!(polls, 2, "{placement:?}");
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
        let mut polls = 0;
        pool.place(counted(&mut polls, &["first"]));
        assert_eq!(polls, 2, "{placement:?}");
        assert_eq!(pool.places(), &after, "{placement:?}");
    }
}
