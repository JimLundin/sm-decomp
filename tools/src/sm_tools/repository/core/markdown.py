from dataclasses import dataclass
from typing import Final, final
lazy from collections.abc import Sequence

from markdown_it import MarkdownIt
from std.collections import FrozenList, FrozenOrderedSet
lazy from markdown_it.token import Token

FRONT_MATTER: Final = "---"
FRONT_MATTER_ENDS: Final = FrozenOrderedSet(("---", "..."))
PUNCTUATION: Final = FrozenOrderedSet((".", ",", ";", ":"))
LIST_OPENS: Final = FrozenOrderedSet(("bullet_list_open", "ordered_list_open"))


def parser() -> MarkdownIt:
    markdown = MarkdownIt("commonmark", {"inline_definitions": True})
    _ = markdown.enable("table")
    return markdown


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


@final
@dataclass(frozen=True, slots=True)
class Markdown:
    lines: FrozenList[str]
    tokens: FrozenList[Token]
    front_matter: int

    def non_prose_lines(self) -> FrozenOrderedSet[int]:
        return FrozenOrderedSet((
            *range(1, self.front_matter + 1),
            *(
                line
                for token in self.tokens
                if token.type in {"fence", "code_block"} and token.map
                for first, last in (token.map,)
                for line in range(first + 1, last + 1)
            ),
        ))


def parse(text: str) -> Markdown:
    lines = FrozenList(text.splitlines())
    start = body_start(lines)
    body = "\n" * start + "\n".join(lines[start:])
    return Markdown(lines, FrozenList(PARSER.parse(body)), start)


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
