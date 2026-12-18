//! A room's family of actors or effects in stable numbered slots, from the actor-slots spec.
//!
//! The family supplies the capacity as `N`, and its placement and turn orders as a [`Family`].

/// Which free slot a new occupant takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    LowestFree,
    HighestFree,
}

/// The order in which a pass visits the occupied slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnOrder {
    Ascending,
    Descending,
}

/// The orders a family selects for its pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Family {
    pub placement: Placement,
    pub turns: TurnOrder,
}

/// A stable slot ordinal, 0 through capacity minus 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slot(u8);

impl Slot {
    #[must_use]
    pub const fn ordinal(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// What a turn leaves behind: the occupant's resulting State if it stays, and the new occupants
/// it hands over, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turned<T, A> {
    pub stays: Option<T>,
    pub arrivals: A,
}

impl<T> Turned<T, [T; 0]> {
    /// A turn that hands over no arrivals.
    #[must_use]
    pub const fn alone(stays: Option<T>) -> Self {
        Self {
            stays,
            arrivals: [],
        }
    }
}

/// A pool of `N` stable slots, each empty or holding one occupant with its family's State.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slots<T, const N: usize> {
    family: Family,
    places: [Option<T>; N],
}

impl<T, const N: usize> Slots<T, N> {
    /// A capacity is 1 through 255 slots.
    const CAPACITY: () = assert!(N >= 1 && N <= 255, "a pool holds 1 through 255 slots");

    /// `PlaceInASlot`: all slots start empty.
    #[must_use]
    pub fn new(family: Family) -> Self {
        Self::restored(family, core::array::from_fn(|_| None))
    }

    /// A pool restored with exactly these occupants in these slots.
    #[must_use]
    pub const fn restored(family: Family, places: [Option<T>; N]) -> Self {
        let () = Self::CAPACITY;
        Self { family, places }
    }

    #[must_use]
    pub const fn places(&self) -> &[Option<T>; N] {
        &self.places
    }

    /// The occupied slots in ascending slot order.
    pub fn occupied(&self) -> impl DoubleEndedIterator<Item = (Slot, &T)> {
        self.places
            .iter()
            .zip(0..=u8::MAX)
            .filter_map(|(place, ordinal)| Some((Slot(ordinal), place.as_ref()?)))
    }

    /// `PlaceInASlot`: each arrival in the order supplied takes the family's preferred free
    /// slot, or is discarded when the pool is full.
    pub fn place(&mut self, arrivals: impl IntoIterator<Item = T>) {
        for arrival in arrivals {
            let mut free = self.places.iter_mut().filter(|place| place.is_none());
            let preferred = match self.family.placement {
                Placement::LowestFree => free.next(),
                Placement::HighestFree => free.next_back(),
            };
            match preferred {
                Some(place) => *place = Some(arrival),
                None => return,
            }
        }
    }

    /// `ReplaceRoomOccupants`: clear the old room's occupants, then place the new room's in
    /// order.
    pub fn replace(&mut self, occupants: impl IntoIterator<Item = T>) {
        self.places.fill_with(|| None);
        self.place(occupants);
    }

    /// `SlotsTakeTurns`: give each occupant present when the pass starts one turn, in the
    /// family's turn order. A leaving occupant frees its slot before its turn's arrivals are placed, and
    /// those arrivals wait for the next pass. A held pass doesn't call this.
    pub fn take_turns<A: IntoIterator<Item = T>>(
        &mut self,
        mut turn: impl FnMut(Slot, T) -> Turned<T, A>,
    ) {
        let present = self.places.each_ref().map(Option::is_some);
        for slot in self.visit_order() {
            let index = slot.index();
            if !present.get(index).copied().unwrap_or_default() {
                continue;
            }
            let Some(occupant) = self.places.get_mut(index).and_then(Option::take) else {
                continue;
            };
            let Turned { stays, arrivals } = turn(slot, occupant);
            if let Some(place) = self.places.get_mut(index) {
                *place = stays;
            }
            self.place(arrivals);
        }
    }

    fn visit_order(&self) -> [Slot; N] {
        let mut order = [Slot(0); N];
        for (slot, ordinal) in order.iter_mut().zip(0..=u8::MAX) {
            *slot = Slot(ordinal);
        }
        if self.family.turns == TurnOrder::Descending {
            order.reverse();
        }
        order
    }
}
