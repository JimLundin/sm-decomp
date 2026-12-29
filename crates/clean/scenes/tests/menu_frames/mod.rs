use scenes::menu::FrameEnd;
use types::{ControllerButton, Set};

pub(crate) fn frame_end(id: &str, finished: usize, pressed: &[Vec<String>]) -> FrameEnd {
    let frame = |index| buttons(pressed.get(index));
    let found = match finished {
        0 => Some(FrameEnd::NoneFinished),
        1 => Some(FrameEnd::OneFinished(frame(0))),
        2 => Some(FrameEnd::TwoFinished([frame(0), frame(1)])),
        _ => None,
    };
    assert_ne!(found, None, "{id}: {finished} finished frames");
    found.expect("finished frames")
}

fn buttons(names: Option<&Vec<String>>) -> Set<ControllerButton> {
    names
        .into_iter()
        .flatten()
        .map(String::as_str)
        .map(button)
        .collect()
}

fn button(name: &str) -> ControllerButton {
    let found = ControllerButton::from_name(name);
    assert_ne!(found, None, "unknown button {name}");
    found.expect("unknown button")
}
