lazy from collections.abc import Iterable

from std.consumers import duplicated


def first_duplicate[T](items: Iterable[T]) -> T | None:
    match duplicated(at_most=1).reduced(items):
        case [repeated]:
            return repeated
        case _:
            return None
