use player::controls::ControllerSample;
use serde::Deserialize;
use types::ControllerButton;
use types::save_files::{Binding, Control, ControlBindings, default_controls};

#[derive(Deserialize)]
struct Controls {
    id: String,
    held: Vec<ControllerButton>,
    pressed: Vec<ControllerButton>,
    #[serde(default)]
    bindings: Vec<(Control, Binding)>,
}

#[derive(Deserialize)]
struct Movement {
    bound_actions: Vec<Controls>,
}

#[derive(Deserialize)]
struct Items {
    bound_items: Vec<Controls>,
}

fn sample(cases: Vec<Controls>, id: &str) -> Result<(ControllerSample, ControlBindings), String> {
    let mut selected = cases.into_iter().filter(|case| case.id == id);
    let case = selected.next().ok_or_else(|| format!("missing {id}"))?;
    assert!(selected.next().is_none(), "duplicated {id}");
    let mut bindings = default_controls();
    for (control, binding) in case.bindings {
        bindings[control] = binding;
    }
    let input = ControllerSample {
        held: case.held.into_iter().collect(),
        pressed: case.pressed.into_iter().collect(),
    };
    Ok((input, bindings))
}

#[test]
fn movement_and_items_share_the_controller_sample() -> Result<(), String> {
    const SAMUS_MOVEMENT_TEXT: &str =
        include_str!("../../../scenarios/vectors/samus-movement.toml");
    const INTERFACE_HUD_TEXT: &str = include_str!("../../../scenarios/vectors/interface-hud.toml");
    let movement: Movement = toml::from_str(SAMUS_MOVEMENT_TEXT).unwrap();
    let hud: Items = toml::from_str(INTERFACE_HUD_TEXT).unwrap();
    let actions = sample(movement.bound_actions, "C-bound-shared")?;
    let items = sample(hud.bound_items, "C-bound-items-shared")?;
    assert_eq!(items, actions);
    Ok(())
}
