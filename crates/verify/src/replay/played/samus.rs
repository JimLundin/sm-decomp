use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::replay::{appearance, movement, ordinary};
use crate::source::WramWord;
use player::movement::{Phase, Push, Samus, Vertical};
use player::pose::Action;
use types::{PushFrames, ZERO};

const SOLID_CONTACT: WramWord = WramWord {
    name: "SAMUS_SOLID_CONTACT",
    offset: 0x0DD0,
};

pub(crate) fn seed(wram: &[u8], content: &appearance::Content) -> Result<player::State, Outcome> {
    let appearance::OwnedAppearance { appearance, figure } = appearance::owner(wram, content)?;
    Ok(player::State {
        movement: movement::seed(wram)?,
        last_draw_jump: last_draw(wram)?,
        drawn_controls: player::controls::DrawnControls {
            sample: last_draw_pad(wram)?,
        },
        travelled: player::movement::TravelledDistances {
            travels: crate::decode::directional_travel(wram)
                .map_err(|_| crate::replay::data_failure(None, "seed travel observation"))?,
        },
        appearance,
        figure,
    })
}

fn last_draw(wram: &[u8]) -> Result<player::movement::JumpButton, Outcome> {
    let field = |name, offset| super::word(wram, crate::source::WramWord { name, offset });
    let buttons = field("Samus previous draw pad", 0x0dfe)?;
    let bound = field("jump binding", 0x09b4)?;
    Ok(if buttons & bound == 0 {
        player::movement::JumpButton::Up
    } else {
        player::movement::JumpButton::Held
    })
}

pub(crate) fn last_draw_pad(wram: &[u8]) -> Result<player::controls::ControllerSample, Outcome> {
    Ok(super::platform::Controller {
        held: super::word(
            wram,
            WramWord {
                name: "Samus previous draw pad",
                offset: 0x0dfe,
            },
        )?,
        pressed: super::word(
            wram,
            WramWord {
                name: "Samus previous draw new pad",
                offset: 0x0e00,
            },
        )?,
    }
    .pad())
}

pub(crate) fn with_physical_controls(
    inputs: &game::production::played::Inputs,
    wram: &[u8],
    controller: super::platform::Controller,
    cut: Option<u64>,
) -> Result<game::production::played::Inputs, Outcome> {
    use game::production::played::{Inputs, frame::PhysicalControls};
    let bindings = enum_map::EnumMap::try_from_fn(|control| draw_binding(wram, control))?;
    let sample = controller.pad();
    let actions = sample
        .movement_actions(&bindings)
        .map_err(|_| crate::replay::data_failure(cut, "scoped movement binding"))?;
    Ok(Inputs {
        held: actions.held,
        pressed: actions.pressed,
        physical: Some(PhysicalControls { sample, bindings }),
        ..inputs.clone()
    })
}

fn draw_binding(
    wram: &[u8],
    control: types::save_files::Control,
) -> Result<types::save_files::Binding, Outcome> {
    use types::save_files::{Binding, Control, OpaqueValue};
    let offset = match control {
        Control::Shoot => 0x09b2,
        Control::Jump => 0x09b4,
        Control::Run => 0x09b6,
        Control::ItemCancel => 0x09b8,
        Control::ItemSelect => 0x09ba,
        Control::AimDown => 0x09bc,
        Control::AimUp => 0x09be,
    };
    let word = super::word(
        wram,
        WramWord {
            name: "Samus control binding",
            offset,
        },
    )?;
    Ok(
        match game::exact::pad::bits().find(|&(_, bit)| bit == word) {
            Some((button, _)) => Binding::Button(button),
            None => Binding::Unrecognized(OpaqueValue::Word(word)),
        },
    )
}

fn draw_pad_observations(
    sample: player::controls::ControllerSample,
) -> Result<[Observation; 2], Outcome> {
    Ok([
        Observation::encoded("movement.drawn-controls.held", &sample.held)?,
        Observation::encoded("movement.drawn-controls.pressed", &sample.pressed)?,
    ])
}

fn last_draw_observation(jump: player::movement::JumpButton) -> Result<Observation, Outcome> {
    Observation::encoded("movement.last-draw-jump", &jump)
}

pub(crate) fn expected(
    previous: &[u8],
    wram: &[u8],
    content: &appearance::Content,
) -> Result<Vec<Observation>, Outcome> {
    let seeded = movement::observed_state(wram)?;
    let vertical = observed_vertical(previous, wram, &seeded)?;
    let mut fields = parts(&seeded, vertical)?;
    fields.push(last_draw_observation(last_draw(wram)?)?);
    fields.extend(draw_pad_observations(last_draw_pad(wram)?)?);
    fields.extend(movement::expected(wram, &movement::POSITION)?);
    let drawn = appearance::animation_owner(wram, content)?;
    fields.extend(appearance::initial(drawn.animation, content)?);
    fields.push(appearance::hurt_observation(appearance::hurt_count(wram)?));
    fields.push(appearance::drawn_energy_observation(
        appearance::drawn_energy(wram)?,
    ));
    fields.push(ordinary::playing_observation(drawn.figure)?);
    Ok(fields)
}

fn observed_vertical(previous: &[u8], wram: &[u8], seeded: &Samus) -> Result<Vertical, Outcome> {
    let vertical = seeded.vertical;
    if seeded.getaway == player::movement::Getaway::Idle
        && movement::getaway(previous)? == player::movement::Getaway::Idle
        && seeded.vertical.speed == ZERO
        && matches!(
            (
                seeded.pose.action,
                seeded.knockback.push,
                seeded.vertical.phase
            ),
            (Action::Recoiling, None, Phase::GroundFalling)
                | (Action::Leaping, Some(Push::Down), Phase::Moonfall)
        )
    {
        let before = movement::observed_state(previous)?;

        let run = if super::word(wram, SOLID_CONTACT)? != 0 {
            RunAfterPush::Stopped
        } else {
            RunAfterPush::Unstopped
        };
        Ok(Vertical {
            phase: phase_after_push(&before, seeded, run),
            ..vertical
        })
    } else {
        Ok(vertical)
    }
}

pub(crate) fn actual(
    state: &player::State,
    content: &appearance::Content,
) -> Result<Vec<Observation>, Outcome> {
    let samus = &state.movement;
    let mut fields = parts(samus, samus.vertical)?;
    fields.push(last_draw_observation(state.last_draw_jump)?);
    fields.extend(draw_pad_observations(state.drawn_controls.sample)?);
    let types::Pair {
        x: core::num::Wrapping(x),
        y: core::num::Wrapping(y),
    } = samus.position;
    fields.extend([
        Observation::quantity("movement.position.x", i64::from(x)),
        Observation::quantity("movement.position.y", i64::from(y)),
    ]);
    fields.extend(appearance::actual(&state.appearance, content)?);
    fields.push(appearance::hurt_observation(state.appearance.hurt_count));
    fields.push(appearance::drawn_energy_observation(
        state.appearance.drawn_energy,
    ));
    fields.push(ordinary::playing_observation(state.figure)?);
    Ok(fields)
}

fn parts(samus: &Samus, vertical: Vertical) -> Result<Vec<Observation>, Outcome> {
    let observed_vertical = match samus.getaway.downward_speed() {
        Some(speed) => Vertical {
            speed,
            phase: Phase::Falling,
            bounces: vertical.bounces,
        },
        None => vertical,
    };
    Ok(Vec::from([
        Observation::encoded("movement.pose", &samus.pose)?,
        run(&samus.run)?,
        Observation::encoded("movement.vertical", &observed_vertical)?,
        Observation::encoded("movement.seat", &samus.seat)?,
        Observation::encoded(
            "movement.choices",
            &ordinary::Choices::observed(samus.choices),
        )?,
        Observation::encoded("movement.jump-held", &samus.jump_held)?,
        knockback(samus.knockback)?,
        Observation::encoded("movement.position", &samus.position)?,
    ]))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RunAfterPush {
    Stopped,
    Unstopped,
}

fn phase_after_push(before: &Samus, after: &Samus, run: RunAfterPush) -> Phase {
    let phase = after.vertical.phase;
    if before.pose.action == Action::Recoiling && after.vertical.speed == ZERO {
        recoil_phase(before, after, run)
    } else {
        phase
    }
}

fn recoil_phase(before: &Samus, after: &Samus, run: RunAfterPush) -> Phase {
    let phase = after.vertical.phase;
    match (after.pose.action, after.knockback.push, phase) {
        (Action::Recoiling, None, Phase::GroundFalling)
            if before.knockback.time_left == PushFrames::NONE
                && before.vertical.phase == Phase::Rising
                && (before.knockback.push == Some(Push::Up)
                    || before.knockback.push == Some(Push::Down)
                        && run == RunAfterPush::Unstopped) =>
        {
            Phase::Falling
        }
        (Action::Leaping, Some(Push::Down), Phase::Moonfall)
            if before.knockback.push == Some(Push::Down)
                && ((before.vertical.phase == Phase::Ground && before.vertical.speed == ZERO)
                    || (run == RunAfterPush::Stopped && after.run.speed == ZERO)) =>
        {
            Phase::Ground
        }
        _ => phase,
    }
}

fn knockback(knockback: player::movement::Knockback) -> Result<Observation, Outcome> {
    let player::movement::Knockback {
        time_left,
        side,
        push,
    } = knockback;
    Observation::encoded(
        "movement.knockback",
        &KnockbackSeen {
            time_left,
            push_side: push.map(|_| side),
            push,
        },
    )
}

#[derive(serde::Serialize)]
struct KnockbackSeen {
    time_left: PushFrames,
    push_side: Option<types::Side>,
    push: Option<Push>,
}

fn run(run: &player::movement::Run) -> Result<Observation, Outcome> {
    let next_way = if run.carry == player::movement::Carry::CarriesOn {
        Some(run.way)
    } else {
        None
    };
    Observation::encoded(
        "movement.run",
        &RunSeen {
            speed: run.speed,
            next_way,
            carry: run.carry,
            dash: run.dash,
            dashing: run.dashing,
        },
    )
}

#[derive(serde::Serialize)]
struct RunSeen {
    speed: types::Fixed,
    next_way: Option<types::Side>,
    carry: player::movement::Carry,
    dash: types::Fixed,
    dashing: player::movement::Dashing,
}

#[cfg(test)]
mod tests;
