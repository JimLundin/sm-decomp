use std::{iter, mem};

use enum_map::EnumMap;
use types::supplies::{Ammo, Reserve, ReserveMode, Selectable, Stock, Supplies};
use types::{Look, WholeEnergy};

use crate::events::HudEvent;
use crate::grid::Place;
use crate::inputs::{FrameCount, FrameInputs};
use crate::layout::{ENERGY_DIGITS, RESERVE_SIGN, TANKS, ammo_digits, icon_top_left, laid};
use crate::pictures::{HudPictures, rows};
use crate::rules::Rules;
use crate::state::HudState;
use crate::tile::{
    ColourSet, DIGIT_COLOURS, EMPTY_TANK_COLOURS, FULL_TANK_COLOURS, HIGHLIGHTED, PLAIN, SIGN_DIM,
    SIGN_LIT, Tile,
};

const ENERGY_PER_TANK: u16 = 100;
const DECIMAL: u16 = 10;

impl HudState {
    pub(crate) fn draw_status_bar(
        &mut self,
        rules: &Rules,
        pictures: &HudPictures,
        inputs: &FrameInputs,
    ) -> Option<HudEvent> {
        // Spec: SwitchClick.
        self.energy_gauge(pictures, inputs.energy, &inputs.supplies);
        self.ammo_counts(pictures, &inputs.supplies.ammunition);
        self.reserve_sign(pictures, inputs.supplies.reserve);
        if let Some(item) = inputs.collected {
            self.icon_appears(pictures, item);
        }
        let highlight_moved = self.highlight(pictures);
        self.one_shot_flash(rules, pictures, inputs.frame);
        (highlight_moved && inputs.muted_by.is_none()).then_some(HudEvent::Click)
    }

    pub(crate) fn energy_gauge(
        &mut self,
        pictures: &HudPictures,
        energy: WholeEnergy,
        supplies: &Supplies,
    ) {
        let now = energy.get();
        if mem::replace(&mut self.shown.energy, now) == now {
            return;
        }
        self.draw_number(pictures, &ENERGY_DIGITS, now);
        let full_tank = Tile::new(pictures.full_tank, FULL_TANK_COLOURS);
        let empty_tank = Tile::new(pictures.empty_tank, EMPTY_TANK_COLOURS);
        let tanks = usize::from(supplies.energy_capacity.get() / ENERGY_PER_TANK);
        let full = usize::from(now / ENERGY_PER_TANK);
        for (tank, &place) in TANKS.iter().enumerate().take(tanks) {
            self.grid
                .set(place, if tank < full { full_tank } else { empty_tank });
        }
    }

    fn ammo_counts(&mut self, pictures: &HudPictures, ammunition: &EnumMap<Ammo, Stock>) {
        for (ammo, stock) in ammunition {
            if stock.capacity != 0
                && mem::replace(&mut self.shown.ammo[ammo], stock.count) != stock.count
            {
                self.draw_number(pictures, ammo_digits(ammo), stock.count);
            }
        }
    }

    fn draw_number(&mut self, pictures: &HudPictures, places: &[Place], value: u16) {
        let digits = iter::successors(Some(value), |rest| Some(rest / DECIMAL))
            .map(|rest| usize::from(rest % DECIMAL));
        let cells = places
            .iter()
            .rev()
            .zip(digits)
            .filter_map(|(&place, digit)| Some((place, *pictures.digits.get(digit)?)));
        self.write(cells, DIGIT_COLOURS);
    }

    fn reserve_sign(&mut self, pictures: &HudPictures, reserve: Reserve) {
        if reserve.mode != ReserveMode::Automatic {
            return;
        }
        let colours = if reserve.energy == WholeEnergy::ZERO {
            SIGN_DIM
        } else {
            SIGN_LIT
        };
        self.write(laid(RESERVE_SIGN, rows(&pictures.reserve_sign)), colours);
    }

    fn icon_appears(&mut self, pictures: &HudPictures, item: Selectable) {
        let top_left = icon_top_left(item);
        let shows_blank_picture = self
            .grid
            .get(top_left)
            .is_some_and(|tile| tile.look.picture == pictures.blank);
        if shows_blank_picture {
            self.write(laid(top_left, pictures.icons.of(item)), PLAIN);
        }
    }

    fn write(&mut self, cells: impl IntoIterator<Item = (Place, Look)>, colours: ColourSet) {
        for (place, look) in cells {
            self.grid.set(place, Tile::new(look, colours));
        }
    }

    fn highlight(&mut self, pictures: &HudPictures) -> bool {
        let selected = self.selection.item();
        if selected == self.shown.highlighted {
            return false;
        }
        for (icon, colours) in [(selected, HIGHLIGHTED), (self.shown.highlighted, PLAIN)] {
            if let Some(item) = icon {
                self.colour_icon(pictures, item, colours);
            }
        }
        self.shown.highlighted = selected;
        true
    }

    fn one_shot_flash(&mut self, rules: &Rules, pictures: &HudPictures, frame: FrameCount) {
        let Some(item) = self.selection.one_shot() else {
            return;
        };
        let shown_plain = rules.one_shot_flash.first_half(frame);
        let colours = if shown_plain { PLAIN } else { HIGHLIGHTED };
        self.colour_icon(pictures, item, colours);
    }

    fn colour_icon(&mut self, pictures: &HudPictures, item: Selectable, colours: ColourSet) {
        let blank_cell = pictures.blank_cell();
        for (place, _) in laid(icon_top_left(item), pictures.icons.of(item)) {
            if let Some(tile) = self.grid.get(place).filter(|&tile| tile != blank_cell) {
                self.grid.set(place, tile.in_colours(colours));
            }
        }
    }
}
