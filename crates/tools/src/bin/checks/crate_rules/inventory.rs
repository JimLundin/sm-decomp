use std::collections::{BTreeMap, BTreeSet};

use super::Metadata;

const TABLE_HEADER: &str = "| Crate | Owns | Workspace dependencies |";
const TABLE_DIVIDER: &str = "| --- | --- | --- |";

type Inventory<'a> = BTreeMap<&'a str, BTreeSet<&'a str>>;

fn workspace_inventory(metadata: &Metadata) -> Result<Inventory<'_>, String> {
    let mut members = BTreeMap::new();
    for id in &metadata.workspace_members {
        let package = metadata
            .packages
            .iter()
            .find(|package| package.id == *id)
            .ok_or_else(|| format!("cargo metadata: missing package {id}"))?;
        members.insert(id.as_str(), package.name.as_str());
    }

    let mut inventory = BTreeMap::new();
    for (&id, &name) in &members {
        let node = metadata
            .resolve
            .nodes
            .iter()
            .find(|node| node.id == id)
            .ok_or_else(|| format!("cargo metadata: missing dependency node for {name}"))?;
        let dependencies = node
            .dependencies
            .iter()
            .filter_map(|dep| members.get(dep.as_str()).copied())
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

pub(super) fn findings(metadata: &Metadata, readme: &str) -> Result<Vec<String>, String> {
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
