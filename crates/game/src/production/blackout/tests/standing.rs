use super::{Fault, standing_art, standing_frame};
use crate::production::blackout::body::prepare;
use crate::state::video::{NmiBatch, StandingStrips};

#[test]
fn a_missing_upload_refuses_the_whole_picture_before_queuing_it() {
    let right = standing_frame();
    let mut left = right;
    left.pose.facing = types::Facing::Left;
    let mut art = standing_art();
    let missing = art.pictures.left.steps.get_mut(&left.step).unwrap();
    missing.upper.first_strip.words = 2;
    let mut batch = NmiBatch::default();
    batch.oam.high[0] = u8::MAX;
    let before = batch.clone();
    assert_eq!(prepare(&mut batch, left, &art), Err(Fault::StandingPicture));
    assert_eq!(batch, before);
    prepare(&mut batch, right, &art).unwrap();
    assert_ne!(batch.standing_strips, StandingStrips::default());
}
