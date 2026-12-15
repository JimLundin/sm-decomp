from hashlib import sha256
from typing import Final, final

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, Result, collected
lazy from std.collections import ReadableSequence

DESCRIPTION: Final = (
    "Import a clean-start LSMV or BK2 movie as hexadecimal SNES controller"
    " words."
)
BUTTON_BITS: Final = FrozenOrderedDict.of({
    "B": 0x8000,
    "Y": 0x4000,
    "Select": 0x2000,
    "Start": 0x1000,
    "Up": 0x0800,
    "Down": 0x0400,
    "Left": 0x0200,
    "Right": 0x0100,
    "A": 0x0080,
    "X": 0x0040,
    "L": 0x0020,
    "R": 0x0010,
})
LSMV_BUTTONS: Final = "BYsSudlrAXLR"
LSMV_INPUT: Final = "input"
LSMV_STATE_MEMBERS: Final = FrozenOrderedSet((
    "savestate",
    "savestate.anchor",
    "movie.bin",
))
LSMV_STATE_PREFIXES: Final = ("moviesram.", "ramcontent.", "setting.")
LSMV_HEADERS: Final = FrozenOrderedSet(("F.", "F. 0 0"))
BK2_STATE_MEMBERS: Final = FrozenOrderedSet(("Core.bin", "SaveRAM.bin"))
BK2_INPUT: Final = "Input Log.txt"
BK2_SYSTEM: Final = FrozenOrderedSet(("Reset", "Power"))
RELEASED: Final = FrozenOrderedSet((".", " "))


@final
@record
class Slot:
    value: str
    name: str


def slot(value: str, name: str) -> Slot:
    return Slot(value=value, name=name)


def is_lsmv(names: ReadableSequence[str]) -> bool:
    return LSMV_INPUT in names


def is_lsmv_state(name: str) -> bool:
    return (
        name in LSMV_STATE_MEMBERS
        or name.startswith(LSMV_STATE_PREFIXES)
        or (name.startswith("port") and name[4:].isdigit())
    )


def check_lsmv_members(
    names: ReadableSequence[str],
) -> Result[None, ValueError]:
    match next((name for name in names if is_lsmv_state(name)), None):
        case None:
            return Ok(None)
        case name:
            return Err(ValueError(f"unsupported LSMV initialization: {name}"))


def check_lsmv_game(
    gametype: bytes, *, controls: bytes
) -> Result[None, ValueError]:
    if gametype.strip() != b"snes_ntsc" or controls.strip() != b"0":
        return Err(ValueError("unsupported LSMV game or controls version"))
    return Ok(None)


def check_rom(expected: bytes, *, rom: bytes) -> Result[None, ValueError]:
    if sha256(rom).hexdigest() != expected.decode().strip().lower():
        return Err(ValueError("movie ROM SHA-256 does not match"))
    return Ok(None)


def check_bk2_members(names: ReadableSequence[str]) -> Result[None, ValueError]:
    if BK2_STATE_MEMBERS & FrozenOrderedSet(names):
        return Err(ValueError("stateful BK2 initialization is unsupported"))
    return Ok(None)


def check_frames(frames: ReadableSequence[int]) -> Result[None, ValueError]:
    if not frames:
        return Err(ValueError("empty movie"))
    return Ok(None)


def parse_lsmv(text: str) -> Result[FrozenList[int], ValueError]:
    return collected(
        lsmv_word(line, number=number)
        for number, line in enumerate(text.splitlines(), 1)
    )


def is_invalid_lsmv(value: str, *, button: str) -> bool:
    return value not in RELEASED and value != button


def lsmv_word(line: str, *, number: int) -> Result[int, ValueError]:
    header, pad = line.split("|", 1)
    if header not in LSMV_HEADERS or len(pad) != len(LSMV_BUTTONS):
        return Err(
            ValueError(
                f"LSMV line {number}: unsupported reset, subframe or controller"
            )
        )
    slots = FrozenList(
        map(
            slot,
            pad,
            LSMV_BUTTONS,
            strict=True,
        )
    )
    invalid = next(
        (
            each.value
            for each in slots
            if is_invalid_lsmv(each.value, button=each.name)
        ),
        None,
    )
    if invalid is not None:
        return Err(
            ValueError(f"LSMV line {number}: invalid button {invalid!r}")
        )
    return Ok(
        combined(
            FrozenList(
                0x8000 >> index
                for index, each in enumerate(slots)
                if each.value == each.name
            )
        )
    )


def combined(bits: ReadableSequence[int]) -> int:
    return sum(FrozenOrderedSet(bits))


def bk2_word(
    groups: ReadableSequence[ReadableSequence[str]],
    *,
    fields: ReadableSequence[str],
) -> Result[int, ValueError]:
    return (
        collected(
            map(
                bk2_group,
                groups,
                fields,
                strict=True,
            )
        )
        >> combined
    )


def bk2_group(
    group: ReadableSequence[str], field: str
) -> Result[int, ValueError]:
    if len(group) != len(field):
        return Err(ValueError("invalid BK2 button group"))
    return (
        collected(
            pressed_bit(each.name)
            for each in map(
                slot,
                field,
                group,
                strict=True,
            )
            if each.value not in RELEASED
        )
        >> combined
    )


def pressed_bit(name: str) -> Result[int, ValueError]:
    if not name.startswith("P1 "):
        return Err(
            ValueError(f"active reset, power or extra controller: {name}")
        )
    match BUTTON_BITS.get(name.removeprefix("P1 ")):
        case None:
            return Err(ValueError(f"unknown button: {name}"))
        case bit:
            return Ok(bit)


def parse_bk2(text: str) -> Result[FrozenList[int], ValueError]:
    key = next(
        line[len("LogKey:") :]
        for line in text.splitlines()
        if line.startswith("LogKey:")
    )
    groups = FrozenList(
        FrozenList(name for name in group.split("|") if name)
        for group in key.split("#")
        if group
    )
    allowed = BK2_SYSTEM | FrozenOrderedSet(
        f"P{port} {name}" for port in (1, 2) for name in BUTTON_BITS
    )
    if any(name not in allowed for group in groups for name in group):
        return Err(ValueError("unsupported BK2 control"))
    return collected(
        bk2_frame(line, groups=groups)
        for line in text.splitlines()
        if line.startswith("|")
    )


def bk2_frame(
    line: str, *, groups: ReadableSequence[ReadableSequence[str]]
) -> Result[int, ValueError]:
    fields = line[1:-1].split("|")
    if not line.endswith("|") or len(fields) != len(groups):
        return Err(ValueError("invalid BK2 frame groups"))
    return bk2_word(groups, fields=fields)


def inputs_text(frames: ReadableSequence[int]) -> str:
    return "".join(f"{word:04X}\n" for word in frames)


def imported(frames: ReadableSequence[int]) -> str:
    return f"Imported {len(frames)} controller frames"
