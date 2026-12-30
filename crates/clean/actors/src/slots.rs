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
pub struct Turned<T> {
    pub stays: Option<T>,
    pub arrivals: Vec<T>,
}

impl<T> Turned<T> {
    #[must_use]
    pub const fn alone(stays: Option<T>) -> Self {
        Self {
            stays,
            arrivals: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Occupied<'slots, T> {
    pub slot: Slot,
    pub occupant: &'slots T,
}

impl<T> Occupied<'_, T> {
    fn at(index: usize, occupant: &T) -> Option<Occupied<'_, T>> {
        Some(Occupied {
            slot: Slot(u8::try_from(index).ok()?),
            occupant,
        })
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
        if usize::from(ordinal) < N {
            Some(Slot(ordinal))
        } else {
            None
        }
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

    pub fn occupied(&self) -> impl DoubleEndedIterator<Item = Occupied<'_, T>> {
        self.places
            .iter()
            .enumerate()
            .filter_map(|(index, place)| Occupied::at(index, place.as_ref()?))
    }

    pub fn place(&mut self, arrivals: Vec<T>) {
        let free = self.places.iter_mut().filter(|place| place.is_none());
        match self.family.placement {
            Placement::LowestFree => fill(free.collect(), arrivals),
            Placement::HighestFree => fill(free.rev().collect(), arrivals),
        }
    }

    pub fn replace(&mut self, occupants: Vec<T>) {
        self.places.fill_with(Option::default);
        self.place(occupants);
    }

    #[must_use]
    pub fn turn_order(&self) -> Vec<Slot> {
        let scheduled: Vec<Slot> = self.occupied().map(|occupied| occupied.slot).collect();
        match self.family.turns {
            TurnOrder::Ascending => scheduled,
            TurnOrder::Descending => scheduled.into_iter().rev().collect(),
        }
    }

    pub fn take_turns(&mut self, mut turn: impl FnMut(Slot, T) -> Turned<T>) {
        for slot in self.turn_order() {
            self.visit_slot(slot, &mut turn);
        }
    }

    fn visit_slot(&mut self, slot: Slot, turn: &mut impl FnMut(Slot, T) -> Turned<T>) {
        if let Some(occupant) = self.places.get_mut(slot.index()).and_then(Option::take) {
            self.turned(slot, turn(slot, occupant));
        }
    }

    fn turned(&mut self, slot: Slot, Turned { stays, arrivals }: Turned<T>) {
        if let Some(place) = self.places.get_mut(slot.index()) {
            stay(place, stays);
        }
        self.place(arrivals);
    }
}

fn stay<T>(place: &mut Option<T>, stays: Option<T>) {
    if let Some(staying) = stays {
        let _ = place.replace(staying);
    }
}

fn fill<T>(free: Vec<&mut Option<T>>, arrivals: Vec<T>) {
    let mut places = free.into_iter();
    for arrival in arrivals {
        if let Some(place) = places.next() {
            let _ = place.replace(arrival);
        }
    }
}
