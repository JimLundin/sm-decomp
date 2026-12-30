use serde_big_array::Array;
use types::Pair;

pub type Place = Pair<i32>;

pub(crate) const fn at(x: i32, y: i32) -> Place {
    Pair { x, y }
}

pub(crate) const fn plus(place: Place, by: Place) -> Place {
    at(place.x.saturating_add(by.x), place.y.saturating_add(by.y))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Grid<T, const COLUMNS: usize, const ROWS: usize> {
    rows: Array<Array<T, COLUMNS>, ROWS>,
}

impl<T: Copy, const COLUMNS: usize, const ROWS: usize> Grid<T, COLUMNS, ROWS> {
    #[must_use]
    pub const fn filled(value: T) -> Self {
        let row = Array([value; COLUMNS]);
        Self {
            rows: Array([row; ROWS]),
        }
    }

    #[must_use]
    pub fn get(&self, place: Place) -> Option<T> {
        let Pair { x, y } = grid_position(place)?;
        self.rows.get(y)?.get(x).copied()
    }

    pub fn set(&mut self, place: Place, value: T) {
        let destination =
            grid_position(place).and_then(|Pair { x, y }| self.rows.get_mut(y)?.get_mut(x));
        if let Some(cell) = destination {
            *cell = value;
        }
    }
}

impl<const COLUMNS: usize, const ROWS: usize> Grid<types::Membership, COLUMNS, ROWS> {
    #[must_use]
    pub fn has_place(&self, place: Place) -> bool {
        self.get(place) == Some(types::Membership::Present)
    }

    pub fn insert(&mut self, place: Place) {
        self.set(place, types::Membership::Present);
    }
}

impl<const COLUMNS: usize, const ROWS: usize> Extend<Place>
    for Grid<types::Membership, COLUMNS, ROWS>
{
    fn extend<I: IntoIterator<Item = Place>>(&mut self, places: I) {
        for place in places {
            self.insert(place);
        }
    }
}

impl<const COLUMNS: usize, const ROWS: usize> FromIterator<Place>
    for Grid<types::Membership, COLUMNS, ROWS>
{
    fn from_iter<I: IntoIterator<Item = Place>>(places: I) -> Self {
        let mut grid = Self::default();
        grid.extend(places);
        grid
    }
}

impl<T: Copy + Default, const COLUMNS: usize, const ROWS: usize> Default
    for Grid<T, COLUMNS, ROWS>
{
    fn default() -> Self {
        Self::filled(T::default())
    }
}

fn grid_position(place: Place) -> Option<Pair<usize>> {
    Some(Pair {
        x: usize::try_from(place.x).ok()?,
        y: usize::try_from(place.y).ok()?,
    })
}
