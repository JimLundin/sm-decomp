lazy from collections.abc import Hashable, Sequence

from std.collections import FrozenOrderedSet


def first_duplicate[T: Hashable](items: Sequence[T]) -> T | None:
    if len(FrozenOrderedSet(items)) == len(items):
        return None
    return next(
        (item for index, item in enumerate(items) if item in items[:index]),
        None,
    )
