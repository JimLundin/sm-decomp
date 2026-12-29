#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    LowestFree,
    HighestFree,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnOrder {
    Ascending,
    Descending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Family {
    pub placement: Placement,
    pub turns: TurnOrder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slot(u8);

impl Slot {
    pub const FIRST: Self = Self(0);

    #[must_use]
    pub const fn ordinal(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turned<T, A> {
    pub stays: Option<T>,
    pub arrivals: A,
}

impl<T> Turned<T, [T; 0]> {
    #[must_use]
    pub const fn alone(stays: Option<T>) -> Self {
        Self {
            stays,
            arrivals: [],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slots<T, const N: usize> {
    family: Family,
    places: [Option<T>; N],
}

impl<T, const N: usize> Slots<T, N> {
    const CAPACITY: () = assert!(
        N >= 1 && N < 1 << u8::BITS,
        "every slot of a pool has an unsigned 8-bit ordinal"
    );

    #[must_use]
    pub fn new(family: Family) -> Self {
        Self::restored(family, core::array::from_fn(|_| None))
    }

    #[must_use]
    pub const fn restored(family: Family, places: [Option<T>; N]) -> Self {
        let () = Self::CAPACITY;
        Self { family, places }
    }

    #[must_use]
    pub fn slot(ordinal: u8) -> Option<Slot> {
        let () = Self::CAPACITY;
        Self::slots().nth(usize::from(ordinal))
    }

    #[must_use]
    pub const fn places(&self) -> &[Option<T>; N] {
        &self.places
    }

    #[must_use]
    pub fn get(&self, slot: Slot) -> Option<&T> {
        self.places.get(slot.index())?.as_ref()
    }

    pub fn get_mut(&mut self, slot: Slot) -> Option<&mut T> {
        self.places.get_mut(slot.index())?.as_mut()
    }

    #[must_use]
    pub fn free(&self) -> usize {
        self.places.iter().filter(|place| place.is_none()).count()
    }

    pub fn occupied(&self) -> impl DoubleEndedIterator<Item = (Slot, &T)> {
        Self::slots().filter_map(|slot| Some((slot, self.get(slot)?)))
    }

    pub fn place(&mut self, arrivals: impl IntoIterator<Item = T>) {
        let free = self.places.iter_mut().filter(|place| place.is_none());
        match self.family.placement {
            Placement::LowestFree => fill(free, arrivals),
            Placement::HighestFree => fill(free.rev(), arrivals),
        }
    }

    pub fn replace(&mut self, occupants: impl IntoIterator<Item = T>) {
        self.places.fill_with(Option::default);
        self.place(occupants);
    }

    pub fn take_turns<A: IntoIterator<Item = T>>(
        &mut self,
        mut turn: impl FnMut(Slot, T) -> Turned<T, A>,
    ) {
        let scheduled: [Option<Slot>; N] = {
            let mut occupied = self.occupied().map(|(slot, _)| slot);
            core::array::from_fn(|_| occupied.next())
        };
        let order = self.family.turns;
        let mut visits = scheduled.into_iter().flatten();
        while let Some(slot) = match order {
            TurnOrder::Ascending => visits.next(),
            TurnOrder::Descending => visits.next_back(),
        } {
            self.visit_slot(slot, &mut turn);
        }
    }

    fn visit_slot<A: IntoIterator<Item = T>>(
        &mut self,
        slot: Slot,
        turn: &mut impl FnMut(Slot, T) -> Turned<T, A>,
    ) {
        if let Some(occupant) = self.places.get_mut(slot.index()).and_then(Option::take) {
            let Turned { stays, arrivals } = turn(slot, occupant);
            self.keep(slot, stays);
            self.place(arrivals);
        }
    }

    fn keep(&mut self, slot: Slot, stays: Option<T>) {
        if let Some(place) = self.places.get_mut(slot.index()) {
            stay(place, stays);
        }
    }

    fn slots() -> impl DoubleEndedIterator<Item = Slot> + ExactSizeIterator {
        (0..=u8::MAX).take(N).map(Slot)
    }
}

fn stay<T>(place: &mut Option<T>, stays: Option<T>) {
    if let Some(staying) = stays {
        let _ = place.replace(staying);
    }
}

fn fill<'p, T: 'p>(
    free: impl Iterator<Item = &'p mut Option<T>>,
    arrivals: impl IntoIterator<Item = T>,
) {
    let mut pending = arrivals.into_iter();
    for place in free {
        let Some(arrival) = pending.next() else {
            break;
        };
        let _ = place.replace(arrival);
    }
}
