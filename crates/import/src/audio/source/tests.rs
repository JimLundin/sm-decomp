use super::{Resources, SampleSource, TimbreId, Upload, resource_fault};
use crate::audio::tests::{UploadBlock, blocks};
use sha2::{Digest, Sha256};

#[test]
fn resource_lookup_observes_area_overrides_and_refuses_missing_or_noise_samples() {
    let sample: [u8; 9] = [3, 0, 0, 0, 0, 0, 0, 0, 0];
    let common_image = blocks(&[
        UploadBlock {
            destination: 0x6c00,
            payload: Vec::from([0, 0x80, 0, 0, 1, 0]),
        },
        UploadBlock {
            destination: 0x6d00,
            payload: Vec::from([0, 0x6e, 0, 0x6e]),
        },
        UploadBlock {
            destination: 0x6e00,
            payload: sample.to_vec(),
        },
    ]);
    let common = Upload::parse(&common_image).unwrap();
    let empty = Upload::parse(&[0; 4]).unwrap();
    let mut resources = Resources::new(&common, &empty);
    assert_eq!(resources.instrument(0), Ok(TimbreId(0)));
    assert_eq!(resources.instrument(0), Ok(TimbreId(0)));
    assert_eq!(resources.instrument(1), Err(resource_fault()));
    assert_eq!(resources.instruments.len(), 1);
    assert_eq!(
        resources.samples,
        [SampleSource {
            frames: 16,
            loop_from: Some(0),
            source_sha256: Sha256::digest(sample).into()
        }]
    );

    assert_refused_instrument(&common, &[0x80, 0, 0, 0, 1, 0], 0x6c00);
    assert_refused_instrument(&common, &[9, 0x6e, 9, 0x6e], 0x6d00);
    assert_refused_instrument(&common, &[0, 0x6e, 1, 0x6e], 0x6d00);
}

fn assert_refused_instrument(common: &Upload, payload: &[u8], destination: u16) {
    let area_image = blocks(&[UploadBlock {
        destination,
        payload: payload.to_vec(),
    }]);
    let area = Upload::parse(&area_image).unwrap();
    let mut resources = Resources::new(common, &area);
    assert_eq!(resources.instrument(0), Err(resource_fault()));
}
