from collections.abc import Iterator, Mapping

from checks.core.comments import Source
from checks.core.exceptions import Exceptions, Issue

def comment_issues(
    language: str, sources: Mapping[str, Source], exceptions: Exceptions
) -> Iterator[Issue]: ...
def file_issues(
    language: str, file: str, source: Source
) -> Iterator[Issue]: ...
