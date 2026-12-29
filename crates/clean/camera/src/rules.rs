use core::num::Wrapping;

use types::{Facing, Fixed, PIXEL, Px};

use crate::input::LeadSetting;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leads {
    pub right: Px,
    pub left: Px,
}

impl Leads {
    const fn toward(self, travel: Facing) -> Px {
        match travel {
            Facing::Left => self.left,
            Facing::Right | Facing::Screen => self.right,
        }
    }
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub extra: Fixed,
    pub ahead: Leads,
    pub keep_left: Leads,
    pub keep_right: Leads,
    pub near: Leads,
    pub push: Px,
    pub margin: Px,
}

impl Rules {
    pub(crate) const fn lead(&self, setting: LeadSetting, travel: Facing) -> Px {
        let leads = match setting {
            LeadSetting::Ahead => self.ahead,
            LeadSetting::KeepLeft => self.keep_left,
            LeadSetting::KeepRight => self.keep_right,
            LeadSetting::Near => self.near,
        };
        leads.toward(travel)
    }

    pub const REFERENCE: Self = Self {
        extra: PIXEL,
        ahead: Leads {
            right: Wrapping(96),
            left: Wrapping(160),
        },
        keep_left: Leads {
            right: Wrapping(32),
            left: Wrapping(32),
        },
        keep_right: Leads {
            right: Wrapping(224),
            left: Wrapping(224),
        },
        near: Leads {
            right: Wrapping(64),
            left: Wrapping(80),
        },
        push: Wrapping(2),
        margin: Wrapping(31),
    };
}
