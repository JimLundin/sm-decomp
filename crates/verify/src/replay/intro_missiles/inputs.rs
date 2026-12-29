use super::{data_failure, word};
use crate::replay::{played::platform::is_finished, readers::CutTape, result::Outcome, weapons};
use game::production::{
    Production, ProductionOutputs,
    intro_missile_scope::{Input, Presentation, Turn},
    played::intro_missiles::Content,
    weapons::QuietBeamWorld,
};
use import::rom::{Lorom, RomAddress};
use oracle_record::FrameRecord;
use scenes::{cut::CutEnd, intro::state::FightVisibility};

const DRAW_GATE: usize = 0x1a57;
const BEAT: usize = 0x1a51;
const DEMO_FIRST: u16 = 0x8694;
const DEMO_ENTRIES: u16 = 17;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Buttons {
    held: u16,
    fresh: u16,
}

impl Buttons {
    const RELEASED: Self = Self { held: 0, fresh: 0 };
}

struct DemoEntry {
    first: Buttons,
    duration: usize,
}

pub(crate) struct Demo(Vec<Buttons>);

const fn demo_address(entry: u16) -> RomAddress {
    RomAddress::new(0x91, DEMO_FIRST.wrapping_add(entry.wrapping_mul(6)))
}

fn held_controls(
    DemoEntry { first, duration }: DemoEntry,
) -> std::iter::Chain<std::iter::Once<Buttons>, std::iter::RepeatN<Buttons>> {
    std::iter::once(first).chain(std::iter::repeat_n(
        Buttons { fresh: 0, ..first },
        duration.saturating_sub(1),
    ))
}

impl Demo {
    pub(crate) fn load(rom: Lorom<'_>) -> Result<Self, Outcome> {
        let entries = (0..DEMO_ENTRIES)
            .map(|entry| demo_entry(rom, demo_address(entry)))
            .collect::<Result<Vec<DemoEntry>, Outcome>>()?;
        Ok(Self(entries.into_iter().flat_map(held_controls).collect()))
    }

    fn at(&self, beat: usize) -> Buttons {
        self.0.get(beat).copied().unwrap_or(Buttons::RELEASED)
    }
}

fn demo_entry(rom: Lorom<'_>, address: RomAddress) -> Result<DemoEntry, Outcome> {
    let bytes = rom
        .read(address, 6)
        .map_err(|_| data_failure(None, "demo controls ROM"))?;
    let (&[duration, buttons, presses], _) = bytes.as_chunks::<2>() else {
        return Err(data_failure(None, "demo control entry"));
    };
    let frames = usize::from(u16::from_le_bytes(duration));
    if (1..=256).contains(&frames) {
        Ok(DemoEntry {
            first: Buttons {
                held: u16::from_le_bytes(buttons),
                fresh: u16::from_le_bytes(presses),
            },
            duration: frames,
        })
    } else {
        Err(data_failure(None, "demo control hold"))
    }
}

pub(crate) fn visibility(frame: &FrameRecord) -> Result<FightVisibility, Outcome> {
    Ok(match word(frame, DRAW_GATE)? {
        0 => FightVisibility::Hidden,
        _ => FightVisibility::InFront,
    })
}

pub(crate) fn check_demo_origin(frame: &FrameRecord) -> Result<(), Outcome> {
    if visibility(frame)? == FightVisibility::Hidden
        || word(frame, 0x0a88)? != 0x8000
        || word(frame, 0x0a7e)? != DEMO_FIRST
        || word(frame, 0x0a7c)? != 1
        || word(frame, 0x0ccc)? != 0
        || word(frame, 0x0cce)? != 0
    {
        Err(data_failure(
            Some(frame.index),
            "missile battle demo origin",
        ))
    } else {
        Ok(())
    }
}

enum PriorWork {
    Runs,
    Waits,
}

struct Opportunity {
    work: PriorWork,
    drawing: Presentation,
}

fn opportunity(previous: &FrameRecord, frame: &FrameRecord) -> Result<Opportunity, Outcome> {
    let work = if visibility(previous)? == FightVisibility::InFront
        && word(previous, BEAT)? != word(frame, BEAT)?
    {
        PriorWork::Runs
    } else {
        PriorWork::Waits
    };
    let ending = if is_finished(frame) {
        CutEnd::Finished
    } else {
        CutEnd::Unfinished
    };
    let drawing = match (&work, ending, visibility(frame)?) {
        (PriorWork::Runs, CutEnd::Finished, FightVisibility::InFront) => {
            Presentation::DrawAndPublish(view(frame)?)
        }
        (PriorWork::Runs, CutEnd::Unfinished, FightVisibility::InFront) => {
            Presentation::Prepare(view(frame)?)
        }
        (PriorWork::Runs, CutEnd::Finished, FightVisibility::Hidden) => Presentation::Hidden,
        (PriorWork::Waits, CutEnd::Finished, _) => {
            if is_finished(previous) {
                Presentation::Hold
            } else {
                Presentation::Publish
            }
        }
        _ => Presentation::Hold,
    };
    Ok(Opportunity { work, drawing })
}

#[derive(Clone, Copy)]
enum ShotPermission {
    Fire,
    Held,
}

#[derive(Clone, Copy)]
enum Target {
    Enduring,
    Inactive,
}

#[derive(Clone)]
struct Work {
    update: projectiles::UpdateInput,
    eligible: ShotPermission,
    target: Target,
}

struct Cut {
    work: Option<Work>,
    drawing: Presentation,
}

pub(crate) struct Inputs {
    demo: Demo,
    elapsed: usize,
    grid: QuietBeamWorld,
    tape: CutTape<Cut>,
}

impl Inputs {
    pub(crate) const fn new(demo: Demo, grid: QuietBeamWorld, first: u64) -> Self {
        Self {
            demo,
            elapsed: 0,
            grid,
            tape: CutTape::new(first, Vec::new()),
        }
    }

    pub(crate) fn read(
        &mut self,
        prior: Option<&FrameRecord>,
        frame: &FrameRecord,
        content: &Content,
    ) -> Result<(), Outcome> {
        let cut = match prior {
            None => Cut {
                work: None,
                drawing: Presentation::Hold,
            },
            Some(previous) => {
                let Opportunity {
                    work: prior_work,
                    drawing,
                } = opportunity(previous, frame)?;
                let work = match prior_work {
                    PriorWork::Runs => Some(self.read_work(previous, frame, content)?),
                    PriorWork::Waits => None,
                };
                Cut { work, drawing }
            }
        };
        self.tape.push(cut);
        Ok(())
    }

    fn read_work(
        &mut self,
        prior: &FrameRecord,
        frame: &FrameRecord,
        content: &Content,
    ) -> Result<Work, Outcome> {
        let buttons = self.demo.at(self.elapsed);
        self.elapsed = self.elapsed.saturating_add(1);
        let recorded = Buttons {
            held: word(frame, 0x0a84)?,
            fresh: word(frame, 0x0a86)?,
        };
        if buttons == recorded {
            work(prior, buttons, content)
        } else {
            Err(data_failure(Some(frame.index), "authored missile controls"))
        }
    }

    pub(crate) fn advance(
        &self,
        production: &mut Production,
        cut: u64,
    ) -> Result<ProductionOutputs, Outcome> {
        let input = self.tape.at(cut)?;
        let contact = |candidates: &[projectiles::MissileCandidate]| {
            let work = input.work.as_ref()?;
            let &shot = candidates.first()?;
            match work.target {
                Target::Enduring => enduring_contact(shot),
                Target::Inactive => None,
            }
        };
        let turn = input.work.as_ref().map(|work| Turn {
            update: &work.update,
            release: match work.eligible {
                ShotPermission::Fire => projectiles::MissileRelease::Allowed,
                ShotPermission::Held => projectiles::MissileRelease::Held,
            },
            world: &self.grid,
            contact: &contact,
        });
        production
            .advance(
                Input {
                    turn,
                    presentation: input.drawing,
                }
                .into(),
            )
            .map_err(|fault| crate::replay::production_failure(cut, fault))
    }
}

fn work(prior: &FrameRecord, buttons: Buttons, content: &Content) -> Result<Work, Outcome> {
    let CannonReading { update, eligible } = cannon(prior, buttons, content)?;
    let target = if word(prior, 0x1b3d)? == 0xb786 {
        Target::Enduring
    } else {
        Target::Inactive
    };
    Ok(Work {
        update,
        eligible,
        target,
    })
}

#[derive(Clone, Copy)]
struct CannonWords {
    binding: u16,
    pending: u16,
    movement: u8,
}

fn cannon_input(
    prior: &FrameRecord,
    Buttons { held, fresh }: Buttons,
    content: &Content,
    CannonWords {
        binding,
        pending,
        movement,
    }: CannonWords,
) -> Result<projectiles::CannonInput, Outcome> {
    let at = |address| word(prior, address);
    Ok(projectiles::CannonInput {
        shoot: if held & binding != 0 {
            projectiles::ShootButton::Held
        } else {
            projectiles::ShootButton::Up
        },
        new_press: press(fresh, binding),
        previous_new_press: press(at(0x0e00)?, binding),
        muzzle: muzzle(prior, content, at(0x0a1c)?)?,
        previous_muzzle: muzzle(prior, content, at(0x0a24)?)?.aim,
        muzzle_motion: match movement {
            1 => projectiles::MuzzleMotion::Moving,
            _ => projectiles::MuzzleMotion::Stationary,
        },
        pending_aim: if pending == 0 {
            None
        } else {
            Some(weapons::heading(pending & 255)?)
        },
        centre: projectiles::SamusCentre(types::Pair {
            x: at(0x0af6)?,
            y: at(0x0afa)?,
        }),
    })
}

const fn press(fresh: u16, binding: u16) -> projectiles::ShootPress {
    if fresh & binding == 0 {
        projectiles::ShootPress::None
    } else {
        projectiles::ShootPress::New
    }
}

fn muzzle(
    prior: &FrameRecord,
    content: &Content,
    raw: u16,
) -> Result<projectiles::Muzzle, Outcome> {
    let pose = data::assets::samus::map::MAP
        .iter()
        .find(|entry| entry.id == data::pose::PoseId(raw))
        .ok_or_else(|| data_failure(Some(prior.index), "cinematic cannon pose"))?;
    content
        .muzzle_for(pose.key)
        .map_err(|_| data_failure(Some(prior.index), "cinematic muzzle content"))
}

fn distance(prior: &FrameRecord, address: usize) -> Result<projectiles::MovementDistance, Outcome> {
    Ok(projectiles::MovementDistance {
        whole: word(prior, address)?,
        fraction: projectiles::PixelFraction(word(prior, address.saturating_add(2))?),
    })
}

fn inheritance(prior: &FrameRecord) -> Result<projectiles::Inheritance, Outcome> {
    Ok(projectiles::Inheritance {
        left: distance(prior, 0x0daa)?,
        right: distance(prior, 0x0dae)?,
        up: distance(prior, 0x0db2)?,
        down: distance(prior, 0x0db6)?,
        camera_vertical_fraction: projectiles::PixelFraction(word(prior, 0x0da8)?),
    })
}

fn view(record: &FrameRecord) -> Result<projectiles::ScreenOrigin, Outcome> {
    Ok(projectiles::ScreenOrigin(types::Pair {
        x: word(record, 0x0911)?,
        y: word(record, 0x0915)?,
    }))
}

struct CannonReading {
    update: projectiles::UpdateInput,
    eligible: ShotPermission,
}

fn cannon(
    prior: &FrameRecord,
    Buttons { held, fresh }: Buttons,
    content: &Content,
) -> Result<CannonReading, Outcome> {
    let at = |address| word(prior, address);
    let mode = match at(0x0a42)? {
        0xe6c9 => Ok(types::weapons::UpdateMode::CannonAndShots),
        0xe713 => Ok(types::weapons::UpdateMode::ShotsOnly),
        _ => Err(data_failure(Some(prior.index), "cinematic cannon mode")),
    }?;
    let binding = at(0x09b2)?;
    let pending = at(0x0b5e)?;
    let [movement, _] = at(0x0a1f)?.to_le_bytes();
    let words = CannonWords {
        binding,
        pending,
        movement,
    };
    let update = projectiles::UpdateInput {
        mode,
        clock: match at(0x0a78)? {
            0 => projectiles::CannonClock::Running,
            _ => projectiles::CannonClock::Stopped,
        },
        cannon: cannon_input(prior, Buttons { held, fresh }, content, words)?,
        inheritance: inheritance(prior)?,
        camera: view(prior)?,
        room: projectiles::RoomScreens(types::Pair {
            x: at(0x07a9)?,
            y: at(0x07ab)?,
        }),
    };
    let eligible = if movement == 0 {
        ShotPermission::Fire
    } else {
        ShotPermission::Held
    };
    Ok(CannonReading { update, eligible })
}

const fn enduring_contact(shot: projectiles::MissileCandidate) -> Option<projectiles::ShotSlot> {
    if shot.whole_x.cast_signed() < 84 {
        Some(shot.slot)
    } else {
        None
    }
}
