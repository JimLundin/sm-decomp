use super::{
    BANK, BORROW, DoorList, DoorShow, DoorVariant, FIRST, Figure, FigureLook, GOTO, HIDE, IF_ALIVE,
    LEFT_CLOSED_FIGURE, Lorom, PASSABLE, Phase, Place, Presentation, QUARTERS, RELEASE,
    RIGHT_CLOSED_ENTRY, Reader, RidleyDraw, SOLID, Side, Solidity, VISIBLE, Visibility, Why,
};
use crate::rom::{Rom, TestPatch, blank_image, patched_image};

#[test]
fn authored_door_shows_keep_their_canonical_layout() {
    #[derive(serde::Serialize)]
    struct AuthoredShow {
        variant: DoorVariant,
        presentation: AuthoredPresentation,
    }

    #[derive(serde::Serialize)]
    struct AuthoredPresentation {
        phase: Phase,
        figure: Option<Figure>,
        visibility: Visibility,
        solidity: Solidity,
        ridley_draw: RidleyDraw,
    }

    let variant = DoorVariant::RidleyDoor;
    let presentation = Presentation {
        phase: Phase::Locked,
        figure: Some(Figure {
            facing: Side::Right,
            look: FigureLook::Ajar2,
        }),
        visibility: Visibility::Shown,
        solidity: Solidity::Passable,
    };
    let show = |ridley_draw| AuthoredShow {
        variant,
        presentation: AuthoredPresentation {
            phase: presentation.phase,
            figure: presentation.figure,
            visibility: presentation.visibility,
            solidity: presentation.solidity,
            ridley_draw,
        },
    };
    let authored = show(RidleyDraw::WithRidley);
    let saved = canonical::try_to_bytes(&authored).unwrap();
    let restored: DoorShow = canonical::from_bytes(&saved).unwrap();
    assert_eq!(restored.presentation(), presentation);
    assert_eq!(canonical::try_to_bytes(&restored).unwrap(), saved);

    let contradictory_show = show(RidleyDraw::Separate);
    let contradictory = canonical::try_to_bytes(&contradictory_show).unwrap();
    assert_eq!(
        canonical::from_bytes::<DoorShow>(&contradictory).err(),
        Some(canonical::DecodeError::Refused)
    );
}

#[test]
fn the_boss_lock_rejects_a_return_to_the_show_operand() {
    let at = Place::new(BANK, FIRST);
    let lock = at.advance(0x24).unwrap();
    let words: Vec<u16> = [PASSABLE, HIDE, 17, LEFT_CLOSED_FIGURE, SOLID, VISIBLE]
        .into_iter()
        .chain(
            QUARTERS
                .map(|_| [19, LEFT_CLOSED_FIGURE])
                .into_iter()
                .flatten(),
        )
        .chain([BORROW, 23, LEFT_CLOSED_FIGURE, HIDE, 29, LEFT_CLOSED_FIGURE])
        .chain([IF_ALIVE, lock.offset, RELEASE, GOTO, RIGHT_CLOSED_ENTRY])
        .collect();
    let image = blank_image(
        Rom::SIZE,
        &[
            TestPatch::words(Place::new(BANK, LEFT_CLOSED_FIGURE), &[1]),
            TestPatch::words(at, &words),
        ],
    );
    let mut list = DoorList::new(Reader::new(Lorom::new(&image), "test door"), FIRST);
    list.ridley().unwrap();

    let target = lock.advance(6).unwrap();
    let returning = patched_image(
        &image,
        &[TestPatch::words(target, &[lock.advance(2).unwrap().offset])],
    );
    let mut second_list = DoorList::new(Reader::new(Lorom::new(&returning), "test door"), FIRST);
    assert_eq!(second_list.ridley().unwrap_err().why, Why::Layout);
}
