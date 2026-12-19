lazy import pytest


def pytest_addoption(pluginmanager: pytest.PytestPluginManager) -> None:
    if not pluginmanager.hasplugin("standards_hypothesis_runner"):
        pluginmanager.import_plugin(
            "standards_python.languages.hypothesis_plugin.standards_hypothesis_runner"
        )
