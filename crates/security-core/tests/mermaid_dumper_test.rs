//! Port of the upstream test `Tests/Dumper/MermaidDumperTest.php`.
//!
//! Upstream: symfony/security-core Tests/Dumper/MermaidDumperTest.php

use rstest::rstest;
use symfony_security_core::dumper::{MermaidDirection, MermaidDumper};
use symfony_security_core::role::RoleHierarchy;

/// `new RoleHierarchy($hierarchy)`.
fn hierarchy(roles: &[(&str, &[&str])]) -> RoleHierarchy {
    RoleHierarchy::new(
        roles
            .iter()
            .map(|(parent, children)| {
                (
                    (*parent).to_owned(),
                    children.iter().map(|c| (*c).to_owned()).collect(),
                )
            })
            .collect(),
    )
}

/// `(new MermaidDumper())->dump($roleHierarchy)`.
fn dump(roles: &[(&str, &[&str])]) -> String {
    MermaidDumper::new().dump(&hierarchy(roles), MermaidDirection::default())
}

/// A heredoc with its closing indentation removed.
fn heredoc(lines: &[&str]) -> String {
    lines.join("\n")
}

#[test]
fn testDumpSimpleHierarchy() {
    let output = dump(&[
        ("ROLE_ADMIN", &["ROLE_USER"]),
        (
            "ROLE_SUPER_ADMIN",
            &["ROLE_ADMIN", "ROLE_ALLOWED_TO_SWITCH"],
        ),
    ]);

    for expected in [
        "graph TB",
        "ROLE_ADMIN",
        "ROLE_USER",
        "ROLE_SUPER_ADMIN",
        "ROLE_ADMIN --> ROLE_USER",
        "ROLE_SUPER_ADMIN --> ROLE_ADMIN",
        "ROLE_SUPER_ADMIN --> ROLE_ALLOWED_TO_SWITCH",
    ] {
        assert!(output.contains(expected), "{expected} in {output}");
    }
}

#[test]
fn testDumpWithDirection() {
    let output = MermaidDumper::new().dump(
        &hierarchy(&[("ROLE_ADMIN", &["ROLE_USER"])]),
        MermaidDirection::LeftToRight,
    );

    assert!(output.contains("graph LR"));
}

#[test]
fn testDumpEmptyHierarchy() {
    let output = dump(&[]);

    assert!(output.contains("graph TB"));
    assert!(output.contains("classDef default fill:#e1f5fe;"));
}

#[test]
fn testDumpComplexHierarchy() {
    let output = dump(&[
        (
            "ROLE_SUPER_ADMIN",
            &["ROLE_ADMIN", "ROLE_ALLOWED_TO_SWITCH"],
        ),
        ("ROLE_ADMIN", &["ROLE_USER"]),
        ("ROLE_MANAGER", &["ROLE_USER"]),
        ("ROLE_EDITOR", &["ROLE_USER"]),
    ]);

    for expected in [
        "ROLE_SUPER_ADMIN",
        "ROLE_ADMIN",
        "ROLE_MANAGER",
        "ROLE_EDITOR",
        "ROLE_USER",
        "ROLE_ALLOWED_TO_SWITCH",
        "ROLE_SUPER_ADMIN --> ROLE_ADMIN",
        "ROLE_SUPER_ADMIN --> ROLE_ALLOWED_TO_SWITCH",
        "ROLE_ADMIN --> ROLE_USER",
        "ROLE_MANAGER --> ROLE_USER",
        "ROLE_EDITOR --> ROLE_USER",
    ] {
        assert!(output.contains(expected), "{expected} in {output}");
    }
}

/// `$dumper->dump(new RoleHierarchy([]), 'INVALID')` is a `TypeError`:
/// the direction is a `MermaidDirection`, and no string converts to one
/// but its cases' values.
#[test]
fn testInvalidDirection() {
    assert_eq!(None, MermaidDirection::try_from_value("INVALID"));
}

#[rstest]
#[case::top_to_bottom(MermaidDirection::TopToBottom)]
#[case::top_down(MermaidDirection::TopDown)]
#[case::bottom_to_top(MermaidDirection::BottomToTop)]
#[case::right_to_left(MermaidDirection::RightToLeft)]
#[case::left_to_right(MermaidDirection::LeftToRight)]
fn testValidDirections(#[case] direction: MermaidDirection) {
    MermaidDumper::new().dump(&hierarchy(&[]), direction);
}

#[test]
fn testRoleNameEscaping() {
    let output = dump(&[("ROLE_ADMIN-TEST", &["ROLE_USER.SPECIAL"])]);

    assert!(output.contains("ROLE_ADMIN_TEST"));
    assert!(output.contains("ROLE_USER_SPECIAL"));
    assert!(output.contains("ROLE_ADMIN_TEST --> ROLE_USER_SPECIAL"));
}

#[test]
fn testEscapedRoleNamesKeepTheirOriginalNameAsLabel() {
    let output = dump(&[
        ("ROLE_ADMIN-TEST", &["ROLE_USER"]),
        ("ROLE_*", &["ROLE_USER.SPECIAL"]),
        ("ROLE_A#quot;]-->EVIL[x", &["ROLE_USER"]),
    ]);

    assert_eq!(
        heredoc(&[
            "graph TB",
            "    ROLE_ADMIN_TEST[\"ROLE_ADMIN-TEST\"]",
            "    ROLE_USER",
            "    ROLE__[\"ROLE_*\"]",
            "    ROLE_USER_SPECIAL[\"ROLE_USER.SPECIAL\"]",
            "    ROLE_A_quot_____EVIL_x[\"ROLE_A#35;quot;]-->EVIL[x\"]",
            "    ROLE_ADMIN_TEST --> ROLE_USER",
            "    ROLE__ --> ROLE_USER_SPECIAL",
            "    ROLE_A_quot_____EVIL_x --> ROLE_USER",
        ]),
        output
    );
}

#[test]
fn testRolesWithTheSameNormalizedNameGetDistinctNodes() {
    let output = dump(&[
        ("ROLE_A-B", &["ROLE_A_B"]),
        ("ROLE_A.B", &["ROLE_A_B_1"]),
        ("ROLE_АДМИН", &["ROLE_ГОСТЬ"]),
    ]);

    assert_eq!(
        heredoc(&[
            "graph TB",
            "    ROLE_A_B_2[\"ROLE_A-B\"]",
            "    ROLE_A_B",
            "    ROLE_A_B_3[\"ROLE_A.B\"]",
            "    ROLE_A_B_1",
            "    ROLE___________[\"ROLE_АДМИН\"]",
            "    ROLE____________1[\"ROLE_ГОСТЬ\"]",
            "    ROLE_A_B_2 --> ROLE_A_B",
            "    ROLE_A_B_3 --> ROLE_A_B_1",
            "    ROLE___________ --> ROLE____________1",
        ]),
        output
    );
}

/// `provideRolesWithTheSameNormalizedNameInAnyOrder()`: the three
/// parent roles in each order, each including `ROLE_USER`.
#[rstest]
#[case::dash_dot_underscore(["ROLE_A-B", "ROLE_A.B", "ROLE_A_B"])]
#[case::underscore_dot_dash(["ROLE_A_B", "ROLE_A.B", "ROLE_A-B"])]
#[case::dot_underscore_dash(["ROLE_A.B", "ROLE_A_B", "ROLE_A-B"])]
fn testNodeIdsDoNotDependOnTheOrderOfTheRoles(#[case] parents: [&str; 3]) {
    let roles: Vec<(&str, &[&str])> = parents
        .iter()
        .map(|parent| (*parent, &["ROLE_USER"][..]))
        .collect();
    let output = dump(&roles);

    assert!(output.contains("\n    ROLE_A_B\n"));
    assert!(output.contains("\n    ROLE_A_B_1[\"ROLE_A-B\"]\n"));
    assert!(output.contains("\n    ROLE_A_B_2[\"ROLE_A.B\"]\n"));
}

#[test]
fn testReservedWordsAreNotUsedAsNodeIds() {
    let output = dump(&[
        ("ROLE_ADMIN", &["end", "END", "class"]),
        ("constructor", &["end"]),
    ]);

    assert_eq!(
        heredoc(&[
            "graph TB",
            "    ROLE_ADMIN",
            "    end_1[\"end\"]",
            "    END",
            "    class_1[\"class\"]",
            "    constructor_1[\"constructor\"]",
            "    ROLE_ADMIN --> end_1",
            "    ROLE_ADMIN --> END",
            "    ROLE_ADMIN --> class_1",
            "    constructor_1 --> end_1",
        ]),
        output
    );
}
