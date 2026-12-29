use core::ops::ControlFlow;

pub(crate) const OUTPUT_LIMIT: usize = 0x1_0000;

const END: u8 = 0xff;

enum Command {
    DirectCopy,
    ByteFill,
    WordFill,
    SigmaFill,
    DictionaryCopy(CopyBits),
    SlidingCopy(CopyBits),
}

enum CopyBits {
    Preserve,
    Invert,
}

impl CopyBits {
    const fn mask(self) -> u8 {
        match self {
            Self::Preserve => 0,
            Self::Invert => 0xff,
        }
    }
}

impl Command {
    const fn from_code(code: u8) -> Self {
        match code & 7 {
            0 => Self::DirectCopy,
            1 => Self::ByteFill,
            2 => Self::WordFill,
            3 => Self::SigmaFill,
            4 => Self::DictionaryCopy(CopyBits::Preserve),
            5 => Self::DictionaryCopy(CopyBits::Invert),
            6 => Self::SlidingCopy(CopyBits::Preserve),
            7..=u8::MAX => Self::SlidingCopy(CopyBits::Invert),
        }
    }
}

struct Instruction {
    command: Command,
    length: usize,
}

impl Instruction {
    fn read(source: &[u8], input: &mut SourceOffset) -> Result<Option<Self>, DecompressError> {
        let header = input.byte(source)?;
        match header {
            END => Ok(None),
            0xe0..=u8::MAX => {
                let low = input.byte(source)?;
                Ok(Some(Self {
                    command: Command::from_code(header >> 2),
                    length: usize::from(u16::from_be_bytes([header & 3, low])).wrapping_add(1),
                }))
            }
            _ => Ok(Some(Self {
                command: Command::from_code(header >> 5),
                length: usize::from(header & 0x1f).wrapping_add(1),
            })),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DecompressError {
    Truncated {
        consumed: usize,
    },
    UnwrittenReference {
        position: usize,
        source: Option<usize>,
    },
    TooLong,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Decompressed {
    pub bytes: Vec<u8>,
    pub consumed: usize,
}

#[derive(Default)]
struct SourceOffset {
    consumed: usize,
}

impl SourceOffset {
    fn copy_to(
        &mut self,
        source: &[u8],
        length: usize,
        output: &mut Vec<u8>,
    ) -> Result<(), DecompressError> {
        let truncated = DecompressError::Truncated {
            consumed: source.len(),
        };
        let end = self.consumed.checked_add(length).ok_or(truncated)?;
        let copied = source.get(self.consumed..end).ok_or(truncated)?;
        output.extend_from_slice(copied);
        self.consumed = end;
        Ok(())
    }

    fn byte(&mut self, source: &[u8]) -> Result<u8, DecompressError> {
        let byte = source
            .get(self.consumed)
            .copied()
            .ok_or(DecompressError::Truncated {
                consumed: self.consumed,
            })?;
        self.consumed = self.consumed.strict_add(1);
        Ok(byte)
    }
}

pub(crate) fn decompress(source: &[u8]) -> Result<Decompressed, DecompressError> {
    let flow =
        core::iter::repeat(()).try_fold(Decompression::default(), |state, ()| state.step(source));
    match flow {
        ControlFlow::Break(outcome) => outcome,
        ControlFlow::Continue(state) => Ok(state.finished()),
    }
}

#[derive(Default)]
struct Decompression {
    input: SourceOffset,
    output: Vec<u8>,
}

impl Decompression {
    fn step(mut self, source: &[u8]) -> ControlFlow<Result<Decompressed, DecompressError>, Self> {
        match Instruction::read(source, &mut self.input) {
            Ok(Some(instruction)) => self.ran(instruction, source),
            Ok(None) => ControlFlow::Break(Ok(self.finished())),
            Err(fault) => ControlFlow::Break(Err(fault)),
        }
    }

    fn ran(
        mut self,
        instruction: Instruction,
        source: &[u8],
    ) -> ControlFlow<Result<Decompressed, DecompressError>, Self> {
        match run(instruction, source, &mut self.input, &mut self.output) {
            Ok(()) => ControlFlow::Continue(self),
            Err(fault) => ControlFlow::Break(Err(fault)),
        }
    }

    fn finished(self) -> Decompressed {
        Decompressed {
            bytes: self.output,
            consumed: self.input.consumed,
        }
    }
}

fn run(
    Instruction { command, length }: Instruction,
    source: &[u8],
    input: &mut SourceOffset,
    output: &mut Vec<u8>,
) -> Result<(), DecompressError> {
    if output.len().saturating_add(length) > OUTPUT_LIMIT {
        Err(DecompressError::TooLong)
    } else {
        Ok(())
    }?;
    match command {
        Command::DirectCopy => input.copy_to(source, length, output)?,
        Command::ByteFill => {
            let value = input.byte(source)?;
            output.extend(core::iter::repeat_n(value, length));
        }
        Command::WordFill => {
            let pair = [input.byte(source)?, input.byte(source)?];
            output.extend(pair.iter().cycle().take(length));
        }
        Command::SigmaFill => {
            let first = input.byte(source)?;
            output.extend((first..=u8::MAX).chain(0..first).cycle().take(length));
        }
        Command::DictionaryCopy(bits) => {
            let offset = usize::from(u16::from_le_bytes([
                input.byte(source)?,
                input.byte(source)?,
            ]));
            copy(bits, Some(offset), length, output)?;
        }
        Command::SlidingCopy(bits) => {
            let distance = usize::from(input.byte(source)?);
            copy(bits, output.len().checked_sub(distance), length, output)?;
        }
    }
    Ok(())
}

fn copy(
    bits: CopyBits,
    from: Option<usize>,
    length: usize,
    output: &mut Vec<u8>,
) -> Result<(), DecompressError> {
    let mask = bits.mask();
    for step in 0..length {
        let source = from.map(|origin| origin.wrapping_add(step));
        let value = source.and_then(|index| output.get(index)).ok_or(
            DecompressError::UnwrittenReference {
                position: output.len(),
                source,
            },
        )?;
        output.push(value ^ mask);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
