use game::exact::pad;
use game::production::{
    Production,
    boot::{CutEnd, Frame, Player, Poll, Stop, Stopped, Timing},
};
use std::path::Path;

fn timing(line: &str) -> Option<Timing> {
    let mut fields = line.split_whitespace();
    let work = match fields.next()? {
        "finished" => Some(CutEnd::Finished),
        "unfinished" => Some(CutEnd::Unfinished),
        _ => None,
    }?;
    let poll = match fields.next()? {
        "poll" => Some(Poll::Read),
        "hold" => Some(Poll::Hold),
        _ => None,
    }?;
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

pub(crate) fn play(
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
                pads.get(cut).ok_or(Stop::EndOfInput).and_then(|line| {
                    movie_word(line)
                        .and_then(pad::decode)
                        .ok_or(Stop::InvalidController)
                })
            },
            present,
        )
        .map_err(stopped)
}

fn stopped(Stopped { held, reason }: Stopped) -> String {
    let cut = held.strict_add(1);
    format!("held through cut {held}, stopped at cut {cut} ({reason:?})")
}

#[cfg(test)]
mod tests;
