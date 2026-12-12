from typing import final
lazy from collections.abc import Sequence

import msgspec


@final
class DenyRow(msgspec.Struct, frozen=True, rename={"name": "crate"}):
    name: str
    wrappers: Sequence[str] = ()


@final
class Bans(msgspec.Struct, frozen=True):
    deny: Sequence[DenyRow] = ()


@final
class DenyFile(msgspec.Struct, frozen=True):
    bans: Bans


def deny_rows(text: str) -> Sequence[DenyRow]:
    return msgspec.toml.decode(text, type=DenyFile, strict=True).bans.deny
