from dataclasses import dataclass
lazy from collections.abc import Iterator, Mapping

from std.collections import FrozenList

from sm_tools.repository.core.rust import Kind, Token, typed_tokens

CFG_TEST = FrozenList(("#", "[", "cfg", "(", "test", ")", "]"))
QUOTED = 2


@dataclass(frozen=True, slots=True)
class Toks:
    by_index: Mapping[int, Token]

    @property
    def size(self) -> int:
        return len(self.by_index)

    def indices(self, start: int = 0, end: int | None = None) -> range:
        return range(start, end if end is not None else self.size)

    def get(self, index: int) -> Token | None:
        return self.by_index.get(index)

    def text(self, index: int) -> str:
        token = self.get(index)
        return token.text if token is not None else ""

    def kind(self, index: int) -> Kind | None:
        token = self.get(index)
        return token.kind if token is not None else None

    def is_kind(self, index: int, kind: Kind) -> bool:
        return self.kind(index) == kind

    def word(self, index: int) -> bool:
        return self.is_kind(index, Kind.WORD)

    def punct(self, index: int, text: str) -> bool:
        return self.is_kind(index, Kind.PUNCT) and self.text(index) == text

    def opens(self, index: int, text: str) -> bool:
        return self.is_kind(index, Kind.OPEN) and self.text(index) == text

    def line(self, index: int) -> int:
        token = self.get(index)
        return token.line if token is not None else 0

    def depth_after(self, index: int, depth: int) -> int:
        match self.kind(index):
            case Kind.OPEN:
                return depth + 1
            case Kind.CLOSE:
                return max(depth - 1, 0)
            case _:
                return depth

    def after_group(self, start: int) -> int:
        depth = 0
        for index in self.indices(start):
            depth = self.depth_after(index, depth)
            if depth == 0 and self.is_kind(index, Kind.CLOSE):
                return index + 1
        return self.size

    def item_ends(self, index: int, depth: int, top: str) -> bool:
        closed = depth == 0 and self.is_kind(index, Kind.CLOSE) and top == "{"
        return closed or (depth == 0 and self.punct(index, ";"))

    def after_item(self, start: int) -> int:
        depth = 0
        top = ""
        for index in self.indices(start):
            if depth == 0 and self.is_kind(index, Kind.OPEN):
                top = self.text(index)
            depth = self.depth_after(index, depth)
            if self.item_ends(index, depth, top):
                return index + 1
        return self.size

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

    def levels(self, start: int, end: int) -> Iterator[tuple[int, int]]:
        depth = 0
        for index in self.indices(start, end):
            yield index, depth
            depth = self.depth_after(index, depth)


def toks(src: str) -> Toks:
    return Toks(dict(enumerate(typed_tokens(src))))


def literal_path(token: Token | None) -> str | None:
    if token is None or token.kind != Kind.LIT:
        return None
    body = token.text.removeprefix("r").strip("#")
    inner = body[1:-1]
    quoted = (
        len(body) >= QUOTED
        and body.startswith('"')
        and body.endswith('"')
        and '"' not in inner
    )
    return inner if quoted else None
