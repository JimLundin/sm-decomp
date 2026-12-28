use crate::clip;
use crate::discovery::state::Egg;

use crate::discovery::rules::Rules;
use crate::discovery::scene::{ShellPictures, SpriteRef};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EggTurn {
    Unchanged,
    Hatches(u16),
    Opens,
}

pub(crate) fn advance(
    egg: &mut Egg,
    shell: &ShellPictures,
    rules: &Rules,
    samus_x: i32,
) -> EggTurn {
    match *egg {
        Egg::Waiting if samus_x < rules.approach_x => {
            let next = clip::begun(&shell.hatch).map(|show| Egg::Hatching { age: 0, show });
            publish_hatch(egg, next)
        }
        Egg::Absent | Egg::Waiting | Egg::Spent => EggTurn::Unchanged,
        Egg::Hatching { age, show } => {
            let next = clip::stepped(show, &shell.hatch).map(|next| Egg::Hatching {
                age: age.saturating_add(1),
                show: next,
            });
            publish_hatch(egg, next)
        }
    }
}

fn publish_hatch(egg: &mut Egg, hatched: Option<Egg>) -> EggTurn {
    let was_saturated = matches!(egg, Egg::Hatching { age: u16::MAX, .. });
    let next = hatched.unwrap_or(Egg::Spent);
    *egg = next;
    match next {
        Egg::Hatching { .. } if was_saturated => EggTurn::Unchanged,
        Egg::Hatching { age, .. } => EggTurn::Hatches(age),
        Egg::Absent | Egg::Waiting | Egg::Spent => EggTurn::Opens,
    }
}

#[must_use]
pub(crate) fn picture(egg: Egg, shell: &ShellPictures) -> Option<SpriteRef> {
    match egg {
        Egg::Absent => None,
        Egg::Waiting => Some(shell.closed),
        Egg::Hatching { show, .. } => shell.hatch.showing(show).copied(),
        Egg::Spent => Some(shell.spent),
    }
}
