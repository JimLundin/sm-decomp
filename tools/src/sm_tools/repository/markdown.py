from dataclasses import dataclass
from typing import cast
lazy from collections.abc import Callable, Generator, Sequence

from markdown_it import MarkdownIt
from markdown_it.rules_inline.backticks import backtick
from markdown_it.rules_inline.image import image
from ordered import FrozenList, FrozenOrderedSet
lazy from markdown_it.rules_inline import StateInline
lazy from markdown_it.token import Token

SOURCE_RANGE = "source_range"
FRONT_MATTER = "---"
FRONT_MATTER_ENDS = FrozenOrderedSet(("---", "..."))
PUNCTUATION = FrozenOrderedSet((".", ",", ";", ":"))


type InlineRule = Callable[[StateInline, bool], bool]


def with_source_offsets(rule: InlineRule) -> InlineRule:
    def located(state: StateInline, silent: bool, /) -> bool:
        start = state.pos
        count = len(state.tokens)
        matched = rule(state, silent)
        if len(state.tokens) > count:
            state.tokens[-1].meta[SOURCE_RANGE] = (start, state.pos)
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
    if not lines or lines[0] != FRONT_MATTER:
        return 0
    return next(
        (
            end + 1
            for end in range(1, len(lines))
            if lines[end] in FRONT_MATTER_ENDS
        ),
        0,
    )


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
                for line in range(token.map[0] + 1, token.map[1] + 1)
            ),
        ))


def block_code_spans(block: Token) -> Generator[CodeSpan]:
    if block.map is None:
        return
    inlines = (
        PARSER.parseInline(block.content)
        if block.type == "html_block"
        else [block]
    )
    for inline in inlines:
        if inline.children:
            yield from inline_code_spans(
                inline.children, inline.content, block.map[0] + 1
            )


def inline_code_spans(
    tokens: Sequence[Token], source: str, first_line: int
) -> Generator[CodeSpan]:
    for token in tokens:
        if token.type not in {"code_inline", "image"}:
            continue
        start, end = cast("tuple[int, int]", token.meta[SOURCE_RANGE])
        line = first_line + source.count("\n", 0, start)
        if token.type == "code_inline":
            following = source[end:].partition("\n")[0]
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


def link_only(line: str) -> bool:
    tokens = PARSER.parse(line.lstrip())
    if tokens and tokens[0].type in {"bullet_list_open", "ordered_list_open"}:
        if tokens[0].markup == ")":
            return False
        tokens = tokens[2:-2]
    match tokens:
        case [definition] if definition.type == "definition":
            return True
        case [paragraph, block, _] if paragraph.type == "paragraph_open":
            pass
        case _:
            return False
    if bare_url(block.content):
        return True
    children = block.children
    if not children or children[0].type != "link_open":
        return False
    if children[-1].type == "text" and children[-1].content in PUNCTUATION:
        children = children[:-1]
    return children[-1].type == "link_close" and all(
        token.type != "link_open" for token in children[1:]
    )
