use super::{CGRAM_COLOURS, CgramWord, Oam, VRAM_WORDS, VideoMemory, Vram};
use serde::Serialize;

fn memory_bytes(words: &[u16]) -> canonical::CheckpointBytes {
    #[derive(Serialize)]
    struct Memory<'a> {
        vram: &'a [u16],
        #[serde(with = "serde_big_array::BigArray")]
        cgram: [CgramWord; CGRAM_COLOURS],
        oam: Oam,
    }

    canonical::try_to_bytes(&Memory {
        vram: words,
        cgram: [CgramWord::default(); CGRAM_COLOURS],
        oam: Oam::default(),
    })
    .unwrap()
}

#[test]
fn short_vram_is_rejected() {
    let words = vec![0; VRAM_WORDS - 1];
    let bytes = memory_bytes(&words);
    assert!(matches!(
        canonical::from_bytes::<VideoMemory>(&bytes),
        Err(canonical::DecodeError::Refused)
    ));
    assert!(Vram::try_from(words).is_err());
}

#[test]
fn oversized_vram_is_rejected() {
    let words = vec![0; VRAM_WORDS + 1];
    let bytes = memory_bytes(&words);
    assert!(matches!(
        canonical::from_bytes::<VideoMemory>(&bytes),
        Err(canonical::DecodeError::Refused)
    ));
    assert!(Vram::try_from(words).is_err());
}

#[test]
fn exact_vram_keeps_its_checkpoint_layout() {
    let mut words = vec![0; VRAM_WORDS];
    words[VRAM_WORDS - 1] = 7;
    let bytes = memory_bytes(&words);
    let memory = canonical::from_bytes::<VideoMemory>(&bytes).unwrap();
    assert_eq!(memory.vram.as_slice().last(), Some(&7));
    assert_eq!(canonical::try_to_bytes(&memory).unwrap(), bytes);
    assert_eq!(memory.vram, Vram::try_from(words).unwrap());
}
