use game_mode::{RunningTurn, running_frame};

use super::connected::{Content, Fault, Outputs, Rules, State, early_map, inputs};

pub(super) fn run(
    state: &mut State,
    input: &inputs::Inputs,
    content: &Content,
    rules: &Rules,
    map: Option<early_map::Inputs<'_>>,
) -> Result<Outputs, Fault> {
    let mut motion = None;
    let mut shown = None;
    for turn in running_frame(map.is_some()) {
        match turn {
            RunningTurn::Movement => motion = Some(state.move_samus(input, content, rules)?),
            RunningTurn::MiniMap => {
                let motion = motion.as_ref().ok_or(Fault::Movement)?;
                state.play_map(motion, map.ok_or(Fault::HudMap)?)?;
            }
            RunningTurn::Appearance => {
                let motion = motion.as_ref().ok_or(Fault::Movement)?;
                shown = Some(state.play_appearance(motion, input, content, rules)?);
            }
            RunningTurn::Camera => {
                let motion = motion.as_ref().ok_or(Fault::Movement)?;
                state.follow_camera(motion, input, rules)?;
            }
        }
    }
    let motion = motion.ok_or(Fault::Movement)?;
    let shown = shown.ok_or(Fault::Figure)?;
    state.movement = motion.samus;
    Ok(Outputs {
        sounds: shown.sounds,
        contact: shown.contact,
        movement: motion.outcome,
        camera: state.camera,
    })
}
