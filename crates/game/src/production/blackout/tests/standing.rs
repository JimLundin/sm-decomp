use super::{Fault, StandingFrame, standing_art, standing_frame};
use crate::production::blackout::body::prepare;
use crate::state::video::{NmiBatch, StandingStrips};
use data::assets::samus::body::StandingStripId;

#[test]
fn a_missing_upload_refuses_the_whole_picture_before_queuing_it() {
    let right = standing_frame();
    let pose = right.pose;
    let left = StandingFrame {
        pose: player::pose::Pose {
            facing: types::Facing::Left,
            ..pose
        },
        ..right
    };
    let mut art = standing_art();
    let missing = art.pictures.left.steps.get_mut(&left.step).unwrap();
    missing.upper.first_strip = StandingStripId(99);
    let mut batch = NmiBatch::default();
    batch.oam.high[0] = u8::MAX;
    let before = batch.clone();
    assert_eq!(prepare(&mut batch, left, &art), Err(Fault::StandingPicture));
    assert_eq!(batch, before);
    prepare(&mut batch, right, &art).unwrap();
    assert_ne!(batch.standing_strips, StandingStrips::default());
}

#[test]
fn a_missing_pending_strip_refuses_publication_before_writing_either_half() {
    let mut video = crate::state::video::Video::default();
    let mut art = standing_art();
    prepare(&mut video.batch, standing_frame(), &art).unwrap();
    let last = video.batch.standing_strips.lower_second.unwrap();
    let before = video.clone();
    let _ = art.uploads.remove(&last);
    assert_eq!(
        video.publish_standing_strips(Some(&art)),
        Err(Fault::StandingPicture)
    );
    assert_eq!(video, before);
}
