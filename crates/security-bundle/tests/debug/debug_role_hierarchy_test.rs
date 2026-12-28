//! Port of `Tests/Debug/DebugRoleHierarchyTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/Debug/DebugRoleHierarchyTest.php

use php2rs_rustfony_security_bundle::debug::DebugRoleHierarchy;
use php2rs_rustfony_security_bundle::debug::debug_role_hierarchy::RoleTree;

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

fn hierarchy(entries: &[(&str, &[&str])]) -> DebugRoleHierarchy {
    DebugRoleHierarchy::new(
        entries
            .iter()
            .map(|(role, children)| ((*role).to_owned(), strings(children)))
            .collect(),
    )
}

/// `[$role => $inherited, ...]`.
fn tree<const N: usize>(roles: [(&str, RoleTree); N]) -> RoleTree {
    RoleTree(
        roles
            .into_iter()
            .map(|(role, inherited)| (role.to_owned(), inherited))
            .collect(),
    )
}

/// `[$role => []]`.
fn leaf(role: &str) -> RoleTree {
    tree([(role, RoleTree::default())])
}

#[test]
fn testBuildHierarchy() {
    let debug_role_hierarchy =
        hierarchy(&[("ROLE_FOO", &["ROLE_BAR"]), ("ROLE_FOO_BAR", &["ROLE_BAZ"])]);

    assert_ne!(0, debug_role_hierarchy.get_map().len());
    assert_eq!(
        tree([
            ("ROLE_FOO", leaf("ROLE_BAR")),
            ("ROLE_FOO_BAR", leaf("ROLE_BAZ")),
        ]),
        debug_role_hierarchy.get_hierarchy(&[])
    );
}

#[test]
fn testSharedInheritedRoleAppearsInBothBranches() {
    let hierarchy = hierarchy(&[
        ("ROLE_ADMIN", &["ROLE_EDITOR", "ROLE_REVIEWER"]),
        ("ROLE_EDITOR", &["ROLE_USER"]),
        ("ROLE_REVIEWER", &["ROLE_USER"]),
        ("ROLE_USER", &["ROLE_ADMIN"]),
    ]);

    assert_eq!(
        tree([(
            "ROLE_ADMIN",
            tree([
                ("ROLE_EDITOR", leaf("ROLE_USER")),
                ("ROLE_REVIEWER", leaf("ROLE_USER")),
            ])
        )]),
        hierarchy.get_hierarchy(&strings(&["ROLE_ADMIN"]))
    );
}

#[test]
fn testBuildHierarchyWithPlaceholders() {
    let debug_role_hierarchy = hierarchy(&[
        ("ROLE_FOOBAR", &["ROLE_QUX"]),
        ("ROLE_FOO_*", &["ROLE_FOOBAR"]),
        ("ROLE_BAR_*", &["ROLE_BAR_FOO"]),
        ("ROLE_BAZ_*", &["ROLE_FOO_BAR"]),
    ]);

    for placeholder in ["ROLE_FOO_*", "ROLE_BAR_*", "ROLE_BAZ_*"] {
        assert!(debug_role_hierarchy.is_placeholder(placeholder));
    }
    assert!(!debug_role_hierarchy.is_placeholder("ROLE_FOOBAR"));

    // Test full hierarchy tree
    let foo = || tree([("ROLE_FOO_*", tree([("ROLE_FOOBAR", leaf("ROLE_QUX"))]))]);
    let baz = || tree([("ROLE_BAZ_*", tree([("ROLE_FOO_BAR", foo())]))]);
    let mut expected = leaf("ROLE_QUX");
    expected = tree([("ROLE_FOOBAR", expected)]);
    expected.0.extend(foo().0);
    expected
        .0
        .extend(tree([("ROLE_BAR_*", leaf("ROLE_BAR_FOO"))]).0);
    expected.0.extend(baz().0);
    assert_eq!(expected, debug_role_hierarchy.get_hierarchy(&[]));

    // Test hierarchy tree for given roles
    assert_eq!(
        tree([("ROLE_BAZ_A", baz()), ("ROLE_FOO_A", foo())]),
        debug_role_hierarchy.get_hierarchy(&strings(&["ROLE_BAZ_A", "ROLE_FOO_A"]))
    );
}
