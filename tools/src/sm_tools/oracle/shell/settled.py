from std.result import Ok, Result


def settled[T](found: Result[T, Exception]) -> T:
    match found:
        case Ok(value):
            return value
        case _:
            raise found.error
