//! Tests for the UI boundary check: fake dependency graphs, then the real workspace.

use serde_json::json;

use super::*;

/// A fake `cargo metadata` document: `members` are workspace crates, `deps` are `(from, to)`.
/// Crate ids are `<name> 1.0.0`.
fn metadata(members: &[&str], deps: &[(&str, &str)]) -> String {
    let mut names: BTreeSet<&str> = members.iter().copied().collect();
    for (from, to) in deps {
        names.insert(from);
        names.insert(to);
    }
    let id = |n: &str| format!("{n} 1.0.0");
    let packages: Vec<_> = names
        .iter()
        .map(|n| json!({ "id": id(n), "name": n }))
        .collect();
    let nodes: Vec<_> = names
        .iter()
        .map(|n| {
            let deps: Vec<_> = deps
                .iter()
                .filter(|(from, _)| from == n)
                .map(|(_, to)| json!({ "pkg": id(to) }))
                .collect();
            json!({ "id": id(n), "deps": deps })
        })
        .collect();
    json!({
        "packages": packages,
        "workspace_members": members.iter().map(|m| id(m)).collect::<Vec<_>>(),
        "resolve": { "nodes": nodes },
    })
    .to_string()
}

fn policy() -> Policy {
    parse_policy("gui egui\ngui winit\napp leoht-ui").unwrap()
}

/// Violations for a workspace of `members` (the front end is always one) with these edges.
fn run(members: &[&str], deps: &[(&str, &str)]) -> Vec<String> {
    let mut members = members.to_vec();
    if !members.contains(&"leoht-ui") {
        members.push("leoht-ui");
    }
    violations(
        &parse_metadata(&metadata(&members, deps)).unwrap(),
        &policy(),
    )
}

#[test]
fn a_clean_workspace_passes() {
    let found = run(
        &["leoht-core", "leoht-ui-model", "leoht-ui"],
        &[
            ("leoht-ui-model", "leoht-core"),
            ("leoht-core", "serde"),
            ("leoht-ui", "leoht-ui-model"),
            ("leoht-ui", "egui"),
        ],
    );
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn a_direct_dependency_on_a_toolkit_is_caught() {
    let found = run(&["leoht-core"], &[("leoht-core", "egui")]);
    assert_eq!(
        found,
        ["crate `leoht-core` reaches `egui` through leoht-core -> egui"]
    );
}

#[test]
fn an_indirect_dependency_is_caught_and_the_chain_is_shown() {
    let found = run(
        &["leoht-ui-model"],
        &[
            ("leoht-ui-model", "file-dialog"),
            ("file-dialog", "windowing"),
            ("windowing", "winit"),
        ],
    );
    assert_eq!(
        found,
        [
            "crate `leoht-ui-model` reaches `winit` through leoht-ui-model -> file-dialog -> windowing -> winit"
        ]
    );
}

#[test]
fn depending_on_the_front_end_itself_is_caught() {
    let found = run(
        &["leoht-library", "leoht-ui"],
        &[("leoht-library", "leoht-ui")],
    );
    assert_eq!(
        found,
        ["crate `leoht-library` reaches `leoht-ui` through leoht-library -> leoht-ui"]
    );
}

#[test]
fn the_front_end_may_use_toolkits_and_the_model() {
    let found = run(
        &["leoht-ui", "leoht-ui-model"],
        &[
            ("leoht-ui", "egui"),
            ("leoht-ui", "winit"),
            ("leoht-ui", "leoht-ui-model"),
        ],
    );
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn each_offender_is_reported_once_per_toolkit_crate_it_reaches() {
    let found = run(
        &["a", "b"],
        &[("a", "egui"), ("a", "winit"), ("b", "x"), ("x", "winit")],
    );
    assert_eq!(found.len(), 3, "{found:?}");
}

#[test]
fn a_cycle_in_the_graph_does_not_hang_the_check() {
    let found = run(&["a"], &[("a", "b"), ("b", "a"), ("b", "egui")]);
    assert_eq!(found, ["crate `a` reaches `egui` through a -> b -> egui"]);
}

#[test]
fn an_app_entry_that_is_not_a_workspace_crate_is_reported() {
    let graph = parse_metadata(&metadata(&["leoht-core"], &[])).unwrap();
    let found = violations(&graph, &policy());
    assert_eq!(
        found,
        ["`app leoht-ui` in gui-crates.txt is not a workspace crate"]
    );
}

#[test]
fn the_list_file_parses_and_rejects_bad_lines() {
    let policy = parse_policy(include_str!("../gui-crates.txt")).unwrap();
    for name in ["egui", "eframe", "wgpu", "winit"] {
        assert!(policy.gui.contains(name), "{name}");
    }
    assert!(policy.app.contains("leoht-ui"));
    assert!(parse_policy("egui").is_err());
    assert!(parse_policy("gui").is_err());
    assert!(parse_policy("tool egui").is_err());
}

#[test]
fn metadata_without_a_resolve_graph_is_rejected() {
    let no_deps = json!({ "packages": [], "workspace_members": [], "resolve": null });
    assert!(parse_metadata(&no_deps.to_string()).is_err());
    assert!(parse_metadata("not json").is_err());
}

/// The real workspace: the engine, the model, the CLI, xtask and the tests have no toolkit in
/// their closure, and the list is not stale (the front end really does use the toolkit, so a
/// rename of `eframe` would be noticed here instead of silently emptying the check).
#[test]
fn the_real_workspace_obeys_the_rule_and_the_list_still_bites() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits in the workspace");
    let graph = load_graph(root).expect("cargo metadata");
    let policy = parse_policy(include_str!("../gui-crates.txt")).unwrap();
    assert_eq!(violations(&graph, &policy), Vec::<String>::new());

    let reached = reached_from(&graph, "leoht-ui");
    for expected in ["eframe", "egui", "wgpu", "winit"] {
        assert!(
            reached.contains(expected),
            "leoht-ui no longer reaches `{expected}`; update gui-crates.txt"
        );
    }
    // The React + Tauri proof (LM-9): its shell is listed too, so the list still bites for it.
    let reached = reached_from(&graph, "leoht-tauri");
    for expected in ["tauri", "wry", "tao"] {
        assert!(
            reached.contains(expected),
            "leoht-tauri no longer reaches `{expected}`; update gui-crates.txt"
        );
        assert!(
            policy.is_gui(expected),
            "`{expected}` is not listed as a GUI crate"
        );
    }
}

/// The names of every crate `member` reaches, itself included.
fn reached_from<'a>(graph: &'a Graph, member: &str) -> BTreeSet<&'a str> {
    let start = graph
        .members
        .iter()
        .find(|m| graph.names.get(*m).is_some_and(|n| n == member))
        .unwrap_or_else(|| panic!("{member} is a workspace crate"));
    let mut stack = vec![start];
    let mut seen = BTreeSet::new();
    while let Some(id) = stack.pop() {
        if seen.insert(id) {
            stack.extend(graph.edges.get(id).into_iter().flatten());
        }
    }
    seen.iter()
        .filter_map(|id| graph.names.get(*id))
        .map(String::as_str)
        .collect()
}

#[test]
fn a_model_crate_with_a_direct_window_handle_dependency_fails_with_the_real_list() {
    // CodeRabbit on #21: ADR-0010 names `raw-window-handle` and `accesskit*`; the list must too.
    let policy = parse_policy(include_str!("../gui-crates.txt")).unwrap();
    let members = ["leoht-ui-model", "leoht-ui", "leoht-tauri"];
    for toolkit in [
        "raw-window-handle",
        "accesskit",
        "accesskit_macos",
        "accesskit_winit",
    ] {
        let graph = parse_metadata(&metadata(&members, &[("leoht-ui-model", toolkit)])).unwrap();
        assert_eq!(
            violations(&graph, &policy),
            [format!(
                "crate `leoht-ui-model` reaches `{toolkit}` through leoht-ui-model -> {toolkit}"
            )],
            "{toolkit}"
        );
    }
}

#[test]
fn a_prefix_entry_covers_every_crate_that_starts_with_it() {
    let policy = parse_policy("gui accesskit*\napp leoht-ui").unwrap();
    let members = ["leoht-core", "leoht-ui"];
    let graph = parse_metadata(&metadata(
        &members,
        &[
            ("leoht-core", "accesskit_someday"),
            ("leoht-core", "access"),
        ],
    ))
    .unwrap();
    assert_eq!(
        violations(&graph, &policy),
        ["crate `leoht-core` reaches `accesskit_someday` through leoht-core -> accesskit_someday"]
    );
    assert!(
        parse_policy("gui *").is_err(),
        "a bare star would forbid everything"
    );
}
