from struct import pack
from typing import Final

from sm_tools.core.oracle.relock import COUNTER_WORD, ROOM_WORD

PPU: Final = b"OHS2P" + bytes(146)
APU: Final = b"OHS2A" + bytes(146) + pack("<I", 2) + b"W\0\x11R\3\x22"


def patched(data: bytes, offset: int, value: bytes) -> bytes:
    return data[:offset] + value + data[offset + len(value) :]


def record(
    room: int = 0xDF45,
    counter: int = 7839,
    *,
    memories: bool = True,
) -> bytes:
    cut = pack("<IcIcHHcIH", 0, b"S", 0, b"N", 0, 0, b"S", 0, 0)
    cpu = bytes(15) + b"N"
    header = b"OHR2\x01" + cut + cpu + (b"F" if memories else b"R")
    if not memories:
        return header
    with_room = patched(bytes(0x32420), ROOM_WORD, pack("<H", room))
    image = patched(
        with_room,
        COUNTER_WORD,
        pack("<H", counter),
    )
    return header + image
