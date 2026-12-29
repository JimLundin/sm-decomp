use super::{Art, RibLook, Video, queue_ribs};
use data::assets::art::Tile;
use std::array::repeat;

#[test]
fn restored_ribs_queue_publishes_two_complete_strips() {
    let art = Art {
        closed: [1, 2].map(|pixel| repeat(Tile(repeat(repeat(pixel))))),
        partly_open: repeat(repeat(Tile::default())),
        wide: repeat(repeat(Tile::default())),
    };
    let mut video = Video::default();
    queue_ribs(&mut video.batch, RibLook::Closed, &art).unwrap();
    let mut restored: Video =
        canonical::from_bytes(&canonical::try_to_bytes(&video).unwrap()).unwrap();
    let strips = [0x7220..0x7240, 0x7320..0x7340];
    for span in strips.clone() {
        assert_eq!(
            restored.memory.vram.as_slice().get(span),
            Some([0; 32].as_slice())
        );
    }

    let serviced = restored.process_vram_writes();
    assert_eq!(
        serviced.iter().map(|write| write.to.0).collect::<Vec<_>>(),
        [0x7220, 0x7320]
    );
    for (span, low_planes) in strips.into_iter().zip([0x00ff, 0xff00]) {
        let mut words = [0; 32];
        let (chunks, _) = words.as_chunks_mut::<16>();
        for tile in chunks {
            tile.first_chunk_mut::<8>()
                .expect("low planes")
                .fill(low_planes);
        }
        assert_eq!(
            restored.memory.vram.as_slice().get(span),
            Some(words.as_slice())
        );
    }
    assert_eq!(restored.batch.vram.len(), 0);
}
