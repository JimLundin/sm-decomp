import re
from typing import Final

SPECS: Final = "docs/behaviours"
RESEARCH: Final = f"{SPECS}/research"
PAGE: Final = re.compile(rf"{SPECS}/([a-z][a-z0-9-]*)/[a-z][a-z0-9-]*\.md")


def is_spec(page_name: str) -> bool:
    page = PAGE.fullmatch(page_name)
    return page is not None and page[1] not in {"cleanroom", "research"}
