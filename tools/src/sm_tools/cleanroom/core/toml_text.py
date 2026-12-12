import re
from typing import Final
lazy from collections.abc import Iterator, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict

type Scalar = str | bool | int | Sequence[str]
type Value = Scalar | Table | Sequence[Table]
type Table = Mapping[str, Value]

BARE_KEY: Final = re.compile(r"[A-Za-z0-9_-]+")
ESCAPES: Final = FrozenOrderedDict({
    '"': '\\"',
    "\\": "\\\\",
    "\b": "\\b",
    "\t": "\\t",
    "\n": "\\n",
    "\f": "\\f",
    "\r": "\\r",
})
CONTROL_END: Final = 0x20
DELETE: Final = 0x7F


def escaped(char: str) -> str:
    known = ESCAPES.get(char)
    if known is not None:
        return known
    control = ord(char) < CONTROL_END or ord(char) == DELETE
    return f"\\u{ord(char):04X}" if control else char


def string(text: str) -> str:
    return '"' + "".join(map(escaped, text)) + '"'


def key(name: str) -> str:
    return name if BARE_KEY.fullmatch(name) else string(name)


def scalar(value: Value) -> str | None:
    match value:
        case bool():
            return "true" if value else "false"
        case int():
            return str(value)
        case str():
            return string(value)
        case Mapping():
            return None
        case _ if all(isinstance(item, str) for item in value):
            return "[" + ", ".join(string(str(item)) for item in value) + "]"
        case _:
            return None


def plain(table: Table) -> str:
    return "".join(
        f"{key(name)} = {shown}\n"
        for name, value in table.items()
        if (shown := scalar(value)) is not None
    )


def sections(path: str, *, table: Table, header: str) -> Iterator[str]:
    values = plain(table)
    if values or header.startswith("[["):
        yield f"{header}\n{values}"
    for name, value in table.items():
        yield from nested(f"{path}.{key(name)}", value=value)


def nested(path: str, *, value: Value) -> Iterator[str]:
    match value:
        case Mapping():
            yield from sections(path, table=value, header=f"[{path}]")
        case str() | bool() | int():
            pass
        case _:
            for table in value:
                if isinstance(table, Mapping):
                    yield from sections(path, table=table, header=f"[[{path}]]")


def toml_text(document: Table) -> str:
    parts = FrozenList(
        part
        for name, value in document.items()
        for part in nested(key(name), value=value)
    )
    top = plain(document)
    return "\n".join((top, *parts) if top else parts)
