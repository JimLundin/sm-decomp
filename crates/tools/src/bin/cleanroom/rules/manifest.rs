use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Dep {
    Version(String),
    Table(DepTable),
}

#[derive(Deserialize, Default, Clone)]
pub struct DepTable {
    version: Option<String>,
    features: Option<Vec<String>>,
    package: Option<String>,
    path: Option<String>,
    git: Option<toml::Value>,
    registry: Option<toml::Value>,
    #[serde(rename = "registry-index")]
    registry_index: Option<toml::Value>,
    workspace: Option<bool>,
    #[serde(flatten)]
    other: BTreeMap<String, toml::Value>,
}

impl DepTable {
    fn extra_keys(&self) -> impl Iterator<Item = &String> {
        self.other.keys().filter(|key| *key != "default-features")
    }
}

impl Dep {
    pub fn version(&self) -> Option<String> {
        match self {
            Self::Version(version) => Some(version.clone()),
            Self::Table(table) => table.version.clone(),
        }
    }

    fn table(&self) -> DepTable {
        match self {
            Self::Version(version) => DepTable {
                version: Some(version.clone()),
                ..DepTable::default()
            },
            Self::Table(table) => table.clone(),
        }
    }
}

#[derive(Deserialize)]
struct Package {
    workspace: Option<String>,
}

#[derive(Deserialize)]
struct Target {
    path: Option<String>,
    doctest: Option<toml::Value>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Targets {
    One(Target),
    Many(Vec<Target>),
}

#[derive(Deserialize, Default)]
struct Scope {
    #[serde(default)]
    dependencies: BTreeMap<String, Dep>,
    #[serde(default, rename = "dev-dependencies")]
    dev_dependencies: BTreeMap<String, Dep>,
    #[serde(default, rename = "dev_dependencies")]
    dev_dependencies_underscore: BTreeMap<String, Dep>,
}

#[derive(Deserialize)]
struct Lints {
    workspace: Option<bool>,
}

#[derive(Deserialize)]
struct Manifest {
    package: Option<Package>,
    lints: Option<Lints>,
    lib: Option<Targets>,
    bin: Option<Targets>,
    test: Option<Targets>,
    example: Option<Targets>,
    bench: Option<Targets>,
    #[serde(default)]
    target: BTreeMap<String, Scope>,
    #[serde(flatten)]
    scope: Scope,
}

#[derive(Deserialize, Default)]
pub struct Workspace {
    #[serde(default)]
    pub dependencies: BTreeMap<String, Dep>,
}

#[derive(Deserialize, Default)]
pub struct WorkspaceFile {
    #[serde(default)]
    pub workspace: Workspace,
}

pub struct Approval {
    pub version: String,
    pub kinds: BTreeSet<String>,
    pub features: BTreeSet<String>,
}

pub struct Checked<'a> {
    pub crate_dir: &'a Path,
    pub root: &'a Path,
    pub approved: &'a BTreeMap<String, Approval>,
}

pub fn normal(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::CurDir => {}
            Component::Normal(name) => out.push(name),
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(out)
}

type Findings = Vec<(&'static str, String)>;

fn targets(manifest: &Manifest, out: &mut Findings) {
    if !matches!(
        &manifest.lib,
        Some(Targets::One(Target {
            doctest: Some(toml::Value::Boolean(false)),
            ..
        }))
    ) {
        out.push(("doctest", "no `[lib] doctest = false`".to_owned()));
    }
    for (key, targets) in [
        ("lib", &manifest.lib),
        ("bin", &manifest.bin),
        ("test", &manifest.test),
        ("example", &manifest.example),
        ("bench", &manifest.bench),
    ] {
        let list = match targets {
            Some(Targets::One(t)) => std::slice::from_ref(t),
            Some(Targets::Many(ts)) => ts.as_slice(),
            None => &[],
        };
        for target in list {
            if target
                .doctest
                .as_ref()
                .is_some_and(|d| *d != toml::Value::Boolean(false))
            {
                out.push(("doctest", format!("{key}.doctest is not false")));
            }
            if let Some(path) = target
                .path
                .as_ref()
                .filter(|p| key == "lib" && *p != "src/lib.rs")
            {
                out.push(("doctest", format!("lib.path {path} is not src/lib.rs")));
            }
        }
    }
}

fn resolve(name: &str, dep: &Dep, workspace: &Workspace, out: &mut Findings) -> Option<DepTable> {
    let mut table = dep.table();
    let Some(inherit) = table.workspace else {
        return Some(table);
    };
    let Some(inherited) = workspace.dependencies.get(name).filter(|_| inherit) else {
        out.push((
            "dep-workspace",
            format!("{name}: missing workspace dependency"),
        ));
        return None;
    };
    let overridden = table.version.is_some()
        || table.package.is_some()
        || table.path.is_some()
        || table.git.is_some()
        || table.registry.is_some()
        || table.registry_index.is_some()
        || table.extra_keys().next().is_some();
    if overridden {
        out.push((
            "dep-registry",
            format!("{name}: invalid override on an inherited dependency"),
        ));
        return None;
    }
    let extra = table.features.take().unwrap_or_default();
    let mut definition = inherited.table();
    definition
        .features
        .get_or_insert_with(Vec::new)
        .extend(extra);
    Some(definition)
}

impl Checked<'_> {
    pub fn check(&self, manifest: &str, workspace: &str) -> Findings {
        let mut out = Vec::new();
        let parsed = toml::from_str::<Manifest>(manifest)
            .map_err(|e| e.to_string())
            .and_then(|m| {
                toml::from_str::<WorkspaceFile>(workspace)
                    .map(|w| (m, w.workspace))
                    .map_err(|e| e.to_string())
            });
        match parsed {
            Ok((manifest, workspace)) => self.manifest(&manifest, &workspace, &mut out),
            Err(e) => out.push((
                "manifest",
                format!("invalid manifest or dependency policy: {e}"),
            )),
        }
        out
    }

    fn manifest(&self, manifest: &Manifest, workspace: &Workspace, out: &mut Findings) {
        let elsewhere = manifest
            .package
            .as_ref()
            .and_then(|package| package.workspace.as_ref())
            .is_some_and(|w| normal(&self.crate_dir.join(w)).as_deref() != Some(self.root));
        if elsewhere {
            out.push((
                "dep-workspace",
                "package selects another workspace".to_owned(),
            ));
        }
        if manifest.lints.as_ref().and_then(|l| l.workspace) != Some(true) {
            out.push(("lints-key", "no `[lints] workspace = true`".to_owned()));
        }
        targets(manifest, out);
        for scope in std::iter::once(&manifest.scope).chain(manifest.target.values()) {
            for (deps, kind) in [
                (&scope.dependencies, "normal"),
                (&scope.dev_dependencies, "dev"),
                (&scope.dev_dependencies_underscore, "dev"),
            ] {
                for (name, dep) in deps {
                    self.dependency(name, dep, kind, workspace, out);
                }
            }
        }
    }

    fn dependency(
        &self,
        name: &str,
        dep: &Dep,
        kind: &str,
        workspace: &Workspace,
        out: &mut Findings,
    ) {
        let Some(table) = resolve(name, dep, workspace, out) else {
            return;
        };
        if table.git.is_some() || table.registry.is_some() || table.registry_index.is_some() {
            out.push((
                "dep-git",
                format!("{name}: git or alternate-registry dependency"),
            ));
            return;
        }
        if table.path.is_some() {
            return;
        }
        let package = table.package.as_deref().unwrap_or(name);
        let Some(approval) = self.approved.get(package) else {
            out.push((
                "dep-registry",
                format!("{name}: {package} is not in allowed_deps.txt"),
            ));
            return;
        };
        if table.version.as_deref() != Some(approval.version.as_str())
            || !approval.kinds.contains(kind)
        {
            out.push((
                "dep-registry",
                format!("{name}: {kind} dependency requires approval at its exact version"),
            ));
        }
        for key in table.extra_keys() {
            out.push((
                "dep-registry",
                format!("{name}: the key `{key}` is not allowed on a registry dependency"),
            ));
        }
        for feature in table.features.iter().flatten() {
            if !approval.features.contains(feature) {
                out.push((
                    "dep-registry",
                    format!("{name}: feature `{feature}` is not in allowed_deps.txt"),
                ));
            }
        }
    }
}
