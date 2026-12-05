//! `cargo xtask check-ui-boundary`: the engine and the UI model never depend on a GUI toolkit
//! (ADR-0010, FR-MAC-09).
//!
//! The rule is read from `xtask/gui-crates.txt`: a list of third-party GUI crates (`gui <name>`)
//! and of the workspace crates allowed to use them (`app <name>`, the front end). Every other
//! workspace crate must not reach any of those, nor an `app` crate, through any chain of
//! dependencies: normal, build or dev, for any target and with all features on. The input is
//! `cargo metadata`, so the whole resolved closure is checked, not just direct dependencies.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::Value;

/// What the list file says.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Policy {
    /// Third-party GUI crates nobody outside the front end may reach.
    pub gui: BTreeSet<String>,
    /// Name prefixes (`gui accesskit*` in the file): every crate whose name starts with one is a
    /// GUI crate too, so a family's next crate is caught without editing the list.
    pub gui_prefixes: BTreeSet<String>,
    /// Workspace crates that make up the front end; they may use the GUI crates.
    pub app: BTreeSet<String>,
}

impl Policy {
    /// True if `name` is a listed GUI crate, by exact name or by prefix.
    #[must_use]
    pub fn is_gui(&self, name: &str) -> bool {
        self.gui.contains(name)
            || self
                .gui_prefixes
                .iter()
                .any(|p| name.starts_with(p.as_str()))
    }
}

/// Parses `gui-crates.txt`.
pub fn parse_policy(text: &str) -> Result<Policy> {
    let mut policy = Policy::default();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match line.split_once(' ') {
            Some(("gui", name)) if !name.trim().trim_end_matches('*').is_empty() => {
                let name = name.trim();
                match name.strip_suffix('*') {
                    Some(prefix) => policy.gui_prefixes.insert(prefix.to_owned()),
                    None => policy.gui.insert(name.to_owned()),
                }
            }
            Some(("app", name)) if !name.trim().is_empty() => {
                policy.app.insert(name.trim().to_owned())
            }
            _ => bail!(
                "gui-crates.txt line {}: expected `gui <crate>`, `gui <prefix>*` or `app <workspace crate>`",
                n + 1
            ),
        };
    }
    Ok(policy)
}

/// The resolved dependency graph of the workspace, reduced to what the check needs.
#[derive(Debug, Default)]
pub struct Graph {
    /// Package id to crate name.
    names: HashMap<String, String>,
    /// Package id to the ids it depends on (all kinds).
    edges: HashMap<String, Vec<String>>,
    /// Ids of the workspace's own crates.
    members: Vec<String>,
}

impl Graph {
    /// The crate name for a package id (the id itself if unknown).
    fn name<'a>(&'a self, id: &'a str) -> &'a str {
        self.names.get(id).map_or(id, String::as_str)
    }
}

/// Reads the part of `cargo metadata --format-version 1` output that the check uses.
pub fn parse_metadata(json: &str) -> Result<Graph> {
    let root: Value = serde_json::from_str(json).context("cargo metadata output is not JSON")?;
    let text = |v: &Value| v.as_str().map(str::to_owned);
    let mut graph = Graph::default();
    for package in root["packages"].as_array().context("no `packages`")? {
        let (Some(id), Some(name)) = (text(&package["id"]), text(&package["name"])) else {
            bail!("a package has no id or name");
        };
        graph.names.insert(id, name);
    }
    graph.members = root["workspace_members"]
        .as_array()
        .context("no `workspace_members`")?
        .iter()
        .filter_map(text)
        .collect();
    for node in root["resolve"]["nodes"]
        .as_array()
        .context("no `resolve` graph (was `--no-deps` used?)")?
    {
        let Some(id) = text(&node["id"]) else {
            bail!("a resolve node has no id");
        };
        let deps = node["deps"]
            .as_array()
            .map(|deps| deps.iter().filter_map(|d| text(&d["pkg"])).collect())
            .unwrap_or_default();
        graph.edges.insert(id, deps);
    }
    Ok(graph)
}

/// Every way a workspace crate outside the front end reaches a forbidden crate, one line each:
/// ``crate `leoht-core` reaches `egui` through leoht-core -> foo -> egui``.
///
/// Also reports `app` entries that are not workspace crates (a typo would otherwise switch the
/// check off for that crate without anyone noticing).
pub fn violations(graph: &Graph, policy: &Policy) -> Vec<String> {
    let member_names: BTreeSet<&str> = graph.members.iter().map(|m| graph.name(m)).collect();
    let mut found: Vec<String> = policy
        .app
        .iter()
        .filter(|a| !member_names.contains(a.as_str()))
        .map(|a| format!("`app {a}` in gui-crates.txt is not a workspace crate"))
        .collect();

    let forbidden = |n: &str| policy.is_gui(n) || policy.app.contains(n);
    for member in &graph.members {
        if policy.app.contains(graph.name(member)) {
            continue;
        }
        // Breadth first, remembering how each crate was reached, so the report shows the
        // shortest chain from the offending crate to the toolkit.
        let mut parent: BTreeMap<&String, &String> = BTreeMap::new();
        let mut queue = VecDeque::from([member]);
        let mut seen = BTreeSet::from([member]);
        let mut hits = Vec::new();
        while let Some(id) = queue.pop_front() {
            for next in graph.edges.get(id).into_iter().flatten() {
                if seen.insert(next) {
                    parent.insert(next, id);
                    if forbidden(graph.name(next)) {
                        hits.push(next);
                    }
                    queue.push_back(next);
                }
            }
        }
        for hit in hits {
            let mut chain = vec![graph.name(hit)];
            let mut at = hit;
            while let Some(&up) = parent.get(at) {
                chain.push(graph.name(up));
                at = up;
            }
            chain.reverse();
            found.push(format!(
                "crate `{}` reaches `{}` through {}",
                graph.name(member),
                graph.name(hit),
                chain.join(" -> ")
            ));
        }
    }
    found
}

/// Runs the check on the real workspace.
pub fn check(root: &Path) -> Result<()> {
    let policy = parse_policy(&std::fs::read_to_string(root.join("xtask/gui-crates.txt"))?)?;
    let graph = load_graph(root)?;
    let problems = violations(&graph, &policy);
    if problems.is_empty() {
        let checked = graph.members.len() - policy.app.len();
        println!(
            "ui boundary: {checked} workspace crates, none reaches a GUI crate ({} names and {} \
             prefixes listed)",
            policy.gui.len(),
            policy.gui_prefixes.len()
        );
        return Ok(());
    }
    for p in &problems {
        eprintln!("ui boundary: {p}");
    }
    bail!("the engine and the UI model must not depend on a GUI toolkit (ADR-0010)")
}

/// Asks cargo for the resolved graph of the workspace in `root`.
pub fn load_graph(root: &Path) -> Result<Graph> {
    let out = Command::new("cargo")
        .current_dir(root)
        .args(["metadata", "--format-version", "1", "--all-features"])
        .output()
        .context("running cargo metadata")?;
    if !out.status.success() {
        bail!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    parse_metadata(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(test)]
#[path = "ui_boundary_tests.rs"]
mod tests;
