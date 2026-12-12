from itertools import accumulate
from typing import Final, final
lazy from collections.abc import Iterator, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict
from std.record import record

from sm_tools.repository.core.rust import Kind, Token, typed_tokens

CFG_TEST: Final = FrozenList(("#", "[", "cfg", "(", "test", ")", "]"))
QUOTED: Final = 2


@final
@record
class Jump[T]:
    found: Sequence[T]
    resume: int

    def held(self, at: int) -> bool:
        return at < self.resume

    def skipped(self) -> Jump[T]:
        return Jump[T](found=(), resume=self.resume)


@final
@record
class Level:
    index: int
    depth: int
    top: str


@final
@record
class Toks:
    by_index: Mapping[int, Token]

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

    def kind(self, index: int) -> Kind | None:
        token = self.get(index)
        return token.kind if token is not None else None

    def is_kind(self, index: int, *, kind: Kind) -> bool:
        return self.kind(index) == kind

    def word(self, index: int) -> bool:
        return self.is_kind(index, kind=Kind.WORD)

    def punct(self, index: int, *, text: str) -> bool:
        return self.is_kind(index, kind=Kind.PUNCT) and self.text(index) == text

    def opens(self, index: int, *, text: str) -> bool:
        return self.is_kind(index, kind=Kind.OPEN) and self.text(index) == text

    def line(self, index: int) -> int:
        token = self.get(index)
        return token.line if token is not None else 0

    def depth_after(self, index: int, *, depth: int) -> int:
        match self.kind(index):
            case Kind.OPEN:
                return depth + 1
            case Kind.CLOSE:
                return max(depth - 1, 0)
            case _:
                return depth

    def level_after(self, level: Level, *, index: int) -> Level:
        depth = self.depth_after(level.index, depth=level.depth)
        opened = depth == 0 and self.is_kind(index, kind=Kind.OPEN)
        return Level(
            index=index,
            depth=depth,
            top=self.text(index) if opened else level.top,
        )

    def stepped(self, start: int, *, end: int | None = None) -> Iterator[Level]:
        first = Level(
            index=start,
            depth=0,
            top=self.text(start) if self.is_kind(start, kind=Kind.OPEN) else "",
        )
        steps = accumulate(
            self.indices(start + 1, end=end),
            lambda level, index: self.level_after(level, index=index),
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
                for level in self.stepped(start)
                if self.depth_after(level.index, depth=level.depth) == 0
                and self.is_kind(level.index, kind=Kind.CLOSE)
            ),
            self.size,
        )

    def item_ends(self, level: Level) -> bool:
        depth = self.depth_after(level.index, depth=level.depth)
        closed = (
            depth == 0
            and self.is_kind(level.index, kind=Kind.CLOSE)
            and level.top == "{"
        )
        return closed or (depth == 0 and self.punct(level.index, text=";"))

    def after_item(self, start: int) -> int:
        return next(
            (
                level.index + 1
                for level in self.stepped(start)
                if self.item_ends(level)
            ),
            self.size,
        )

    def cfg_test_at(self, index: int) -> bool:
        return all(
            self.text(index + offset) == text
            for offset, text in enumerate(CFG_TEST)
        )

    def attribute_at(self, index: int) -> int | None:
        if self.text(index) != "#":
            return None
        match self.text(index + 1), self.text(index + 2):
            case "[", _:
                return index + 1
            case "!", "[":
                return index + 2
            case _:
                return None

    def levels(self, start: int, *, end: int) -> Iterator[tuple[int, int]]:
        return (
            (level.index, level.depth) for level in self.stepped(start, end=end)
        )


def toks(src: str) -> Toks:
    return Toks(by_index=FrozenOrderedDict(enumerate(typed_tokens(src))))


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
