use super::{CGRAM_COLOURS, CgramWord, Oam, VRAM_WORDS, VideoMemory, Vram};
use serde::Serialize;

#[derive(Serialize)]
struct Memory {
    vram: Vec<u16>,
    #[serde(with = "serde_big_array::BigArray")]
    cgram: [CgramWord; CGRAM_COLOURS],
    oam: Oam,
}

impl Memory {
    fn with_words(vram: Vec<u16>) -> Self {
        Self {
            vram,
            cgram: [CgramWord::default(); CGRAM_COLOURS],
            oam: Oam::default(),
        }
    }

    fn bytes(&self) -> canonical::CheckpointBytes {
        canonical::try_to_bytes(self).unwrap()
    }
}

#[test]
fn short_vram_is_rejected() {
    let source = vec![0; VRAM_WORDS - 1];
    let input = Memory::with_words(source);
    let bytes = input.bytes();
    let words = input.vram;
    assert!(matches!(
        canonical::from_bytes::<VideoMemory>(&bytes),
        Err(canonical::DecodeError::Refused)
    ));
    assert!(Vram::try_from(words).is_err());
}

#[test]
fn oversized_vram_is_rejected() {
    let source = vec![0; VRAM_WORDS + 1];
    let input = Memory::with_words(source);
    let bytes = input.bytes();
    let words = input.vram;
    assert!(matches!(
        canonical::from_bytes::<VideoMemory>(&bytes),
        Err(canonical::DecodeError::Refused)
    ));
    assert!(Vram::try_from(words).is_err());
}

#[test]
fn exact_vram_keeps_its_checkpoint_layout() {
    let source = std::iter::repeat_n(0, VRAM_WORDS - 1).chain([7]).collect();
    let input = Memory::with_words(source);
    let bytes = input.bytes();
    let words = input.vram;
    let memory = canonical::from_bytes::<VideoMemory>(&bytes).unwrap();
    assert_eq!(memory.vram.as_slice().last(), Some(&7));
    assert_eq!(canonical::try_to_bytes(&memory).unwrap(), bytes);
    assert_eq!(memory.vram, Vram::try_from(words).unwrap());
}
