use super::{Fault, standing_art, standing_frame, standing_uploads};
use crate::production::blackout::body::prepare;
use crate::state::video::{NmiBatch, StandingStrips};
use data::assets::samus::body::StandingStripId;

#[test]
fn a_missing_upload_refuses_the_whole_picture_before_queuing_it() {
    let right = standing_frame();
    let mut left = right;
    left.pose.facing = types::Facing::Left;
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
fn standing_strips_require_the_complete_source_span_before_publication() {
    let mut video = crate::state::video::Video::default();
    let mut standing = standing_uploads();
    prepare(&mut video.batch, standing_frame(), &standing.art).unwrap();
    let last = video.batch.standing_strips.lower_second.unwrap();
    let before = video.clone();
    let mut truncated = standing.clone();
    truncated.observed_source.get_mut(&last).unwrap().words = 15;
    standing.observed_source.remove(&last);
    for incomplete in [truncated, standing] {
        assert_eq!(
            video.publish_standing_strips(Some(&incomplete)),
            Err(Fault::StandingPicture)
        );
        assert_eq!(video, before);
    }
}
