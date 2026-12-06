from dataclasses import dataclass
from typing import cast
lazy from collections.abc import Callable, Generator, Sequence

from markdown_it import MarkdownIt
from markdown_it.rules_inline.backticks import backtick
from markdown_it.rules_inline.image import image
from ordered.types import FrozenList, FrozenOrderedSet
lazy from markdown_it.rules_inline import StateInline
lazy from markdown_it.token import Token

SOURCE_RANGE = "source_range"
FRONT_MATTER = "---"
FRONT_MATTER_ENDS = FrozenOrderedSet(("---", "..."))
PUNCTUATION = FrozenOrderedSet((".", ",", ";", ":"))
LIST_OPENS = FrozenOrderedSet(("bullet_list_open", "ordered_list_open"))


type InlineRule = Callable[[StateInline, bool], bool]


def with_source_offsets(rule: InlineRule) -> InlineRule:
    def located(state: StateInline, silent: bool, /) -> bool:
        start = state.pos
        count = len(state.tokens)
        matched = rule(state, silent)
        if len(state.tokens) > count:
            *_, last = state.tokens
            last.meta.update({SOURCE_RANGE: (start, state.pos)})
        return matched

    return located


def parser() -> MarkdownIt:
    markdown = MarkdownIt("commonmark", {"inline_definitions": True})
    _ = markdown.enable("table")
    markdown.inline.ruler.at("backticks", with_source_offsets(backtick))
    markdown.inline.ruler.at("image", with_source_offsets(image))
    return markdown


PARSER = parser()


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


@dataclass(frozen=True, slots=True)
class CodeSpan:
    line: int
    text: str
    following: str


@dataclass(frozen=True, slots=True)
class Markdown:
    lines: FrozenList[str]
    tokens: FrozenList[Token]
    front_matter: int

    def code_spans(self) -> FrozenList[CodeSpan]:
        return FrozenList(
            span for block in self.tokens for span in block_code_spans(block)
        )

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


def block_code_spans(block: Token) -> Generator[CodeSpan]:
    if block.map is None:
        return
    first, _ = block.map
    inlines = (
        PARSER.parseInline(block.content)
        if block.type == "html_block"
        else [block]
    )
    for inline in inlines:
        if inline.children:
            yield from inline_code_spans(
                inline.children, inline.content, first + 1
            )


def inline_code_spans(
    tokens: Sequence[Token], source: str, first_line: int
) -> Generator[CodeSpan]:
    for token in tokens:
        if token.type not in {"code_inline", "image"}:
            continue
        start, end = cast("tuple[int, int]", token.meta.get(SOURCE_RANGE))
        line = first_line + source.count("\n", 0, start)
        if token.type == "code_inline":
            following, _, _ = source[end:].partition("\n")
            yield CodeSpan(line, token.content, following)
        elif token.children:
            yield from inline_code_spans(token.children, token.content, line)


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
