import re
from itertools import accumulate, pairwise
from re import MULTILINE
from typing import Final, NamedTuple, final

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, Result
lazy from std.collections import OrderedSequence

ACTION: Final = "0a1e"
HEIGHT: Final = "0afa"
FRACTION: Final = "0afc"
WORDS: Final = (ACTION, HEIGHT, FRACTION)
CHANGE: Final = re.compile(
    r"^  \S+ frame (\d+): \$([0-9a-f]{4})=0x([0-9a-f]{4})$", MULTILINE
)
STAND: Final = 0
SPIN: Final = 3
TURN: Final = 0x0E
MOONWALK: Final = 0x10
PIXEL: Final = 1 << 16


@final
@record
class Window:
    first_cut: int
    jump_cut: int
    turn_cut: int
    spin_cut: int
    end_cut: int
    minimum_descent_pixels: int

    def ordered(self) -> bool:
        return (
            self.first_cut
            < self.jump_cut
            < self.turn_cut
            < self.spin_cut
            < self.end_cut
        )


class Motion(NamedTuple):
    action: int
    height: int


def observations(
    trace: str,
    *,
    count: int,
) -> Result[FrozenList[Motion], ValueError]:
    changes = FrozenOrderedDict.of_pairs(
        ((int(match[1]), match[2]), int(match[3], 16))
        for match in CHANGE.finditer(trace)
    )
    if (
        count < 1
        or any((0, word) not in changes for word in WORDS)
        or any(cut >= count or word not in WORDS for cut, word in changes)
    ):
        return Err(ValueError("missing or unexpected movement observations"))

    def apply(previous: Motion, cut: int) -> Motion:
        whole, fraction = divmod(previous.height, PIXEL)
        return Motion(
            changes.get((cut, ACTION), previous.action << 8) >> 8,
            changes.get((cut, HEIGHT), whole) * PIXEL
            + changes.get((cut, FRACTION), fraction),
        )

    initial = apply(Motion(0, 0), 0)
    steps = accumulate(range(1, count), apply, initial=initial)
    return Ok(FrozenList.of(steps))


def descent(
    window: Window,
    *,
    control: OrderedSequence[Motion],
    without_jump: OrderedSequence[Motion],
) -> Result[float, ValueError]:
    first = window.first_cut
    spin = window.spin_cut - first
    end = window.end_cut - first
    if not (
        window.ordered()
        and len(control) == end + 1
        and len(without_jump) == spin + 1
    ):
        return Err(ValueError("moonfall window differs"))
    drops = FrozenList.of(
        after.height - before.height for before, after in pairwise(control)
    )
    threshold = window.minimum_descent_pixels * PIXEL
    trigger_cuts = FrozenOrderedSet(first, window.jump_cut, window.turn_cut)
    trigger = FrozenList.of(
        frame.action
        for cut, frame in enumerate(control, first)
        if cut in trigger_cuts
    )
    entry, *_ = drops[spin - 1 :]
    *earlier, crossing = drops
    *prior, missed = without_jump
    checks = (
        (
            trigger == (STAND, MOONWALK, TURN),
            "original moonwalk turn is missing",
        ),
        (
            all(frame.action == SPIN for frame in control[spin:]),
            "original spin ended early",
        ),
        (entry == 0, "spin entry changed height"),
        (min(drops[spin:]) >= 0, "spin rose before the descent"),
        (
            max(earlier) < threshold <= crossing,
            "first uncapped descent cut differs",
        ),
        (
            missed.action == STAND
            and FrozenList.of(frame.action for frame in control[:spin])
            == FrozenList.of(frame.action for frame in prior),
            "unexpected action without Jump",
        ),
    )
    failure = next((reason for matched, reason in checks if not matched), None)
    return Err(ValueError(failure)) if failure else Ok(crossing / PIXEL)
