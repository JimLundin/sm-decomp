use std::collections::{BTreeMap, BTreeSet};

use super::Json;

const TABLE_HEADER: &str = "| Crate | Owns | Workspace dependencies |";
const TABLE_DIVIDER: &str = "| --- | --- | --- |";

type Inventory<'a> = BTreeMap<&'a str, BTreeSet<&'a str>>;

fn metadata_list<'a>(object: &'a Json, field: &str) -> Result<&'a [Json], String> {
    match object.get(field) {
        Some(Json::List(items)) => Ok(items),
        _ => Err(format!("cargo metadata: missing {field} list")),
    }
}

fn metadata_text<'a>(object: &'a Json, field: &str) -> Result<&'a str, String> {
    object
        .get(field)
        .and_then(Json::text)
        .ok_or_else(|| format!("cargo metadata: missing {field} text"))
}

fn workspace_inventory(metadata: &Json) -> Result<Inventory<'_>, String> {
    let mut members = BTreeMap::new();
    let packages = metadata_list(metadata, "packages")?;
    for member in metadata_list(metadata, "workspace_members")? {
        let id = member
            .text()
            .ok_or("cargo metadata: invalid workspace member")?;
        let package = packages
            .iter()
            .find(|package| package.get("id").and_then(Json::text) == Some(id))
            .ok_or_else(|| format!("cargo metadata: missing package {id}"))?;
        members.insert(id, metadata_text(package, "name")?);
    }

    let resolve = metadata
        .get("resolve")
        .ok_or("cargo metadata: missing resolve")?;
    let nodes = metadata_list(resolve, "nodes")?;
    let mut inventory = BTreeMap::new();
    for (&id, &name) in &members {
        let node = nodes
            .iter()
            .find(|node| node.get("id").and_then(Json::text) == Some(id))
            .ok_or_else(|| format!("cargo metadata: missing dependency node for {name}"))?;
        let dependencies = metadata_list(node, "dependencies")?
            .iter()
            .filter_map(|dep| members.get(dep.text()?).copied())
            .collect();
        inventory.insert(name, dependencies);
    }
    Ok(inventory)
}

fn crate_name(cell: &str) -> Result<&str, String> {
    cell.trim()
        .strip_prefix('`')
        .and_then(|name| name.strip_suffix('`'))
        .filter(|name| !name.is_empty() && !name.contains(['`', '|']))
        .ok_or_else(|| format!("crates/README.md: invalid crate name {cell}"))
}

fn readme_inventory(readme: &str) -> Result<Inventory<'_>, String> {
    let mut lines = readme.lines().skip_while(|line| *line != TABLE_HEADER);
    if lines.next().is_none() || lines.next() != Some(TABLE_DIVIDER) {
        return Err("crates/README.md: missing crate table".into());
    }
    let mut inventory = BTreeMap::new();
    for line in lines.take_while(|line| line.starts_with('|')) {
        let row = line
            .strip_prefix('|')
            .and_then(|line| line.strip_suffix('|'))
            .ok_or_else(|| format!("crates/README.md: invalid crate row {line}"))?;
        let (name, rest) = row
            .split_once('|')
            .ok_or_else(|| format!("crates/README.md: invalid crate row {line}"))?;
        let name = crate_name(name)?;
        let (_, dependencies) = rest
            .split_once('|')
            .ok_or_else(|| format!("crates/README.md: missing dependency column for {name}"))?;
        let mut listed = BTreeSet::new();
        if dependencies.trim() != "none" {
            for dependency in dependencies.split(',') {
                let dependency = crate_name(dependency)?;
                if !listed.insert(dependency) {
                    return Err(format!("crates/README.md: {name} lists {dependency} twice"));
                }
            }
        }
        if inventory.insert(name, listed).is_some() {
            return Err(format!("crates/README.md: duplicate row for {name}"));
        }
    }
    Ok(inventory)
}

pub(super) fn findings(metadata: &Json, readme: &str) -> Result<Vec<String>, String> {
    let expected = workspace_inventory(metadata)?;
    let mut documented = readme_inventory(readme)?;
    let mut findings = Vec::new();
    for (name, dependencies) in expected {
        let Some(listed) = documented.remove(name) else {
            findings.push(format!("crates/README.md: missing row for {name}"));
            continue;
        };
        for dependency in dependencies.difference(&listed) {
            findings.push(format!("crates/README.md: {name} is missing {dependency}"));
        }
        for dependency in listed.difference(&dependencies) {
            findings.push(format!(
                "crates/README.md: {name} has stale dependency {dependency}"
            ));
        }
    }
    for name in documented.keys() {
        findings.push(format!("crates/README.md: stale row for {name}"));
    }
    Ok(findings)
}
