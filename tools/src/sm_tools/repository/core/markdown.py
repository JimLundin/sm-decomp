from typing import Final, final
lazy from collections.abc import Sequence

from markdown_it import MarkdownIt
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
lazy from markdown_it.token import Token

FRONT_MATTER: Final = "---"
FRONT_MATTER_ENDS: Final = FrozenOrderedSet(("---", "..."))
PUNCTUATION: Final = FrozenOrderedSet((".", ",", ";", ":"))
LIST_OPENS: Final = FrozenOrderedSet(("bullet_list_open", "ordered_list_open"))


def parser() -> MarkdownIt:
    return MarkdownIt(
        "commonmark", FrozenOrderedDict((("inline_definitions", True),))
    ).enable("table")


PARSER: Final = parser()


def body_start(lines: Sequence[str]) -> int:
    match lines:
        case [first, *rest] if first == FRONT_MATTER:
            return next(
                (
                    start
                    for start, line in enumerate(rest, start=2)
                    if line in FRONT_MATTER_ENDS
                ),
                0,
            )
        case _:
            return 0


CODE_BLOCKS: Final = FrozenOrderedSet(("fence", "code_block"))


def code_lines(token: Token) -> range:
    if token.type not in CODE_BLOCKS or not token.map:
        return range(0)
    first, last = token.map
    return range(first + 1, last + 1)


@final
@record
class Markdown:
    lines: FrozenList[str]
    tokens: FrozenList[Token]
    front_matter: int

    def non_prose_lines(self) -> FrozenOrderedSet[int]:
        return FrozenOrderedSet((
            *range(1, self.front_matter + 1),
            *(line for token in self.tokens for line in code_lines(token)),
        ))


def parse(text: str) -> Markdown:
    lines = FrozenList(text.splitlines())
    start = body_start(lines)
    body = "\n" * start + "\n".join(lines[start:])
    return Markdown(
        lines=lines, tokens=FrozenList(PARSER.parse(body)), front_matter=start
    )


def bare_url(text: str) -> bool:
    scheme, delimiter, rest = text.partition("://")
    return (
        bool(delimiter and rest)
        and scheme.isascii()
        and scheme.isalpha()
        and scheme.islower()
        and not any(character.isspace() for character in rest)
    )


def list_item_content(tokens: Sequence[Token]) -> Sequence[Token]:
    match tokens:
        case [opening, *_] if (
            opening.type in LIST_OPENS and opening.markup == ")"
        ):
            return ()
        case [opening, *_] if opening.type in LIST_OPENS:
            return tokens[2:-2]
        case _:
            return tokens


def without_punctuation(children: Sequence[Token]) -> Sequence[Token]:
    match children:
        case [*rest, last] if (
            last.type == "text" and last.content in PUNCTUATION
        ):
            return rest
        case _:
            return children


def link_closes(children: Sequence[Token]) -> bool:
    match children:
        case [_, *inner, closing]:
            return closing.type == "link_close" and all(
                token.type != "link_open" for token in inner
            )
        case _:
            return False


def links_alone(children: Sequence[Token]) -> bool:
    match children:
        case [opening, *_] if opening.type == "link_open":
            return link_closes(without_punctuation(children))
        case _:
            return False


def link_only(line: str) -> bool:
    match list_item_content(PARSER.parse(line.lstrip())):
        case [definition] if definition.type == "definition":
            return True
        case [paragraph, block, _] if paragraph.type == "paragraph_open":
            return bare_url(block.content) or links_alone(block.children or ())
        case _:
            return False
