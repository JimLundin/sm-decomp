from typing import final
lazy from collections.abc import Sequence

import msgspec
from std.collections import FrozenOrderedDict
from std.record import record


@final
class DenyRow(
    msgspec.Struct, frozen=True, rename=FrozenOrderedDict((("name", "crate"),))
):
    name: str
    wrappers: Sequence[str] = ()


@final
@record
class Bans:
    deny: Sequence[DenyRow] = ()


@final
@record
class DenyFile:
    bans: Bans


def deny_rows(text: str) -> Sequence[DenyRow]:
    return msgspec.toml.decode(text, type=DenyFile, strict=True).bans.deny
