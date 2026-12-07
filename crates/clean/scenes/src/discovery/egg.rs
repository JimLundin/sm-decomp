use crate::discovery::state::Egg;

use crate::discovery::rules::Rules;
use crate::discovery::scene::{ShellPictures, SpriteRef};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EggTurn {
    Unchanged,
    Hatches(u16),
    Opens,
}

pub fn advance(egg: &mut Egg, shell: &ShellPictures, rules: &Rules, samus_x: i32) -> EggTurn {
    match *egg {
        Egg::Waiting if samus_x < rules.approach_x => {
            *egg = Egg::Hatching { age: 0 };
            EggTurn::Hatches(0)
        }
        Egg::Absent | Egg::Waiting | Egg::Spent => EggTurn::Unchanged,
        Egg::Hatching { age } => {
            let age = age.saturating_add(1);
            if shell.hatch.holds(age) {
                *egg = Egg::Hatching { age };
                EggTurn::Hatches(age)
            } else {
                *egg = Egg::Spent;
                EggTurn::Opens
            }
        }
    }
}

#[must_use]
pub fn picture(egg: Egg, shell: &ShellPictures) -> Option<SpriteRef> {
    match egg {
        Egg::Absent => None,
        Egg::Waiting => Some(shell.closed),
        Egg::Hatching { age } => shell.hatch.picture_at(age),
        Egg::Spent => Some(shell.spent),
    }
}
