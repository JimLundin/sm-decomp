use crate::production::played::station::ActorFault;
use crate::production::played::tests::{content, rules};
use crate::production::played::{Content, Fault};
use actors::bosses::ridley::CeresRidley;
use actors::bosses::ridley::phase::{Attack, FlightPhase, RidleyPhase};
use actors::bosses::ridley::waking::RemainingTurns;
use actors::bosses::ridley::waking::{Fades, RidleyContent};
use actors::population::contact::SamusTarget;
use actors::population::run_ridley;
use core::num::{NonZeroU16, Wrapping};
use render::Colour;
use render::Palettes;
use types::{Hit, Pair, PushFrames, Px, Side};

const SECOND: usize = (8 + 1) * 16;
const HIS: usize = (8 + 7) * 16;

fn colour(bits: u16) -> Colour {
    Colour::new(bits).unwrap()
}

fn waking(base: RidleyContent) -> RidleyContent {
    RidleyContent {
        fades: Fades::new(
            data::assets::actors::CERES_OWNERS.ridley,
            &[
                [colour(0x101), colour(0x102), colour(0x103)],
                [colour(0x201), colour(0x202), colour(0x203)],
            ],
            &[body(0x300), body(0x400)],
        )
        .unwrap(),
        ..base
    }
}

fn paint(shown: &mut [Colour], first: usize, colours: &[Colour]) {
    shown
        .get_mut(first..first.strict_add(colours.len()))
        .expect("the slots are in the palette")
        .copy_from_slice(colours);
}

fn body(high: u16) -> [Colour; 11] {
    std::array::from_fn(|at| colour(high | u16::try_from(at).unwrap()))
}

fn ridley(phase: RidleyPhase) -> CeresRidley {
    let placed = CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
        .unwrap()
        .ridley;
    CeresRidley { phase, ..placed }
}

fn samus(position: Pair<Px>) -> SamusTarget {
    SamusTarget {
        position,
        body: Pair {
            x: Wrapping(8),
            y: Wrapping(16),
        },
        protection: 0,
    }
}

fn far() -> SamusTarget {
    samus(Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    })
}

struct RidleyObservation {
    phase: RidleyPhase,
    hit: Option<Hit>,
}

fn ran_by(
    phase: RidleyPhase,
    samus: SamusTarget,
    palette: &mut Palettes,
) -> Result<RidleyObservation, Fault> {
    let base = content();
    let content = Content {
        ridley: waking(base.ridley),
        loader: crate::production::played::tests::ridley_versions(),
        ..base
    };
    let run = run_ridley(
        ridley(phase),
        actors::bosses::ridley::RidleyFrame {
            random: 1,
            samus: Some(samus),
            fight: actors::bosses::ridley::flight::Fight {
                samus_energy: 99,
                hits_taken: 0,
            },
            passage: actors::bosses::ridley::phase::RidleyPassage::Clear,
            finished: actors::population::inputs::GameFrames(0),
            picture: actors::bosses::ridley::fight::picture::FightPictureInputs::LEFT_UNHURT,
        },
        actors::bosses::ridley::RidleySetup {
            content: &content.ridley,
            rules: rules().ceres,
            door_program: &content.door_program,
        },
    )?;
    observe_shown(&run, &content, palette)
}

fn observe_shown(
    run: &actors::bosses::ridley::RidleyRun,
    content: &Content,
    palette: &mut Palettes,
) -> Result<RidleyObservation, Fault> {
    let sets = content
        .loader
        .version_plan(rooms::loader::RoomVersion {
            room: data::assets::world::rooms::CERES_ELEVATOR_ROOM,
            version: session::progress::Version::Default,
        })
        .unwrap();
    for laid in run.colour_runs(&content.ridley, content.ceres_colours.owners) {
        super::show(&laid.run, &sets.owner_sets, palette)?;
    }
    Ok(RidleyObservation {
        phase: run.ridley.phase,
        hit: run.hit,
    })
}

fn ran(phase: RidleyPhase, palette: &mut Palettes) -> Result<RidleyPhase, Fault> {
    ran_by(phase, far(), palette).map(|observation| observation.phase)
}

fn unlit() -> Palettes {
    Palettes {
        current: render::Palette(std::array::repeat(colour(0x7fff))),
        target: render::Palette::BLACK,
    }
}

#[test]
fn the_eyes_step_shows_after_his_black_body_on_his_palette() {
    let mut palette = unlit();
    let phase = RidleyPhase::EyeFading {
        steps: NonZeroU16::MIN,
    };
    assert_eq!(
        ran(phase, &mut palette),
        Ok(RidleyPhase::EyeFading {
            steps: NonZeroU16::new(2).expect("two steps")
        })
    );
    let render::Palette(mut shown) = unlit().current;
    shown
        .get_mut(HIS + 1..HIS + 12)
        .expect("his body's slots")
        .fill(Colour::BLACK);
    paint(
        &mut shown,
        HIS + 12,
        &[colour(0x201), colour(0x202), colour(0x203)],
    );
    assert_eq!(palette.current, render::Palette(shown));
}

#[test]
fn the_bodys_set_shows_on_both_his_palettes_with_his_last_eye() {
    let mut palette = unlit();
    let phase = RidleyPhase::BodyFading { sets: 0, runs: 1 };
    assert_eq!(
        ran(phase, &mut palette),
        Ok(RidleyPhase::BodyFading { sets: 1, runs: 0 })
    );
    let render::Palette(mut shown) = unlit().current;
    let body_row = body(0x300);
    for row in [SECOND, HIS] {
        paint(&mut shown, row + 1, &body_row);
    }
    paint(
        &mut shown,
        HIS + 12,
        &[colour(0x201), colour(0x202), colour(0x203)],
    );
    assert_eq!(palette.current, render::Palette(shown));
}

#[test]
fn the_run_he_turns_tangible_hits_samus_at_his_tails_tip() {
    let turning = RidleyPhase::BodyFading { sets: 1, runs: 1 };
    let placed = ridley(turning).position;
    let tip = Pair {
        x: placed.x + Wrapping(32),
        y: placed.y + Wrapping(16),
    };
    let left_of_it = Pair {
        x: tip.x - Wrapping(1),
        ..tip
    };
    let RidleyObservation { phase, hit } =
        ran_by(turning, samus(left_of_it), &mut unlit()).unwrap();
    assert_eq!(
        phase,
        RidleyPhase::ReadyToRoar {
            wait: RemainingTurns::FULL
        }
    );
    assert_eq!(
        hit,
        Some(Hit {
            side: Side::Left,
            push: PushFrames::new(5).unwrap(),
        })
    );
    assert_eq!(ran_by(turning, far(), &mut unlit()).unwrap().hit, None);
}

#[test]
fn a_run_in_an_attack_or_giving_up_is_refused_leaving_the_screen() {
    let mut palette = unlit();
    assert_eq!(
        ran(RidleyPhase::Attacking(Attack::Swoop), &mut palette),
        Err(Fault::Actor(ActorFault::RIDLEY_ATTACKS))
    );
    assert_eq!(
        ran(RidleyPhase::FakeRetreat, &mut palette),
        Err(Fault::Actor(ActorFault::RIDLEY_GIVES_UP))
    );
    assert_eq!(
        ran(
            RidleyPhase::Getaway(
                actors::bosses::ridley::getaway::progress::GetawayState::WarningReady
            ),
            &mut palette
        ),
        Err(Fault::Actor(ActorFault::WARNING_STATE))
    );
    assert_eq!(palette, unlit());
}

#[test]
fn his_flight_runs() {
    let phase = RidleyPhase::InFlight(FlightPhase::Rising);
    assert_eq!(
        ran(phase, &mut unlit()),
        Ok(RidleyPhase::InFlight(FlightPhase::Rising))
    );
}
