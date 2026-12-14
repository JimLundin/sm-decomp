from os import environ

import checks.runtime.git
lazy from checks.runtime.process import ProcessResult


def git(directory: str, *arguments: str) -> ProcessResult:
    return checks.runtime.git.git(environ, *arguments, directory=directory)
