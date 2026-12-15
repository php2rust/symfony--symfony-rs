//! Port of `Tests/Command/SecurityRoleHierarchyDumpCommandTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/Command/SecurityRoleHierarchyDumpCommandTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_console::command::command::{FAILURE, SUCCESS};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_security_bundle::command::SecurityRoleHierarchyDumpCommand;
use symfony_security_core::role::RoleHierarchy;

fn hierarchy(entries: &[(&str, &[&str])]) -> RoleHierarchy {
    RoleHierarchy::new(
        entries
            .iter()
            .map(|(role, children)| {
                (
                    (*role).to_owned(),
                    children.iter().map(|&c| c.to_owned()).collect(),
                )
            })
            .collect(),
    )
}

fn tester(role_hierarchy: RoleHierarchy) -> CommandTester {
    let command = SecurityRoleHierarchyDumpCommand::new(Arc::new(role_hierarchy));
    CommandTester::new(command.command().unwrap())
}

fn direction(value: &str) -> PhpArray {
    let mut input = PhpArray::new();
    input.insert("--direction", Value::from(value));
    input
}

#[test]
fn testExecuteWithRoleHierarchy() {
    let hierarchy = hierarchy(&[
        ("ROLE_ADMIN", &["ROLE_USER"]),
        ("ROLE_SUPER_ADMIN", &["ROLE_ADMIN", "ROLE_USER"]),
    ]);

    let mut command_tester = tester(hierarchy);

    let exit_code = command_tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    assert_eq!(SUCCESS, exit_code);
    let output = command_tester.get_display(false).unwrap();
    let expected_output = "graph TB
    ROLE_ADMIN
    ROLE_USER
    ROLE_SUPER_ADMIN
    ROLE_ADMIN --> ROLE_USER
    ROLE_SUPER_ADMIN --> ROLE_ADMIN
    ROLE_SUPER_ADMIN --> ROLE_USER
";

    assert_eq!(expected_output, output);
}

#[test]
fn testExecuteWithCustomDirection() {
    let hierarchy = hierarchy(&[("ROLE_ADMIN", &["ROLE_USER"])]);

    let mut command_tester = tester(hierarchy);

    let exit_code = command_tester
        .execute(direction("BT"), ExecuteOptions::default())
        .unwrap();

    assert_eq!(SUCCESS, exit_code);
    let output = command_tester.get_display(false).unwrap();
    assert!(output.contains("graph BT"));
}

#[test]
fn testExecuteWithInvalidDirection() {
    let hierarchy = hierarchy(&[("ROLE_ADMIN", &["ROLE_USER"])]);

    let mut command_tester = tester(hierarchy);

    let exit_code = command_tester
        .execute(direction("INVALID"), ExecuteOptions::default())
        .unwrap();

    assert_eq!(FAILURE, exit_code);
    assert!(
        command_tester
            .get_display(false)
            .unwrap()
            .contains("Invalid direction")
    );
}
