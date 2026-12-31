use game::exact::pad;
use game::production::{
    Production,
    boot::{CutEnd, Frame, Player, Poll, Stop, Timing},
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
    present: impl FnMut(usize, Frame<'_>),
) -> Result<usize, String> {
    let inputs = read(movie)?;
    let pads: Vec<_> = inputs.lines().collect();
    let steps = read(schedule)?;
    if steps.is_empty() {
        return Err(format!("{} empty schedule", schedule.display()));
    }
    Player::new(game)
        .play(
            steps.lines().map(timing),
            |cut| {
                let line = pads.get(cut).ok_or(Stop::EndOfInput)?;
                movie_word(line)
                    .and_then(pad::decode)
                    .ok_or(Stop::InvalidController)
            },
            present,
        )
        .map_err(|stop| {
            let held = stop.held;
            let cut = held.strict_add(1);
            format!(
                "held through cut {held}, stopped at cut {cut} ({:?})",
                stop.reason
            )
        })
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
