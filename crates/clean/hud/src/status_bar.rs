use std::mem;

use enum_map::EnumMap;
use player::pose::Action;
use sound::{CueId, EffectOffer};
use types::WholeEnergy;
use types::supplies::{Ammo, Reserve, ReserveMode, Selectable, Stock, Supplies};

use crate::events::HudEvent;
use crate::grid::Place;
use crate::inputs::{ClickContext, FrameCount, FrameInputs};
use crate::layout::{
    ENERGY_DIGITS, NumberCell, PictureCell, RESERVE_SIGN, TANKS, ammo_digits, icon_top_left, laid,
};
use crate::pictures::{HudPictures, rows};
use crate::rules::Rules;
use crate::state::HudState;
use crate::tile::{
    ColourSet, DIGIT_COLOURS, EMPTY_TANK_COLOURS, FULL_TANK_COLOURS, HIGHLIGHTED, PLAIN, SIGN_DIM,
    SIGN_LIT, Tile,
};

const ENERGY_PER_TANK: u16 = 100;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SwitchClick {
    Sounds,
    Muted,
}

const fn switch_click(context: ClickContext) -> SwitchClick {
    match context {
        ClickContext::Action(Action::Spinning | Action::WallJumping)
        | ClickContext::Grapple
        | ClickContext::TimeStopped => SwitchClick::Muted,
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
        ) => SwitchClick::Sounds,
    }
}

impl HudState {
    pub(crate) fn draw_status_bar(
        &mut self,
        rules: &Rules,
        pictures: &HudPictures,
        inputs: &FrameInputs,
    ) -> Option<HudEvent> {
        self.energy_gauge(pictures, inputs.energy, &inputs.supplies);
        self.ammo_counts(pictures, &inputs.supplies.ammunition);
        self.reserve_sign(pictures, inputs.supplies.reserve);
        if let Some(item) = inputs.collected {
            self.icon_appears(pictures, item);
        }
        let highlight_moved = self.highlight(pictures);
        self.one_shot_flash(rules, pictures, inputs.frame);
        if highlight_moved && switch_click(inputs.click_context) == SwitchClick::Sounds {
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
        if mem::replace(&mut self.shown.energy, now) != now {
            self.draw_energy(pictures, now, supplies);
        }
    }

    fn draw_energy(&mut self, pictures: &HudPictures, now: u16, supplies: &Supplies) {
        self.draw_number(pictures, &ENERGY_DIGITS, now);
        let full_tank = Tile::new(pictures.full_tank, FULL_TANK_COLOURS);
        let empty_tank = Tile::new(pictures.empty_tank, EMPTY_TANK_COLOURS);
        let tanks = usize::from(supplies.energy_capacity.get() / ENERGY_PER_TANK);
        let full = usize::from(now / ENERGY_PER_TANK);
        let mut places = TANKS.iter().take(tanks);
        for &place in places.by_ref().take(full) {
            self.grid.set(place, full_tank);
        }
        for &place in places {
            self.grid.set(place, empty_tank);
        }
    }

    fn ammo_counts(&mut self, pictures: &HudPictures, ammunition: &EnumMap<Ammo, Stock>) {
        for (ammo, stock) in ammunition.iter().filter(|(_, stock)| stock.capacity != 0) {
            self.ammo_count(pictures, ammo, stock.count);
        }
    }

    fn ammo_count(&mut self, pictures: &HudPictures, ammo: Ammo, count: u16) {
        let shown = mem::replace(&mut self.shown.ammo[ammo], count);
        if shown != count {
            self.draw_number(pictures, ammo_digits(ammo), count);
        }
    }

    fn draw_number(&mut self, pictures: &HudPictures, layout: &[NumberCell], value: u16) {
        let cells = layout
            .iter()
            .filter_map(|cell| cell.picture(value, &pictures.digits))
            .collect();
        self.write(cells, DIGIT_COLOURS);
    }

    fn reserve_sign(&mut self, pictures: &HudPictures, reserve: Reserve) {
        let colours = if reserve.energy == WholeEnergy::ZERO {
            SIGN_DIM
        } else {
            SIGN_LIT
        };
        if reserve.mode == ReserveMode::Automatic {
            self.write(laid(RESERVE_SIGN, rows(&pictures.reserve_sign)), colours);
        }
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

    fn write(&mut self, cells: Vec<PictureCell>, colours: ColourSet) {
        for PictureCell { place, look } in cells {
            self.grid.set(place, Tile::new(look, colours));
        }
    }

    fn highlight(&mut self, pictures: &HudPictures) -> bool {
        let previous = self.shown.highlighted;
        self.move_highlight(pictures);
        previous != self.shown.highlighted
    }

    fn move_highlight(&mut self, pictures: &HudPictures) {
        let selected = self.selection.item();
        if selected != self.shown.highlighted {
            self.swap_highlight(pictures, selected);
        }
    }

    fn swap_highlight(&mut self, pictures: &HudPictures, selected: Option<Selectable>) {
        if let Some(item) = selected {
            self.colour_icon(pictures, item, HIGHLIGHTED);
        }
        if let Some(item) = self.shown.highlighted {
            self.colour_icon(pictures, item, PLAIN);
        }
        self.shown.highlighted = selected;
    }

    fn one_shot_flash(&mut self, rules: &Rules, pictures: &HudPictures, frame: FrameCount) {
        let colours = if rules.one_shot_flash.is_first_half(frame) {
            PLAIN
        } else {
            HIGHLIGHTED
        };
        if let Some(item) = self.selection.one_shot() {
            self.colour_icon(pictures, item, colours);
        }
    }

    fn colour_icon(&mut self, pictures: &HudPictures, item: Selectable, colours: ColourSet) {
        let blank_cell = pictures.blank_cell();
        for PictureCell { place, .. } in laid(icon_top_left(item), pictures.icons.of(item)) {
            self.recolour(place, blank_cell, colours);
        }
    }

    fn recolour(&mut self, place: Place, blank_cell: Tile, colours: ColourSet) {
        if let Some(tile) = self.grid.get(place).filter(|&tile| tile != blank_cell) {
            self.grid.set(place, tile.in_colours(colours));
        }
    }
}
