use super::{Observation, enemy_upload_progress};

#[test]
fn enemy_upload_progress_counts_complete_transfers() {
    for (words, transfers) in [
        (0, 0),
        (0x3ff, 0),
        (0x400, 1),
        (0x401, 1),
        (0x13ff, 4),
        (0x1400, 5),
        (0x1401, 5),
        (0x8000, 32),
    ] {
        assert_eq!(
            enemy_upload_progress(words, 20).unwrap(),
            Observation::quantity("room-video.enemy-art-upload-progress", transfers)
        );
    }
}
