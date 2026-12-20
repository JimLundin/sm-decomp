use std::{iter, mem};

use enum_map::EnumMap;
use player::pose::Action;
use sound::{CueId, EffectOffer};
use types::supplies::{Ammo, Reserve, ReserveMode, Selectable, Stock, Supplies};
use types::{Look, WholeEnergy};

use crate::events::HudEvent;
use crate::grid::Place;
use crate::inputs::{ClickContext, FrameCount, FrameInputs};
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

const fn allows_click(context: ClickContext) -> bool {
    match context {
        ClickContext::Action(Action::Spinning | Action::WallJumping)
        | ClickContext::Grapple
        | ClickContext::TimeStopped => false,
        ClickContext::Unrestricted
        | ClickContext::Action(
            Action::AgainstWall
            | Action::Crouching
            | Action::Falling
            | Action::Jumping
            | Action::Landing(_)
            | Action::Leaping
            | Action::Moonwalking
            | Action::Morphing
            | Action::Recoiling
            | Action::Rolling
            | Action::Running
            | Action::StandingUp
            | Action::Still
            | Action::TakingOff
            | Action::Turning(_)
            | Action::Unmorphing,
        ) => true,
    }
}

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
        if highlight_moved && allows_click(inputs.click_context) {
            Some(HudEvent::Click(EffectOffer::usual(CueId::ItemSwitchClick)))
        } else {
            None
        }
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
        let tank_tiles = iter::repeat_n(full_tank, full).chain(iter::repeat(empty_tank));
        for (&place, tile) in TANKS.iter().take(tanks).zip(tank_tiles) {
            self.grid.set(place, tile);
        }
    }

    fn ammo_counts(&mut self, pictures: &HudPictures, ammunition: &EnumMap<Ammo, Stock>) {
        for (ammo, stock) in ammunition.iter().filter(|(_, stock)| stock.capacity != 0) {
            match mem::replace(&mut self.shown.ammo[ammo], stock.count) {
                shown if shown == stock.count => (),
                _changed => self.draw_number(pictures, ammo_digits(ammo), stock.count),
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
        let shows_blank_picture = matches!(
            self.grid.get(top_left),
            Some(tile) if tile.look.picture == pictures.blank
        );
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
        let icons = [(selected, HIGHLIGHTED), (self.shown.highlighted, PLAIN)];
        for (item, colours) in icons
            .into_iter()
            .filter_map(|(icon, colours)| Some((icon?, colours)))
        {
            self.colour_icon(pictures, item, colours);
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
            match self.grid.get(place) {
                Some(tile) if tile != blank_cell => self.grid.set(place, tile.in_colours(colours)),
                Some(_) | None => (),
            }
        }
    }
}
