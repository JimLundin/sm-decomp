use super::*;
use crate::audio::tests::{UploadBlock, blocks};

#[test]
fn resource_lookup_observes_area_overrides_and_refuses_missing_or_noise_samples() {
    let sample: [u8; 9] = [3, 0, 0, 0, 0, 0, 0, 0, 0];
    let common_image = blocks(&[
        UploadBlock {
            destination: 0x6c00,
            payload: &[0, 0x80, 0, 0, 1, 0],
        },
        UploadBlock {
            destination: 0x6d00,
            payload: &[0, 0x6e, 0, 0x6e],
        },
        UploadBlock {
            destination: 0x6e00,
            payload: &sample,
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

    let noise_image = blocks(&[UploadBlock {
        destination: 0x6c00,
        payload: &[0x80, 0, 0, 0, 1, 0],
    }]);
    let noise = Upload::parse(&noise_image).unwrap();
    let mut noise_resources = Resources::new(&common, &noise);
    assert_eq!(noise_resources.instrument(0), Err(resource_fault()));

    let unavailable_image = blocks(&[UploadBlock {
        destination: 0x6d00,
        payload: &[9, 0x6e, 9, 0x6e],
    }]);
    let unavailable = Upload::parse(&unavailable_image).unwrap();
    let mut missing = Resources::new(&common, &unavailable);
    assert_eq!(missing.instrument(0), Err(resource_fault()));

    let split_loop_image = blocks(&[UploadBlock {
        destination: 0x6d00,
        payload: &[0, 0x6e, 1, 0x6e],
    }]);
    let split_loop = Upload::parse(&split_loop_image).unwrap();
    let mut split = Resources::new(&common, &split_loop);
    assert_eq!(split.instrument(0), Err(resource_fault()));
}
