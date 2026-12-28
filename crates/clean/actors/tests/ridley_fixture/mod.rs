use BabyColours::{Glow1, Glow2, Glow3};
use BabyLook::{First, Second, Third};
use actors::bosses::ridley::baby::{
    BabyChoice, BabyColours, BabyFamily, BabyFigure, BabyLook, BabyProgram, BabyShow, BabySignal,
};
use actors::bosses::ridley::picture_program::{
    PictureFamily, PictureHold, PictureProgramKind, PictureSignal, RidleyPictureShow,
    RidleyPictures, RoarPresence,
};
use actors::bosses::ridley::roar::RidleyLook;
use types::Pair;
use types::program::{Frames, Program, Step, StepIndex};

pub(crate) fn pictures() -> RidleyPictures {
    RidleyPictures::new(
        rows(PictureProgramKind::Roar),
        rows(PictureProgramKind::Takeoff),
    )
    .unwrap()
}

pub(crate) fn rows(kind: PictureProgramKind) -> Program<PictureFamily> {
    let quiet = RoarPresence::Quiet;
    let voiced = RoarPresence::Voiced;
    let show = |look, roaring, hold| Step::Show {
        shows: RidleyPictureShow { look, roaring },
        hold: PictureHold::Timed(Frames::new(hold).unwrap()),
    };
    let rest = Step::Show {
        shows: RidleyPictureShow {
            look: RidleyLook::Rest,
            roaring: quiet,
        },
        hold: PictureHold::Settled,
    };
    Program(match kind {
        PictureProgramKind::Roar => Vec::from([
            show(RidleyLook::Rest, quiet, 6),
            Step::Signal(PictureSignal::Roar),
            show(RidleyLook::Open, voiced, 8),
            show(RidleyLook::Wide, voiced, 96),
            show(RidleyLook::Open, voiced, 8),
            rest,
        ]),
        PictureProgramKind::Takeoff => Vec::from([
            show(RidleyLook::Rest, quiet, 3),
            Step::Signal(PictureSignal::Hop(Pair { x: 1, y: -12 })),
            show(RidleyLook::TakeOff1, quiet, 4),
            Step::Signal(PictureSignal::Hop(Pair { x: -4, y: -8 })),
            show(RidleyLook::TakeOff2, quiet, 5),
            Step::Signal(PictureSignal::Lift(-352)),
            show(RidleyLook::TakeOff1, quiet, 17),
            rest,
        ]),
    })
}

pub(crate) fn baby_program() -> BabyProgram {
    BabyProgram::new(baby_rows()).unwrap()
}

struct BabyGlow {
    look: BabyLook,
    hold: u16,
    colours: BabyColours,
}

const BABY_GLOW: &[BabyGlow] = &[
    BabyGlow {
        look: First,
        hold: 6,
        colours: Glow1,
    },
    BabyGlow {
        look: Second,
        hold: 5,
        colours: Glow2,
    },
    BabyGlow {
        look: Third,
        hold: 4,
        colours: Glow3,
    },
    BabyGlow {
        look: Second,
        hold: 3,
        colours: Glow2,
    },
    BabyGlow {
        look: First,
        hold: 2,
        colours: Glow1,
    },
    BabyGlow {
        look: Second,
        hold: 3,
        colours: Glow2,
    },
    BabyGlow {
        look: Third,
        hold: 4,
        colours: Glow3,
    },
    BabyGlow {
        look: Second,
        hold: 5,
        colours: Glow2,
    },
    BabyGlow {
        look: First,
        hold: 6,
        colours: Glow1,
    },
    BabyGlow {
        look: Second,
        hold: 7,
        colours: Glow2,
    },
    BabyGlow {
        look: Third,
        hold: 8,
        colours: Glow3,
    },
    BabyGlow {
        look: Second,
        hold: 9,
        colours: Glow2,
    },
];

const FIDGET_LOOKS: [BabyLook; 8] = [First, Second, Third, Second, First, Second, Third, Second];

pub(crate) fn baby_rows() -> Program<BabyFamily> {
    let first_fidget = StepIndex(0);
    let fidgets = FIDGET_LOOKS
        .into_iter()
        .enumerate()
        .map(|(index, look)| baby_show(BabyFigure::Fidget(index), look, 10));
    let choice = Step::Family(BabyChoice {
        odd: first_fidget,
        even: StepIndex(FIDGET_LOOKS.len()).next(),
    });
    let glows = BABY_GLOW
        .iter()
        .enumerate()
        .flat_map(|(index, glow)| glow_rows(index, glow));
    Program(
        fidgets
            .chain([choice, Step::Signal(BabySignal::Cry)])
            .chain(glows)
            .chain([
                Step::Signal(BabySignal::Colours(BabyColours::Rest)),
                Step::Goto(first_fidget),
            ])
            .collect(),
    )
}

fn glow_rows(
    index: usize,
    &BabyGlow {
        look,
        hold,
        colours,
    }: &BabyGlow,
) -> [Step<BabyFamily>; 2] {
    [
        Step::Signal(BabySignal::Colours(colours)),
        baby_show(BabyFigure::Glow(index), look, hold),
    ]
}

fn baby_show(figure: BabyFigure, look: BabyLook, hold: u16) -> Step<BabyFamily> {
    Step::Show {
        shows: BabyShow { figure, look },
        hold: Frames::new(hold).unwrap(),
    }
}
