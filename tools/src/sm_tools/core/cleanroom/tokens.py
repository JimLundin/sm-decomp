from functools import partial
from itertools import accumulate
from typing import Final, final
lazy from collections.abc import Iterator

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
)
from std.record import record

from sm_tools.core.repository.rust import Kind, Token, typed_tokens

CFG_TEST: Final = FrozenList("#", "[", "cfg", "(", "test", ")", "]")
QUOTED: Final = 2


@final
@record
class Jump[T]:
    found: FrozenList[T] = FrozenList()
    resume: int

    def held(self, at: int) -> bool:
        return at < self.resume

    def skipped(self) -> Jump[T]:
        return Jump[T](resume=self.resume)


@final
@record
class Level:
    index: int
    depth: int
    top: str


@final
@record
class Toks:
    by_index: FrozenOrderedDict[int, Token]

    @property
    def size(self) -> int:
        return len(self.by_index)

    def indices(self, start: int = 0, *, end: int | None = None) -> range:
        return range(start, end if end is not None else self.size)

    def get(self, index: int) -> Token | None:
        return self.by_index.get(index)

    def text(self, index: int) -> str:
        token = self.get(index)
        return token.text if token is not None else ""

    def is_kind(self, index: int, *, kind: Kind) -> bool:
        token = self.get(index)
        return token is not None and token.kind == kind

    def word(self, index: int) -> bool:
        return self.is_kind(index, kind=Kind.WORD)

    def punct(self, index: int, *, text: str) -> bool:
        return self.is_kind(index, kind=Kind.PUNCT) and self.text(index) == text

    def opens(self, index: int, *, text: str) -> bool:
        return self.is_kind(index, kind=Kind.OPEN) and self.text(index) == text

    def line(self, index: int) -> int:
        token = self.get(index)
        return token.line if token is not None else 0

    def _stepped(
        self,
        start: int,
        *,
        end: int | None = None,
    ) -> Iterator[Level]:
        first = Level(
            index=start,
            depth=0,
            top=self.text(start) if self.is_kind(start, kind=Kind.OPEN) else "",
        )
        steps = accumulate(
            self.indices(start + 1, end=end),
            partial(level_after, tokens=self),
            initial=first,
        )
        return (
            steps
            if start < (end if end is not None else self.size)
            else iter(())
        )

    def after_group(self, start: int) -> int:
        return next(
            (
                level.index + 1
                for level in self._stepped(start)
                if depth_after(self, level.index, depth=level.depth) == 0
                and self.is_kind(level.index, kind=Kind.CLOSE)
            ),
            self.size,
        )

    def after_item(self, start: int) -> int:
        return next(
            (
                level.index + 1
                for level in self._stepped(start)
                if item_ends(self, level)
            ),
            self.size,
        )

    def levels(self, start: int, *, end: int) -> Iterator[tuple[int, int]]:
        return (
            (level.index, level.depth)
            for level in self._stepped(start, end=end)
        )


def depth_after(tokens: Toks, index: int, *, depth: int) -> int:
    match tokens.get(index):
        case Token(kind=Kind.OPEN):
            return depth + 1
        case Token(kind=Kind.CLOSE):
            return max(depth - 1, 0)
        case _:
            return depth


def level_after(level: Level, index: int, *, tokens: Toks) -> Level:
    depth = depth_after(tokens, level.index, depth=level.depth)
    opened = depth == 0 and tokens.is_kind(index, kind=Kind.OPEN)
    return Level(
        index=index,
        depth=depth,
        top=tokens.text(index) if opened else level.top,
    )


def item_ends(tokens: Toks, level: Level) -> bool:
    depth = depth_after(tokens, level.index, depth=level.depth)
    closed = (
        depth == 0
        and tokens.is_kind(level.index, kind=Kind.CLOSE)
        and level.top == "{"
    )
    return closed or (depth == 0 and tokens.punct(level.index, text=";"))


def toks(src: str) -> Toks:
    tokens = typed_tokens(src)
    return Toks(by_index=FrozenOrderedDict(source=enumerate(tokens)))


def cfg_test_at(tokens: Toks, index: int) -> bool:
    return all(
        tokens.text(index + offset) == text
        for offset, text in enumerate(CFG_TEST)
    )


def attribute_at(tokens: Toks, index: int) -> int | None:
    if tokens.text(index) != "#":
        return None
    match tokens.text(index + 1), tokens.text(index + 2):
        case "[", _:
            return index + 1
        case "!", "[":
            return index + 2
        case _:
            return None


def literal_path(token: Token | None) -> str | None:
    match token:
        case Token(kind=Kind.LIT, text=text):
            body = text.removeprefix("r").strip("#")
        case _:
            return None
    inner = body[1:-1]
    quoted = (
        len(body) >= QUOTED
        and body.startswith('"')
        and body.endswith('"')
        and '"' not in inner
    )
    return inner if quoted else None
