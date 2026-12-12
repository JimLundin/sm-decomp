lazy from collections.abc import Sequence

import msgspec


class DenyRow(msgspec.Struct, frozen=True, rename={"name": "crate"}):
    name: str
    wrappers: Sequence[str] = ()


class Bans(msgspec.Struct, frozen=True):
    deny: Sequence[DenyRow] = ()


class DenyFile(msgspec.Struct, frozen=True):
    bans: Bans


def deny_rows(text: str) -> Sequence[DenyRow]:
    return msgspec.toml.decode(text, type=DenyFile, strict=True).bans.deny
