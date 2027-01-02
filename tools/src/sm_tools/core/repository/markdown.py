from typing import Final, final

from markdown_it import MarkdownIt
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
lazy from markdown_it.token import Token
lazy from std.collections import OrderedSequence

FRONT_MATTER: Final = "---"
FRONT_MATTER_ENDS: Final = FrozenOrderedSet("---", "...")
PUNCTUATION: Final = FrozenOrderedSet(".", ",", ";", ":")
LIST_OPENS: Final = FrozenOrderedSet("bullet_list_open", "ordered_list_open")


def parser() -> MarkdownIt:
    return MarkdownIt(
        "commonmark",
        FrozenOrderedDict(("inline_definitions", True)),
    ).enable("table")


PARSER: Final = parser()


def body_start(lines: OrderedSequence[str]) -> int:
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


CODE_BLOCKS: Final = FrozenOrderedSet("fence", "code_block")


def code_lines(token: Token) -> range:
    if token.type not in CODE_BLOCKS or not token.map:
        return range(0)
    first, last = token.map
    return range(first + 1, last + 1)


@final
@record
class Markdown:
    lines: FrozenList[str]
    non_prose: FrozenOrderedSet[int]

    def non_prose_lines(self) -> FrozenOrderedSet[int]:
        return self.non_prose


def parse(text: str) -> Markdown:
    lines = FrozenList.of(text.splitlines())
    start = body_start(lines)
    body = "\n" * start + "\n".join(lines[start:])
    return Markdown(
        lines=lines,
        non_prose=FrozenOrderedSet(
            *range(1, start + 1),
            *(
                line
                for token in PARSER.parse(body)
                for line in code_lines(token)
            ),
        ),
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


def list_item_content(
    tokens: OrderedSequence[Token],
) -> OrderedSequence[Token]:
    match tokens:
        case [opening, *_] if (
            opening.type in LIST_OPENS and opening.markup == ")"
        ):
            return FrozenList()
        case [opening, *_] if opening.type in LIST_OPENS:
            return FrozenList.of(tokens[2:-2])
        case _:
            return tokens


def without_punctuation(
    children: OrderedSequence[Token],
) -> OrderedSequence[Token]:
    match children:
        case [*rest, last] if (
            last.type == "text" and last.content in PUNCTUATION
        ):
            return FrozenList.of(rest)
        case _:
            return children


def link_closes(children: OrderedSequence[Token]) -> bool:
    match children:
        case [_, *inner, closing]:
            return closing.type == "link_close" and all(
                token.type != "link_open" for token in inner
            )
        case _:
            return False


def links_alone(children: OrderedSequence[Token]) -> bool:
    match children:
        case [opening, *_] if opening.type == "link_open":
            return link_closes(without_punctuation(children))
        case _:
            return False


def link_only(line: str) -> bool:
    parsed = PARSER.parse(line.lstrip())
    match list_item_content(FrozenList.of(parsed)):
        case [definition] if definition.type == "definition":
            return True
        case [paragraph, block, _] if paragraph.type == "paragraph_open":
            return bare_url(block.content) or links_alone(
                FrozenList.of(block.children or ())
            )
        case _:
            return False
