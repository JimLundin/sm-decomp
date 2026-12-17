use camera::Camera;

pub(super) fn follow(
    camera: Camera,
    rules: &camera::Rules,
    frame: &camera::Frame<'_>,
) -> Result<Camera, super::Fault> {
    super::super::systems::FrameWork::camera(camera, rules, frame)
        .map_err(|_| super::Fault::CameraTurn)
}

#[cfg(test)]
mod tests;
