lazy from pytest import PytestPluginManager


def pytest_addoption(pluginmanager: PytestPluginManager) -> None:
    if not pluginmanager.hasplugin("standards_hypothesis_runner"):
        pluginmanager.import_plugin(
            "standards_python.languages.hypothesis_plugin.standards_hypothesis_runner"
        )
