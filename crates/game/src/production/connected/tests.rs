use super::*;
#[test]
fn pins_keep_complete_inputs_and_playing_figure() {
    use canonical::model::{pin_holds, shape};
    assert_eq!(
        (
            shape::<inputs::Inputs>(),
            pin_holds::<PlayingPin>(),
            pin_holds::<AppearancePin>()
        ),
        (Ok(inputs::InputsPin::SHAPE), Ok(()), Ok(()))
    );
}
