import re
from string import digits
from typing import final
lazy from collections.abc import Container, Iterator, Sequence

from ordered import FrozenOrderedSet

STOPWORDS = FrozenOrderedSet([
    "a",
    "an",
    "the",
    "of",
    "to",
    "if",
    "is",
    "are",
    "was",
    "be",
    "been",
    "and",
    "or",
    "for",
    "in",
    "on",
    "at",
    "by",
    "with",
    "from",
    "as",
    "this",
    "that",
    "it",
    "its",
    "into",
    "onto",
    "than",
    "then",
    "when",
    "while",
    "so",
    "but",
    "she",
    "her",
    "he",
    "his",
    "him",
    "they",
    "them",
    "their",
    "samus",
    "has",
    "have",
    "does",
    "do",
    "s",
    "self",
    "mut",
    "let",
    "fn",
    "pub",
    "use",
    "crate",
    "super",
    "const",
    "impl",
    "struct",
    "enum",
    "match",
    "return",
    "else",
    "t",
])
WORD = re.compile(r"\w+|[.,;:()\[\]{}|=<>!?\"+*&#%$@]")
ADDRESS_DIGITS = 4
DOUBLE_CONSONANT_MIN = 4
MAX_U32 = (1 << 32) - 1
MAX_U32_DIGITS = 8
MAX_LABEL_WORDS = 3
MIN_TABLE_ENTRIES = 2
ARM_WIDTH = 2
HEX = re.compile(r"[a-fA-F0-9]+")


def salted_hash(salt: str, item: str) -> int:
    value = 0xCBF29CE484222325
    for byte in f"{salt}\0{item}".encode():
        value = ((value ^ byte) * 0x100000001B3) & ((1 << 64) - 1)
    return value


def stem(word: str) -> str:
    for suffix in ("ing", "ed", "es", "s", "e"):
        remaining = len(word.encode()) - len(suffix)
        if (
            word.endswith(suffix)
            and remaining >= (4 if suffix == "ing" else 3)
            and not (suffix == "ed" and word.endswith("eed"))
        ):
            word = word.removesuffix(suffix)
            break
    if (
        len(word.encode()) >= DOUBLE_CONSONANT_MIN
        and len(word) > 1
        and word[-1].isascii()
        and word[-1] == word[-2]
        and word[-1] not in "lszeo"
    ):
        word = word[:-1]
    return word


def lines(text: str) -> Iterator[str]:
    pieces = text.split("\n")
    yield from (line.removesuffix("\r") for line in pieces[:-1])
    if pieces[-1]:
        yield pieces[-1]


def camel_parts(token: str) -> Iterator[str]:
    start = 0
    for index, current in enumerate(token[1:], 1):
        previous = token[index - 1]
        following = token[index + 1 : index + 2]
        if current.isupper() and (
            previous.islower()
            or previous in digits
            or (previous.isupper() and following.islower())
        ):
            yield token[start:index]
            start = index
    yield token[start:]


def groups(text: str) -> Iterator[list[str]]:
    words: list[str] = []
    for match in WORD.finditer(text):
        token = match[0]
        if not (token[0].isalnum() or token.startswith("_")):
            yield words
            words = []
            continue
        for compound in token.split("_"):
            for part in camel_parts(compound):
                lower = part.lower()
                if (
                    lower
                    and lower not in STOPWORDS
                    and not re.search(r"[0-9]", lower)
                ):
                    words.append(stem(lower))
    yield words


def normalise(text: str) -> str:
    return " ".join(word for group in groups(text) for word in group)


def names_in(text: str) -> Iterator[str]:
    for group in groups(text):
        for start in range(len(group)):
            for length in range(2, min(4, len(group) - start) + 1):
                yield "n:" + " ".join(group[start : start + length])


def hexadecimal(text: str) -> int | None:
    return (
        int(text, 16)
        if HEX.fullmatch(text) and len(text.lstrip("0")) <= MAX_U32_DIGITS
        else None
    )


def literal(token: str) -> int | None:
    value = re.split(r"[ui]", token.replace("_", ""), maxsplit=1)[0]
    try:
        numeric = (
            int(value, 0) if value.startswith(("0x", "0b")) else int(value)
        )
    except ValueError:
        return None
    return numeric if 0 <= numeric <= MAX_U32 else None


def skip_expr(tokens: Sequence[str], start: int) -> int:
    depth = 0
    for index in range(start, len(tokens)):
        token = tokens[index]
        if depth == 0 and token in {"}", ")", "]", ",", ";"}:
            return index
        depth += (token in {"{", "(", "["}) - (token in {"}", ")", "]"})
    return len(tokens)


def single_source(
    tokens: Sequence[str],
    start: int,
    sources: Container[str],
    *,
    allow_match: bool,
) -> bool:
    expression = tokens[start : skip_expr(tokens, start)]
    if not allow_match and any(
        token in {"match", "+", "-", "*", "/", "&", "^", "<", ">"}
        for token in expression
    ):
        return False
    found: list[str] = []
    for token in expression:
        if (
            len(token) >= ADDRESS_DIGITS
            and "_" in token
            and token in sources
            and found[-1:] != [token]
        ):
            found.append(token)
    return len(found) == 1 or (len(found) == ARM_WIDTH and "SUB" in found[1])


def enum_variants(
    tokens: Sequence[str], start: int
) -> Iterator[tuple[str, int]]:
    depth = 0
    index = 0
    expect = True
    for position in range(start, len(tokens)):
        variant = tokens[position]
        if variant in {"{", "(", "["}:
            depth += 1
        elif variant in {"}", ")", "]"}:
            depth -= 1
            if not depth:
                return
        elif depth == 0 and variant == ";":
            return
        elif depth == 1 and variant == ",":
            expect = True
        elif (
            depth == 1
            and expect
            and variant
            and (variant[0].isalpha() or variant[0] == "_")
        ):
            expect = False
            suffix = tokens[position + 1 : position + 3]
            code = (
                literal(suffix[1])
                if len(suffix) == ARM_WIDTH and suffix[0] == "="
                else None
            )
            yield variant, index if code is None else code
            index += 1


def arm_target(tokens: Sequence[str], index: int) -> tuple[str, str] | None:
    while index + 1 < len(tokens):
        first, second = tokens[index : index + 2]
        if first == "|" and second[0] in digits:
            index += 2
        elif first == second == ".":
            index += 3
        elif (first, second) == ("=", ">"):
            match tokens[index + 2 : index + 6]:
                case [name, ":", _, variant] if (
                    name.isidentifier() and variant.isidentifier()
                ):
                    return name, variant
                case _:
                    return None
        else:
            break
    return None


def stored_code(
    assembly: str, value: int | None, immediate: int | None
) -> int | None:
    if "CMP #$" in assembly:
        return value
    if "STZ " in assembly:
        return 0
    return immediate if "STA " in assembly else None


def impl_name(tokens: Sequence[str]) -> str:
    name = ""
    for part in tokens:
        if part == "{":
            break
        if part == "for":
            name = ""
        elif not name and part[0].isupper():
            name = part
    return name


def notes_pairs(clause: str) -> Iterator[tuple[int, str]]:
    for item in re.split(r"[,.]", clause):
        words = [word for word in item.split() if word != "and"]
        if (
            len(words) == ARM_WIDTH
            and (code := hexadecimal(words[0])) is not None
        ):
            name = words[1].strip("`")
            if name and name[0].isupper():
                yield code, name


@final
class Plain:
    def __init__(self) -> None:
        self.addresses = dict[str, None]()
        self.names = dict[str, None]()
        self.tables = dict[str, dict[str, int]]()
        self.fields = dict[str, None]()
        self.sources = dict[str, None]()
        self.routes = dict[str, None]()

    def name(self, text: str) -> None:
        self.names.update(dict.fromkeys(names_in(text)))

    def code(self, table: str, code: int, name: str) -> None:
        name = normalise(name)
        if name and not any(character.isnumeric() for character in name):
            _ = self.tables.setdefault(normalise(table), {}).setdefault(
                name, code
            )

    def bank_log(self, src: str) -> None:
        bank = next(
            (
                match[1].upper()
                for line in lines(src)
                if (match := re.match(r"^[^$]*\$(..):", line))
            ),
            "",
        )
        immediate = None
        for line in lines(src):
            heading = line.lstrip().removeprefix(";;; $")
            if heading != line.lstrip():
                self.heading(bank, heading)
                continue
            self.addresses.update(
                dict.fromkeys(
                    f"w:{match[1].upper()}"
                    for match in re.finditer(r"\[\$7E:(.{4})", line)
                )
            )
            assembly, separator, comment = line.partition(";")
            if not separator:
                continue
            comment = comment.lstrip("\\}/{ ")
            argument = assembly.partition("#$")[2][:4].strip()
            value = hexadecimal(argument)
            if "LDA #$" in assembly:
                immediate = value
            self.log_comment(comment, stored_code(assembly, value, immediate))

    def log_comment(self, comment: str, code: int | None) -> None:
        for bracket in comment.split("[")[1:]:
            name, bracket_end, _ = bracket.partition("]")
            if bracket_end and not name.startswith("$"):
                self.name(name)
        lhs, separator, rhs = comment.partition(" = ")
        if not separator:
            lhs, separator, rhs = comment.partition(" != ")
        if not separator:
            return
        variable = lhs.removeprefix("If ").strip("[] ")
        rhs = rhs.rstrip(": ").partition(":")[0]
        self.name(variable)
        if code is not None and len(rhs.split()) <= MAX_LABEL_WORDS:
            self.code(variable, code, rhs)

    def heading(self, bank: str, line: str) -> None:
        address, separator, name = line.partition(": ")
        offset = address.partition("..")[0].upper()
        if (
            separator
            and len(offset) == ADDRESS_DIGITS
            and HEX.fullmatch(offset)
        ):
            self.addresses[f"o:{offset}"] = None
            if bank:
                self.addresses[f"r:{bank}{offset}"] = None
            self.name(name.rstrip("; "))

    def observer_rust(self, tokens: Sequence[str]) -> None:
        impl_target = ""
        for index, token in enumerate(tokens):
            remainder = tokens[index + 1 : index + 4]
            match (token, remainder):
                case ("offset", [":", number, *_]):
                    if (value := literal(number)) is not None:
                        self.addresses[f"w:{value:04X}"] = None
                case ("const", [name, _, kind]) if kind.startswith("Wram"):
                    self.sources[name] = None
                    self.name(name.replace("_", " "))
                case ("impl", _):
                    impl_target = impl_name(tokens[index + 1 :])
                case ("enum", [name, *_]):
                    for variant, code in enum_variants(tokens, index + 1):
                        self.code(f"enum {name}", code, variant)
                case _:
                    pass
            if token[0] in digits and (index == 0 or tokens[index - 1] != "."):
                self.match_code(tokens, index, impl_target)
        self.struct_literals(tokens)

    def match_code(
        self, tokens: Sequence[str], index: int, impl_target: str
    ) -> None:
        target = arm_target(tokens, index + 1)
        code = literal(tokens[index])
        if target is None or code is None:
            return
        name, variant = target
        name = impl_target if name == "Self" else name
        if name:
            self.code(f"match {name}", code, variant)

    def struct_literals(self, tokens: Sequence[str]) -> None:
        lets = dict[str, None]()
        ignored = ("struct", "enum", "impl", "for", "trait", "union")
        for index, token in enumerate(tokens):
            match (token, tokens[index + 1 : index + 3]):
                case ("let", [name, _]) if single_source(
                    tokens, index + 3, self.sources, allow_match=True
                ):
                    lets[name] = None
                case (name, ["{", _]) if name[0].isupper() and (
                    index == 0 or tokens[index - 1] not in ignored
                ):
                    self.record_fields(tokens, index + 2, name, lets)
                case _:
                    pass

    def record_fields(
        self, tokens: Sequence[str], index: int, name: str, lets: Container[str]
    ) -> None:
        while index + 1 < len(tokens) and tokens[index].isidentifier():
            member, punctuation = tokens[index : index + 2]
            end = index + 1
            if punctuation == ":":
                start = index + 2
                end = skip_expr(tokens, start)
                expression = tokens[start:end]
                copied = (
                    len(expression) == 1 and expression[0] in lets
                ) or single_source(
                    tokens, start, self.sources, allow_match=False
                )
            elif punctuation in {",", "}"}:
                copied = member in lets
            else:
                break
            if copied:
                self.fields[f"f:{name}.{member}"] = None
            if tokens[end : end + 1] != [","]:
                break
            index = end + 1

    def decode_notes(self, src: str) -> None:
        for number, line in enumerate(lines(src)):
            for quoted in line.split("`")[1::2]:
                for part in quoted.split("."):
                    if len(part) == ADDRESS_DIGITS and HEX.fullmatch(part):
                        self.addresses[f"w:{part.upper()}"] = None
            for clause in re.split(r"[:;(]", line):
                pairs = tuple(notes_pairs(clause))
                if len(pairs) >= MIN_TABLE_ENTRIES:
                    for code, name in pairs:
                        self.code(f"notes {number}", code, name)

    def contents(self, salt: str) -> tuple[dict[str, str], str]:
        tables = [
            table
            for _, table in sorted(self.tables.items())
            if len(table) >= MIN_TABLE_ENTRIES
        ]
        files = {
            name: "".join(
                f"{value:016x}\n"
                for value in sorted(
                    FrozenOrderedSet(salted_hash(salt, item) for item in values)
                )
            )
            for name, values in (
                ("addresses", self.addresses),
                ("names", self.names),
                ("fields", self.fields),
            )
        }
        files["codes"] = "".join(
            f"{index} {code} {salted_hash(salt, name):016x}\n"
            for index, table in enumerate(tables)
            for name, code in sorted(table.items())
        )
        files["routes"] = "".join(
            f"{len(marker.encode())} {salted_hash(salt, marker):016x}\n"
            for marker in self.routes
        )
        files["salt"] = f"{salt}\n"
        summary = (
            f"lexicon: {len(self.addresses)} addresses, {len(self.names)} names, "
            f"{len(tables)} code tables, {len(self.fields)} fields, {len(self.routes)} routes\n"
        )
        return files, summary
