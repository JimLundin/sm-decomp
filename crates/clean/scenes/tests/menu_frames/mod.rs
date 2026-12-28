use scenes::menu::FrameEnd;
use types::{ControllerButton, Set};

pub(crate) fn frame_end(id: &str, finished: usize, pressed: &[Vec<String>]) -> FrameEnd {
    let frame = |index| buttons(pressed.get(index));
    match finished {
        0 => FrameEnd::NoneFinished,
        1 => FrameEnd::OneFinished(frame(0)),
        2 => FrameEnd::TwoFinished([frame(0), frame(1)]),
        other => panic!("{id}: {other} finished frames"),
    }
}

fn buttons(names: Option<&Vec<String>>) -> Set<ControllerButton> {
    names
        .into_iter()
        .flatten()
        .map(|name| {
            let Some(button) = ControllerButton::from_name(name) else {
                panic!("unknown button {name}");
            };
            button
        })
        .collect()
}
