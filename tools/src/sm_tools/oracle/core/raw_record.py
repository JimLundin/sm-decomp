from enum import Enum, auto
from struct import iter_unpack
from typing import Final

from std.result import Err, Ok, Result

HEADER: Final = 43
WRAM: Final = 0x20000
VRAM: Final = 0x10000
CGRAM: Final = 0x200
OAM: Final = 0x220
SRAM: Final = 0x2000
MEMORY_END: Final = HEADER + WRAM + VRAM + CGRAM + OAM + SRAM
PPU_END: Final = len(b"OHS2P") + 146
APU_ACCESSES: Final = PPU_END + 4
APU_ACCESS_BYTES: Final = 3
APU_PORTS: Final = range(4)

HEADER_TAGS: Final = (
    (4, b"\x00\x01\x02", "cut"),
    (9, b"SR", "pad poll"),
    (14, b"NW", "wait entry"),
    (19, b"SO", "scan"),
    (41, b"NE", "CPU mode"),
)


class Streams(Enum):
    NONE = auto()
    PPU = auto()
    PPU_AND_APU = auto()


def apu_refusal(section: bytes) -> str | None:
    count = int.from_bytes(section[PPU_END:APU_ACCESSES], "little")
    if (
        len(section) < APU_ACCESSES
        or len(section) != APU_ACCESSES + APU_ACCESS_BYTES * count
    ):
        return "wrong OHS2 APU length"
    accesses = iter_unpack("<BBB", section[APU_ACCESSES:])
    if any(
        kind not in b"WR" or port not in APU_PORTS for kind, port, _ in accesses
    ):
        return "invalid OHS2 APU access"
    return None


def header_refusal(data: bytes) -> str | None:
    if len(data) < HEADER or not data.startswith(b"OHR2"):
        return "missing OHR2 header"
    if data.startswith(b"R", HEADER - 1):
        return "record without memories"
    if not data.startswith(b"F", HEADER - 1):
        return "invalid OHR2 capture tag"
    return next(
        (
            f"invalid OHR2 {field} tag"
            for offset, tags, field in HEADER_TAGS
            if data[offset : offset + 1] not in tags
        ),
        None,
    )


def stream_selection(section: bytes) -> Result[Streams, ValueError]:
    if not section:
        return Ok(Streams.NONE)
    if section.startswith(b"OHS2P"):
        return (
            Ok(Streams.PPU)
            if len(section) == PPU_END
            else Err(ValueError("wrong OHS2 PPU length"))
        )
    if section.startswith(b"OHS2A"):
        if refusal := apu_refusal(section):
            return Err(ValueError(refusal))
        return Ok(Streams.PPU_AND_APU)
    return Err(ValueError("invalid OHS2 stream header"))


def full_refusal(data: bytes, *, streams: Streams | None = None) -> str | None:
    if refusal := header_refusal(data):
        return refusal
    if len(data) < MEMORY_END:
        return "truncated OHR2 memories"
    match stream_selection(data[MEMORY_END:]):
        case Err(error):
            return str(error)
        case Ok(found) if streams is not None and found != streams:
            return f"expected full OHR2 with streams {streams.name}, found {found.name}"
        case _:
            return None
