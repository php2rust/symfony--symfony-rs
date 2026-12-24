//! `ApplicationDescriptionTest`.
//!
//! Upstream: symfony/console Tests/Descriptor/ApplicationDescriptionTest.php

#![allow(clippy::unwrap_used, reason = "a panic is a test failure")]

use php2rs_rustfony_console::application::{Application, SharedCommand};
use php2rs_rustfony_console::command::command::Command;
use php2rs_rustfony_console::descriptor::application_description::ApplicationDescription;

/// `getNamespacesProvider()`: the expected keys (PHP's int keys as their
/// decimal text) and the command names.
const GET_NAMESPACES_PROVIDER: &[(&[&str], &[&str])] = &[
    (&["_global"], &["foobar"]),
    (&["a", "b"], &["b:foo", "a:foo", "b:bar"]),
    (
        &["_global", "22", "33", "b", "z"],
        &["z:foo", "1", "33:foo", "b:foo", "22:foo:bar"],
    ),
];

#[test]
fn testGetNamespaces() {
    for (expected, names) in GET_NAMESPACES_PROVIDER {
        // TestApplication: no default commands
        let mut application = Application::new("UNKNOWN", "UNKNOWN");
        application.set_default_commands(Vec::new());
        for name in *names {
            application
                .add_command(SharedCommand::new(Command::new(Some(name), None).unwrap()))
                .unwrap();
        }

        let mut description = ApplicationDescription::new(None, false);
        let namespaces: Vec<String> = description
            .get_namespaces(&mut application)
            .unwrap()
            .iter()
            .map(|n| n.id.clone())
            .collect();
        assert_eq!(*expected, namespaces.as_slice());
    }
}
