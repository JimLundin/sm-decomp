use super::{Fault, StandingFrame, standing_art, standing_frame};
fn prepare(batch: &mut NmiBatch, frame: StandingFrame, art: &Standing) -> Result<(), Fault> {
    let mut cursor = batch.sprites;
    let mut table = crate::exact::sprites::table::admit(cursor.rules(), &batch.oam).unwrap();
    crate::production::blackout::body::prepare(batch, (&mut table, &mut cursor), frame, art)
}
use crate::state::video::{NmiBatch, Oam, StandingStrips};
use data::assets::samus::body::{Standing, StandingStripId};
use player::appearance::{BodyHalf, ElevatorArt, StandingPoseArt, StandingStepArt, Step};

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
    let art = missing_left_upper(left.step);
    let fresh = NmiBatch::default();
    let mut high = fresh.oam.high;
    high[0] = u8::MAX;
    let mut batch = NmiBatch {
        oam: Oam { high, ..fresh.oam },
        ..fresh
    };
    let before = batch.clone();
    assert_eq!(prepare(&mut batch, left, &art), Err(Fault::StandingPicture));
    assert_eq!(batch, before);
    prepare(&mut batch, right, &art).unwrap();
    assert_ne!(batch.standing_strips, StandingStrips::default());
}

fn missing_left_upper(step_id: Step) -> Standing {
    let base = standing_art();
    let step = base.pictures.left.steps.get(&step_id).cloned().unwrap();
    let mut left_steps = base.pictures.left.steps.clone();
    let _ = left_steps.insert(
        step_id,
        StandingStepArt {
            upper: BodyHalf {
                first_strip: StandingStripId(99),
                ..step.upper
            },
            ..step
        },
    );
    Standing {
        pictures: ElevatorArt {
            left: StandingPoseArt {
                steps: left_steps,
                ..base.pictures.left
            },
            right: base.pictures.right,
        },
        uploads: base.uploads,
    }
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
