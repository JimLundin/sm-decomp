use game::exact::pad;
use game::production::{
    Production,
    boot::{CutEnd, Frame, Player, Poll, Timing},
};
use std::path::Path;

fn timing(line: &str) -> Option<Timing> {
    let mut fields = line.split_whitespace();
    let work = match fields.next()? {
        "finished" => CutEnd::Finished,
        "unfinished" => CutEnd::Unfinished,
        _ => return None,
    };
    let poll = match fields.next()? {
        "poll" => Poll::Read,
        "hold" => Poll::Hold,
        _ => return None,
    };
    if fields.next().is_none() {
        Some(Timing { work, poll })
    } else {
        None
    }
}

fn movie_word(line: &str) -> Option<u16> {
    let word = line.trim();
    if word.len() == 4 && word.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        u16::from_str_radix(word, 16).ok()
    } else {
        None
    }
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{} {error}", path.display()))
}

pub(super) fn play(
    game: &mut Production,
    movie: &Path,
    schedule: &Path,
    mut present: impl FnMut(usize, Frame<'_>),
) -> Result<usize, String> {
    let inputs = read(movie)?;
    let pads = inputs
        .lines()
        .enumerate()
        .map(|(frame, line)| {
            movie_word(line)
                .and_then(pad::decode)
                .ok_or_else(|| format!("{} invalid controller at frame {frame}", movie.display()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let steps = read(schedule)?;
    let mut player = Player::new(game);
    let mut held = 0;
    for (index, line) in steps.lines().enumerate() {
        let cut = index.strict_add(1);
        let request = timing(line)
            .ok_or_else(|| format!("{} invalid timing at cut {cut}", schedule.display()))?;
        let frame = player
            .step(request, || pads.get(cut).copied())
            .map_err(|stop| format!("held through cut {held}, stopped at cut {cut} ({stop:?})"))?;
        present(cut, frame);
        held = cut;
    }
    if held == 0 {
        Err(format!("{} empty schedule", schedule.display()))
    } else {
        Ok(held)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finishing_work_and_reading_input_are_independent() {
        assert_eq!(
            timing("finished hold"),
            Some(Timing {
                work: CutEnd::Finished,
                poll: Poll::Hold
            })
        );
        assert_eq!(
            timing("unfinished poll"),
            Some(Timing {
                work: CutEnd::Unfinished,
                poll: Poll::Read
            })
        );
        for invalid in [
            "",
            "finished",
            "maybe poll",
            "finished wait",
            "finished poll extra",
        ] {
            assert_eq!(timing(invalid), None);
        }
    }

    #[test]
    fn movie_frames_have_one_four_digit_word_each() {
        assert_eq!(movie_word("00a0"), Some(160));
        for invalid in ["", "+000", "00000", "000", "000g", "0000 0000"] {
            assert_eq!(movie_word(invalid), None);
        }
    }
}
