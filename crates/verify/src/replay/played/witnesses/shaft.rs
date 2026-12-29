use super::super::rows::RowLocation;
use super::RowWindow;
use game::state::video::OAM_SPRITES;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Shaft {
    pub(crate) entry: RowWindow,
    pub(crate) background: Background,
    hall: RowWindow,
    pub(crate) elevator: RowWindow,
    following_vent: Vent,
    pub(crate) prepared_prefix: u8,
    pub(crate) locked_prefix: u8,
    sound: Vec<Sound>,
    pub(crate) return_fade: Fade,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Background {
    pub(crate) effects_from: u64,
    pub(crate) effects_transferred: u64,
    pub(crate) tiles_from: u64,
    pub(crate) interrupted_shadow: Vec<u64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Vent {
    cut: u64,
    slot: u8,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sound {
    window: RowWindow,
    cue: sound::CueId,
    acknowledged: Vec<[u64; 2]>,
}

impl Sound {
    pub(crate) fn reply(&self, cut: u64) -> sound::Request {
        if self
            .acknowledged
            .iter()
            .any(|&[first, last]| (first..=last).contains(&cut))
        {
            sound::Request::Cue(self.cue)
        } else {
            sound::Request::Absent
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fade {
    pub(crate) window: RowWindow,
    pub(crate) timer_draw: u64,
    pub(crate) first_palette: u64,
    pub(crate) interrupted: usize,
    pub(crate) prepared: usize,
}

impl Background {
    fn is_valid_for(&self, entry: &RowWindow) -> bool {
        let transfer = self.effects_from..self.tiles_from;
        entry.is_covering(&entry.row, self.effects_from, self.tiles_from)
            && transfer.contains(&self.effects_transferred)
            && self
                .interrupted_shadow
                .iter()
                .all(|cut| transfer.contains(cut))
            && self
                .interrupted_shadow
                .windows(2)
                .all(|pair| matches!(pair, [a, b] if a < b))
    }
}

impl Fade {
    fn is_valid(&self) -> bool {
        self.window.is_valid()
            && self.window.first > 0
            && self
                .window
                .is_covering(&self.window.row, self.timer_draw, self.first_palette)
            && self.timer_draw < self.first_palette
            && self.interrupted > 0
            && self.prepared > 0
    }
}

impl Shaft {
    fn can_use_sound(&self, trace: &Sound) -> bool {
        let w = &trace.window;
        if trace.cue == sound::CueId::ShaftExplosion {
            self.hall.is_covering(&w.row, w.first, w.last)
                || self.elevator.is_covering(&w.row, w.first, w.last)
        } else {
            trace.cue == sound::CueId::BackgroundSilence
                && !self.hall.is_overlapping(w)
                && !self.elevator.is_overlapping(w)
        }
    }

    pub(crate) fn is_valid(&self) -> bool {
        self.entry.is_valid()
            && self.background.is_valid_for(&self.entry)
            && self.hall.is_valid()
            && self.elevator.is_valid()
            && !self.hall.is_overlapping(&self.elevator)
            && self.elevator.is_covering(
                &self.elevator.row,
                self.following_vent.cut,
                self.following_vent.cut,
            )
            && usize::from(self.following_vent.slot) < OAM_SPRITES
            && [self.prepared_prefix, self.locked_prefix]
                .into_iter()
                .all(|len| len > 0 && usize::from(len) <= OAM_SPRITES)
            && !self.sound.is_empty()
            && self
                .sound
                .iter()
                .enumerate()
                .all(|(index, trace)| self.is_valid_trace(index, trace))
            && self.return_fade.is_valid()
    }

    fn is_valid_trace(&self, index: usize, trace: &Sound) -> bool {
        let w = &trace.window;
        w.is_valid()
            && self.can_use_sound(trace)
            && self
                .sound
                .iter()
                .take(index)
                .all(|prior| !prior.window.is_overlapping(w))
            && trace
                .acknowledged
                .iter()
                .all(|&[first, last]| w.is_covering(&w.row, first, last))
            && trace
                .acknowledged
                .windows(2)
                .all(|pair| matches!(pair, [[_, last], [next, _]] if last < next))
    }

    pub(crate) fn actors(&self, place: RowLocation<&str>) -> bool {
        self.hall.contains(place) || self.elevator.contains(place)
    }

    pub(crate) fn following_vent(&self, place: RowLocation<&str>) -> Option<usize> {
        if self.elevator.contains(place) && self.following_vent.cut == place.local_cut {
            Some(usize::from(self.following_vent.slot))
        } else {
            None
        }
    }

    pub(crate) fn sound(&self, place: RowLocation<&str>) -> Option<&Sound> {
        self.sound.iter().find(|s| s.window.contains(place))
    }
}
