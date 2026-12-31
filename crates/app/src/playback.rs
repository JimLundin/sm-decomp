use game::exact::pad;
use game::production::{
    Production,
    boot::{CutEnd, Frame, Player, Poll, Stop, Stopped, Timing},
};
use std::collections::BTreeMap;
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

pub fn play(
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
    run(
        &mut Player::new(game),
        &steps,
        |cut| {
            let line = pads.get(cut).ok_or(Stop::EndOfInput)?;
            movie_word(line).ok_or(Stop::InvalidController)
        },
        present,
    )
    .map_err(stopped)
}

pub fn run(
    player: &mut Player<'_>,
    schedule: &str,
    mut sample: impl FnMut(usize) -> Result<u16, Stop>,
    present: impl FnMut(usize, Frame<'_>),
) -> Result<usize, Stopped> {
    let steps = schedule.strip_suffix('\n').unwrap_or(schedule);
    player.play(
        steps.split('\n').map(timing),
        |cut| pad::decode(sample(cut)?).ok_or(Stop::InvalidController),
        present,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingFault {
    InvalidButton,
    DuplicateButton,
    DuplicateControl,
    MissingButton,
}

pub struct Bindings<Control>(BTreeMap<Control, u16>);

impl Default for Bindings<u16> {
    fn default() -> Self {
        Self(pad::bits().map(|(_, bit)| (bit, bit)).collect())
    }
}

impl<Control: Ord> Bindings<Control> {
    pub fn new(entries: impl IntoIterator<Item = (Control, u16)>) -> Result<Self, BindingFault> {
        let mut bound = Self(BTreeMap::new());
        for (control, bit) in entries {
            bound.bind(control, bit)?;
        }
        if bound.0.len() != pad::bits().len() {
            return Err(BindingFault::MissingButton);
        }
        Ok(bound)
    }

    fn bind(&mut self, control: Control, bit: u16) -> Result<(), BindingFault> {
        if !pad::bits().any(|(_, button)| button == bit) {
            return Err(BindingFault::InvalidButton);
        }
        if self.0.values().any(|&button| button == bit) {
            return Err(BindingFault::DuplicateButton);
        }
        if self.0.insert(control, bit).is_some() {
            return Err(BindingFault::DuplicateControl);
        }
        Ok(())
    }

    fn word(&self, controls: impl IntoIterator<Item = Control>) -> Result<u16, Stop> {
        let mut held = 0;
        for control in controls {
            held |= self.0.get(&control).ok_or(Stop::InvalidController)?;
        }
        Ok(held)
    }

    pub fn sampler<Snapshot: IntoIterator<Item = Control>>(
        &self,
        mut read: impl FnMut(usize) -> Result<Snapshot, Stop>,
    ) -> impl FnMut(usize) -> Result<u16, Stop> {
        move |cut| self.word(read(cut)?)
    }
}

fn stopped(Stopped { held, reason }: Stopped) -> String {
    let cut = held.strict_add(1);
    format!("held through cut {held}, stopped at cut {cut} ({reason:?})")
}

#[cfg(test)]
mod tests;
