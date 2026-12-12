import re
from dataclasses import dataclass
from enum import Enum, auto

from ordered.types import FrozenList, FrozenOrderedDict, FrozenOrderedSet

PREFIXES = ("__ZN", "_ZN", "ZN")
V0_PREFIXES = ("__R", "_R", "R")
LLVM = ".llvm."
LLVM_SUFFIX = re.compile(r"[0-9A-F@]*")
HASH = re.compile(r"h[0-9a-f]+")
HEX = re.compile(r"[0-9a-f]+")
LENGTH = re.compile(r"[0-9]+")
DECIMAL = re.compile(r"0|[1-9][0-9]*")
BASE62 = re.compile(r"[0-9a-zA-Z]*_")
ESCAPE = re.compile(r"\$([A-Za-z0-9]+)\$|(\.\.)|([^$.]+|\.)|(\$)")
ESCAPES = FrozenOrderedDict({
    "SP": "@",
    "BP": "*",
    "RF": "&",
    "LT": "<",
    "GT": ">",
    "LP": "(",
    "RP": ")",
    "C": ",",
})
BASIC = FrozenOrderedDict({
    "a": "i8",
    "b": "bool",
    "c": "char",
    "d": "f64",
    "e": "str",
    "f": "f32",
    "h": "u8",
    "i": "isize",
    "j": "usize",
    "l": "i32",
    "m": "u32",
    "n": "i128",
    "o": "u128",
    "s": "i16",
    "t": "u16",
    "x": "i64",
    "y": "u64",
    "z": "!",
    "u": "()",
    "p": "_",
    "v": "...",
})
INTEGERS = FrozenOrderedSet("ailnsxhjmoty")
BOOLS = FrozenOrderedDict({0: "false", 1: "true"})
WRAPS = FrozenOrderedDict({
    "S": ("[", "]"),
    "P": ("*const ", ""),
    "O": ("*mut ", ""),
})
NAMESPACES = FrozenOrderedDict({"C": "closure", "S": "shim"})
PATH_TAGS = FrozenOrderedSet("CMXYNI")
LETTERS = 26
DIGITS = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"


class Grammar(Enum):
    PATH = auto()
    VALUE_PATH = auto()
    TYPE = auto()
    CONST = auto()


@dataclass(frozen=True, slots=True)
class Read:
    text: str
    end: int


@dataclass(frozen=True, slots=True)
class Number:
    value: int
    end: int


@dataclass(frozen=True, slots=True)
class Name:
    number: int
    name: str
    end: int


@dataclass(frozen=True, slots=True)
class Listed:
    parts: FrozenList[str]
    end: int


@dataclass(frozen=True, slots=True)
class Opened:
    text: str
    is_open: bool
    end: int


@dataclass(frozen=True, slots=True)
class Bound:
    shown: str
    depth: int
    end: int


@dataclass(frozen=True, slots=True)
class Symbol:
    text: str
    start: int

    def at(self, place: int) -> str:
        return self.text[place : place + 1]


def escaped(code: str) -> str | None:
    point = code.removeprefix("u")
    if point != code and HEX.fullmatch(point):
        return chr(int(point, 16))
    return ESCAPES.get(code)


def piece(found: re.Match[str]) -> str | None:
    code, dots, plain, _ = found.groups()
    if code is not None:
        return escaped(code)
    return "::" if dots else plain


def unescaped(element: str) -> str | None:
    text = element.removeprefix("_") if element.startswith("_$") else element
    parts = FrozenList(piece(found) for found in ESCAPE.finditer(text))
    return None if None in parts else "".join(map(str, parts))


def elements(body: str) -> Listed | None:
    found: FrozenList[str] = FrozenList()
    place = 0
    while (digits := LENGTH.match(body, place)) is not None:
        end = digits.end() + int(digits.group())
        if len(body) < end:
            return None
        found, place = FrozenList((*found, body[digits.end() : end])), end
    return Listed(found, place + 1) if body[place : place + 1] == "E" else None


def legacy(body: str) -> Read | None:
    found = elements(body)
    if found is None or not found.parts:
        return None
    parts = found.parts
    hashed = len(parts) > 1 and HASH.fullmatch(next(reversed(parts)))
    shown = FrozenList(map(unescaped, parts[:-1] if hashed else parts))
    text = "::".join(map(str, shown))
    return None if None in shown else Read(text, found.end)


def base62(symbol: Symbol, place: int) -> Number | None:
    found = BASE62.match(symbol.text, place)
    if found is None:
        return None
    digits = found.group().removesuffix("_")
    value = 0
    for digit in digits:
        value = value * len(DIGITS) + DIGITS.index(digit)
    return Number(value + 1 if digits else 0, found.end())


def tagged(symbol: Symbol, place: int, tag: str) -> Number | None:
    if symbol.at(place) != tag:
        return Number(0, place)
    found = base62(symbol, place + 1)
    return Number(found.value + 1, found.end) if found is not None else None


def identifier(symbol: Symbol, place: int) -> Name | None:
    disambiguated = tagged(symbol, place, "s")
    return named(symbol, disambiguated) if disambiguated else None


def named(symbol: Symbol, disambiguated: Number) -> Name | None:
    digits = DECIMAL.match(symbol.text, disambiguated.end)
    if symbol.at(disambiguated.end) == "u" or digits is None:
        return None
    start = digits.end() + (symbol.at(digits.end()) == "_")
    end = start + int(digits.group())
    if end > len(symbol.text):
        return None
    return Name(disambiguated.value, symbol.text[start:end], end)


def lifetime(value: int, depth: int) -> str:
    bound = depth - value
    if not value:
        return "'_"
    return f"'{chr(ord('a') + bound)}" if bound < LETTERS else f"'_{bound}"


def listed(symbol: Symbol, place: int, depth: int) -> Listed | None:
    parts: FrozenList[str] = FrozenList()
    while symbol.at(place) != "E":
        found = generic(symbol, place, depth)
        if found is None:
            return None
        parts, place = FrozenList((*parts, found.text)), found.end
    return Listed(parts, place + 1)


def joined(symbol: Symbol, place: int, depth: int) -> Read | None:
    found = listed(symbol, place, depth)
    return Read(", ".join(found.parts), found.end) if found else None


def generic(symbol: Symbol, place: int, depth: int) -> Read | None:
    match symbol.at(place):
        case "L":
            found = base62(symbol, place + 1)
            return (
                Read(lifetime(found.value, depth), found.end) if found else None
            )
        case "K":
            return const(symbol, place + 1, depth)
        case _:
            return kind(symbol, place, depth)


def parse(
    grammar: Grammar, symbol: Symbol, place: int, depth: int
) -> Read | None:
    match grammar:
        case Grammar.PATH | Grammar.VALUE_PATH:
            return path(
                symbol, place, depth, value=grammar is Grammar.VALUE_PATH
            )
        case Grammar.TYPE:
            return kind(symbol, place, depth)
        case Grammar.CONST:
            return const(symbol, place, depth)


def followed(
    symbol: Symbol, place: int, depth: int, grammar: Grammar
) -> Read | None:
    found = base62(symbol, place + 1)
    target = symbol.start + found.value if found else place
    shown = parse(grammar, symbol, target, depth) if target < place else None
    return Read(shown.text, found.end) if shown and found else None


def const(symbol: Symbol, place: int, depth: int) -> Read | None:
    match symbol.at(place):
        case "B":
            return followed(symbol, place, depth, Grammar.CONST)
        case "p":
            return Read("_", place + 1)
        case tag:
            return const_value(symbol, place, tag)


def const_value(symbol: Symbol, place: int, tag: str) -> Read | None:
    negative = symbol.at(place + 1) == "n"
    start = place + 1 + negative
    end = symbol.text.find("_", start)
    data = symbol.text[start:end] if end >= 0 else ""
    value = int(data, 16) if HEX.fullmatch(data) else None
    shown = const_text(tag, -value if value and negative else value)
    return Read(shown, end + 1) if shown is not None else None


def const_text(tag: str, value: int | None) -> str | None:
    if value is None:
        return None
    if tag in INTEGERS:
        return str(value)
    match tag:
        case "b":
            return BOOLS.get(value)
        case "c":
            return repr(chr(value))
        case _:
            return None


def kind(symbol: Symbol, place: int, depth: int) -> Read | None:
    tag = symbol.at(place)
    match tag:
        case "B":
            return followed(symbol, place, depth, Grammar.TYPE)
        case _ if tag in BASIC:
            return Read(BASIC.get(tag, ""), place + 1)
        case _ if tag in WRAPS:
            return wrapped(symbol, place + 1, depth, WRAPS.get(tag, ("", "")))
        case _ if tag in PATH_TAGS:
            return path(symbol, place, depth, value=False)
        case _:
            return compound(symbol, place, depth)


def compound(symbol: Symbol, place: int, depth: int) -> Read | None:
    match symbol.at(place):
        case "A":
            return array(symbol, place + 1, depth)
        case "T":
            return tuple_type(symbol, place + 1, depth)
        case "R" | "Q" as tag:
            return reference(symbol, place + 1, depth, mutable=tag == "Q")
        case "F":
            return signature(symbol, place + 1, depth)
        case "D":
            return dyn(symbol, place + 1, depth)
        case _:
            return None


def wrapped(
    symbol: Symbol, place: int, depth: int, wrap: tuple[str, str]
) -> Read | None:
    before, after = wrap
    found = kind(symbol, place, depth)
    return Read(f"{before}{found.text}{after}", found.end) if found else None


def tuple_type(symbol: Symbol, place: int, depth: int) -> Read | None:
    found = listed(symbol, place, depth)
    if found is None:
        return None
    single = "," if len(found.parts) == 1 else ""
    return Read(f"({', '.join(found.parts)}{single})", found.end)


def array(symbol: Symbol, place: int, depth: int) -> Read | None:
    element = kind(symbol, place, depth)
    size = const(symbol, element.end, depth) if element else None
    if not element or not size:
        return None
    return Read(f"[{element.text}; {size.text}]", size.end)


def reference(
    symbol: Symbol, place: int, depth: int, *, mutable: bool
) -> Read | None:
    held = (
        base62(symbol, place + 1)
        if symbol.at(place) == "L"
        else Number(0, place)
    )
    found = kind(symbol, held.end, depth) if held else None
    if not held or not found:
        return None
    named = f"{lifetime(held.value, depth)} " if held.value else ""
    marker = "mut " if mutable else ""
    return Read(f"&{named}{marker}{found.text}", found.end)


def binder(symbol: Symbol, place: int, depth: int) -> Bound | None:
    held = tagged(symbol, place, "G")
    if held is None:
        return None
    count = held.value
    deeper = depth + count
    names = ", ".join(lifetime(count - at, deeper) for at in range(count))
    return Bound(f"for<{names}> " if count else "", deeper, held.end)


def signature(symbol: Symbol, place: int, depth: int) -> Read | None:
    bound = binder(symbol, place, depth)
    if bound is None:
        return None
    unsafe = "unsafe " if symbol.at(bound.end) == "U" else ""
    start = bound.end + bool(unsafe)
    abi = (
        abi_name(symbol, start + 1)
        if symbol.at(start) == "K"
        else Read("", start)
    )
    args = joined(symbol, abi.end, bound.depth) if abi else None
    returned = kind(symbol, args.end, bound.depth) if args else None
    if not abi or not args or not returned:
        return None
    arrow = "" if returned.text == "()" else f" -> {returned.text}"
    shown = f"{bound.shown}{unsafe}{abi.text}fn({args.text}){arrow}"
    return Read(shown, returned.end)


def abi_name(symbol: Symbol, place: int) -> Read | None:
    if symbol.at(place) == "C":
        return Read('extern "C" ', place + 1)
    found = identifier(symbol, place)
    abi = found.name.replace("_", "-") if found else ""
    return Read(f'extern "{abi}" ', found.end) if found else None


def dyn(symbol: Symbol, place: int, depth: int) -> Read | None:
    bound = binder(symbol, place, depth)
    traits = dyn_traits(symbol, bound.end, bound.depth) if bound else None
    held = (
        base62(symbol, traits.end + 1)
        if traits and symbol.at(traits.end) == "L"
        else None
    )
    if not bound or not traits or not held:
        return None
    tail = f" + {lifetime(held.value, bound.depth)}" if held.value else ""
    shown = f"dyn {bound.shown}{' + '.join(traits.parts)}{tail}"
    return Read(shown, held.end)


def dyn_traits(symbol: Symbol, place: int, depth: int) -> Listed | None:
    traits: FrozenList[str] = FrozenList()
    while symbol.at(place) != "E":
        found = dyn_trait(symbol, place, depth)
        if found is None:
            return None
        traits, place = FrozenList((*traits, found.text)), found.end
    return Listed(traits, place + 1)


def dyn_trait(symbol: Symbol, place: int, depth: int) -> Read | None:
    opened = open_path(symbol, place, depth)
    return bindings(symbol, opened, depth) if opened else None


def bindings(symbol: Symbol, opened: Opened, depth: int) -> Read | None:
    text, is_open, place = opened.text, opened.is_open, opened.end
    while symbol.at(place) == "p":
        name = identifier(symbol, place + 1)
        found = kind(symbol, name.end, depth) if name else None
        if not name or not found:
            return None
        text = f"{text}{', ' if is_open else '<'}{name.name} = {found.text}"
        is_open, place = True, found.end
    return Read(f"{text}>" if is_open else text, place)


def open_path(symbol: Symbol, place: int, depth: int) -> Opened | None:
    match symbol.at(place):
        case "B":
            return open_backref(symbol, place, depth)
        case "I":
            return open_instance(symbol, place + 1, depth)
        case _:
            found = path(symbol, place, depth, value=False)
            return (
                Opened(found.text, is_open=False, end=found.end)
                if found
                else None
            )


def open_backref(symbol: Symbol, place: int, depth: int) -> Opened | None:
    found = base62(symbol, place + 1)
    target = symbol.start + found.value if found else place
    opened = open_path(symbol, target, depth) if target < place else None
    if not opened or not found:
        return None
    return Opened(opened.text, opened.is_open, found.end)


def open_instance(symbol: Symbol, place: int, depth: int) -> Opened | None:
    inner = path(symbol, place, depth, value=False)
    args = joined(symbol, inner.end, depth) if inner else None
    if not inner or not args:
        return None
    return Opened(f"{inner.text}<{args.text}", is_open=True, end=args.end)


def path(symbol: Symbol, place: int, depth: int, *, value: bool) -> Read | None:
    match symbol.at(place):
        case "C":
            found = identifier(symbol, place + 1)
            return Read(found.name, found.end) if found else None
        case "N":
            return nested(symbol, place + 1, depth, value=value)
        case "M" | "X" | "Y" as tag:
            return implemented(symbol, place + 1, depth, tag)
        case "I":
            return instance(symbol, place + 1, depth, value=value)
        case "B":
            grammar = Grammar.VALUE_PATH if value else Grammar.PATH
            return followed(symbol, place, depth, grammar)
        case _:
            return None


def nested(
    symbol: Symbol, place: int, depth: int, *, value: bool
) -> Read | None:
    space = symbol.at(place)
    inner = path(symbol, place + 1, depth, value=value)
    found = identifier(symbol, inner.end) if inner else None
    if not inner or not found:
        return None
    if space.islower():
        shown = f"{inner.text}::{found.name}" if found.name else inner.text
        return Read(shown, found.end)
    label = NAMESPACES.get(space, space)
    named = f":{found.name}" if found.name else ""
    shown = f"{inner.text}::{{{label}{named}#{found.number}}}"
    return Read(shown, found.end)


def implemented(
    symbol: Symbol, place: int, depth: int, tag: str
) -> Read | None:
    held = tagged(symbol, place, "s") if tag != "Y" else None
    skipped = path(symbol, held.end, depth, value=False) if held else None
    start = skipped.end if skipped else place
    own = kind(symbol, start, depth) if tag == "Y" or skipped else None
    if own is None:
        return None
    if tag == "M":
        return Read(f"<{own.text}>", own.end)
    trait = path(symbol, own.end, depth, value=False)
    return Read(f"<{own.text} as {trait.text}>", trait.end) if trait else None


def instance(
    symbol: Symbol, place: int, depth: int, *, value: bool
) -> Read | None:
    inner = path(symbol, place, depth, value=value)
    args = joined(symbol, inner.end, depth) if inner else None
    if not inner or not args:
        return None
    joiner = "::" if value else ""
    return Read(f"{inner.text}{joiner}<{args.text}>", args.end)


def v0(text: str, start: int) -> Read | None:
    symbol = Symbol(text, start)
    if not symbol.at(start).isupper() or not text.isascii():
        return None
    found = path(symbol, start, 0, value=True)
    crate = (
        path(symbol, found.end, 0, value=False)
        if found and symbol.at(found.end).isupper()
        else found
    )
    return Read(found.text, crate.end) if found and crate else None


def symbol_like(suffix: str) -> bool:
    return suffix.isascii() and all(
        char.isprintable() and not char.isspace() for char in suffix
    )


def without_llvm(symbol: str) -> str:
    head, separator, tail = symbol.partition(LLVM)
    return head if separator and LLVM_SUFFIX.fullmatch(tail) else symbol


def parsed(plain: str) -> Read | None:
    old = next((found for found in PREFIXES if plain.startswith(found)), None)
    found = legacy(plain.removeprefix(old)) if old is not None else None
    if found is not None:
        return Read(found.text, found.end + len(old or ""))
    new = next(
        (found for found in V0_PREFIXES if plain.startswith(found)), None
    )
    return v0(plain, len(new)) if new is not None else None


def demangle(symbol: str) -> str | None:
    plain = without_llvm(symbol)
    found = parsed(plain)
    if found is None:
        return None
    suffix = plain[found.end :]
    kept = not suffix or (suffix.startswith(".") and symbol_like(suffix))
    return f"{found.text}{suffix}" if kept else None
