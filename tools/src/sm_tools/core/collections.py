lazy from collections.abc import Hashable, Iterable


def first_duplicate[T: Hashable](items: Iterable[T]) -> T | None:
    seen: set[T] = set()
    for item in items:
        if item in seen:
            return item
        seen.add(item)
    return None
