from os import environ

from checks.runtime.git import git as command
lazy from checks.runtime.process import ProcessResult


def git(directory: str, *arguments: str) -> ProcessResult:
    return command(environ, *arguments, directory=directory)
