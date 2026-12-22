lazy from collections.abc import Iterable

from std.collections import duplicates


def first_duplicate[T](items: Iterable[T]) -> T | None:
    match duplicates(items, at_most=1):
        case [repeated]:
            return repeated
        case _:
            return None
