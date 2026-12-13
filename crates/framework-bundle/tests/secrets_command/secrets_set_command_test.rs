//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\SecretsSetCommandTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/Command/SecretsSetCommandTest.php

use rstest::rstest;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_framework_bundle::command::secrets_set_command::SecretsSetCommand;

use super::{StubVault, names, shared};

#[rstest]
#[case::name(&[""], &["SECRET", "OTHER_SECRET"])]
#[case::local_name_with_local_vault(&["--local", ""], &["SECRET", "OTHER_SECRET"])]
fn testComplete(#[case] input: &[&str], #[case] expected_suggestions: &[&str]) {
    let vault = shared(StubVault::listing(names(&["SECRET", "OTHER_SECRET"])));
    let local_vault = shared(StubVault::default());
    let command = SecretsSetCommand::command(vault, Some(local_vault)).unwrap();
    let tester = CommandCompletionTester::new(command);
    let suggestions = tester.complete(input).unwrap();
    assert_eq!(expected_suggestions, suggestions);
}
