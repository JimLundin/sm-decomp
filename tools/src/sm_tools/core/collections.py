lazy from collections.abc import Iterable

from std.collections import duplicates


def first_duplicate[T](items: Iterable[T]) -> T | None:
    return next(iter(duplicates(items)), None)
