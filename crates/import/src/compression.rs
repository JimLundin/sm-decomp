pub(crate) const OUTPUT_LIMIT: usize = 0x1_0000;

const END: u8 = 0xff;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    DirectCopy,
    ByteFill,
    WordFill,
    SigmaFill,
    DictionaryCopy,
    InvertedDictionaryCopy,
    SlidingCopy,
    InvertedSlidingCopy,
}

impl Command {
    const fn from_code(code: u8) -> Self {
        match code & 7 {
            0 => Self::DirectCopy,
            1 => Self::ByteFill,
            2 => Self::WordFill,
            3 => Self::SigmaFill,
            4 => Self::DictionaryCopy,
            5 => Self::InvertedDictionaryCopy,
            6 => Self::SlidingCopy,
            7..=u8::MAX => Self::InvertedSlidingCopy,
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

struct Source<'a> {
    bytes: core::slice::Iter<'a, u8>,
    length: usize,
}

impl Source<'_> {
    fn consumed(&self) -> usize {
        self.length.wrapping_sub(self.bytes.len())
    }

    fn copy_to(&mut self, length: usize, output: &mut Vec<u8>) -> Result<(), DecompressError> {
        let (copied, rest) =
            self.bytes
                .as_slice()
                .split_at_checked(length)
                .ok_or(DecompressError::Truncated {
                    consumed: self.length,
                })?;
        output.extend_from_slice(copied);
        self.bytes = rest.iter();
        Ok(())
    }

    fn byte(&mut self) -> Result<u8, DecompressError> {
        let consumed = self.consumed();
        self.bytes
            .next()
            .copied()
            .ok_or(DecompressError::Truncated { consumed })
    }
}

pub(crate) fn decompress(source: &[u8]) -> Result<Decompressed, DecompressError> {
    let mut input = Source {
        bytes: source.iter(),
        length: source.len(),
    };
    let mut output = Vec::new();
    loop {
        let header = input.byte()?;
        if header == END {
            return Ok(Decompressed {
                bytes: output,
                consumed: input.consumed(),
            });
        }
        let (command, length) = if header >> 5 == 7 {
            let low = input.byte()?;
            (
                Command::from_code(header >> 2),
                usize::from(u16::from_be_bytes([header & 3, low])).wrapping_add(1),
            )
        } else {
            (
                Command::from_code(header >> 5),
                usize::from(header & 0x1f).wrapping_add(1),
            )
        };
        if output.len().saturating_add(length) > OUTPUT_LIMIT {
            return Err(DecompressError::TooLong);
        }
        run(command, length, &mut input, &mut output)?;
    }
}

fn run(
    command: Command,
    length: usize,
    input: &mut Source<'_>,
    output: &mut Vec<u8>,
) -> Result<(), DecompressError> {
    match command {
        Command::DirectCopy => input.copy_to(length, output)?,
        Command::ByteFill => {
            let value = input.byte()?;
            output.extend(core::iter::repeat_n(value, length));
        }
        Command::WordFill => {
            let pair = [input.byte()?, input.byte()?];
            output.extend(pair.iter().cycle().take(length));
        }
        Command::SigmaFill => {
            let first = input.byte()?;
            output.extend(
                core::iter::successors(Some(first), |value| Some(value.wrapping_add(1)))
                    .take(length),
            );
        }
        Command::DictionaryCopy | Command::InvertedDictionaryCopy => {
            let offset = usize::from(u16::from_le_bytes([input.byte()?, input.byte()?]));
            copy(command, Some(offset), length, output)?;
        }
        Command::SlidingCopy | Command::InvertedSlidingCopy => {
            let distance = usize::from(input.byte()?);
            copy(command, output.len().checked_sub(distance), length, output)?;
        }
    }
    Ok(())
}

fn copy(
    command: Command,
    from: Option<usize>,
    length: usize,
    output: &mut Vec<u8>,
) -> Result<(), DecompressError> {
    let mask = match command {
        Command::InvertedDictionaryCopy | Command::InvertedSlidingCopy => 0xff,
        Command::DirectCopy
        | Command::ByteFill
        | Command::WordFill
        | Command::SigmaFill
        | Command::DictionaryCopy
        | Command::SlidingCopy => 0,
    };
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
