//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\SecretsListCommandTest.php.
//! `$_ENV` is the `DotenvVault`'s own globals (`#[BackupGlobals]`).
//!
//! Upstream: symfony/framework-bundle Tests/Command/SecretsListCommandTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::command::secrets_list_command::SecretsListCommand;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use super::{StubVault, dotenv_vault, shared};
use crate::functional_client::SymfonyCli;

#[rstest::rstest]
#[case::with_its_name(false)]
#[case::single_command(true)]
fn testExecute(#[case] single_command: bool) {
    let _cli = SymfonyCli::start();
    let vault = StubVault::listing(php_array![
        "A" => "a",
        "B" => "b",
        "C" => Value::Null,
        "D" => Value::Null,
        "E" => Value::Null,
    ]);

    let local_vault = dotenv_vault(php_array![
        "A" => "",
        "B" => "A",
        "C" => "",
        "D" => false,
        "E" => Value::Null,
    ]);

    let command = SecretsListCommand::command(shared(vault), Some(local_vault)).unwrap();
    let command = SharedCommand::new(command);
    let mut application = Application::default();
    application.add_command(command.clone()).unwrap();
    application
        .set_default_command("secrets:list", single_command)
        .unwrap();
    let mut tester = CommandTester::new(command);
    assert_eq!(
        0,
        tester
            .execute(PhpArray::new(), ExecuteOptions::default())
            .unwrap()
    );

    // trim(preg_replace('/ ++$/m', '', $tester->getDisplay(true)), "\n")
    let display = tester
        .get_display(true)
        .unwrap()
        .split('\n')
        .map(|line| line.trim_end_matches(' '))
        .collect::<Vec<_>>()
        .join("\n");
    let display = display.trim_matches('\n');

    assert!(display.contains("// Use \"%env(<name>)%\" to reference a secret in a config file."));
    let name = if single_command { "" } else { " secrets:list" };
    let reveal = format!("To reveal the secrets run symfony console{name} --reveal");
    assert!(display.contains(&reveal), "{display}");
    for pattern in [
        &br#"/\n\s*A\s+"a"\s*\n/"#[..],
        br#"/\n\s*B\s+"b"\s+\*\*\*\*\*\*\s*\n/"#,
        br"/\n\s*C\s+\*\*\*\*\*\*\s*\n/",
        br"/\n\s*D\s+\*\*\*\*\*\*\s+\*\*\*\*\*\*\s*\n/",
        br"/\n\s*E\s+\*\*\*\*\*\*\s*\n/",
    ] {
        assert!(
            php2rs_compatibility_tools::regex::Pcre::new(pattern)
                .unwrap()
                .is_match(display.as_bytes())
                .unwrap(),
            "{} in\n{display}",
            String::from_utf8_lossy(pattern)
        );
    }
    assert!(display.contains("// Local values override secret values."));
    assert!(display.contains("// Use symfony console secrets:set --local to define them."));
}

#[test]
fn testExecuteKeepsTextThatLooksLikeStyleTags() {
    let vault = StubVault::listing(php_array!["A" => "<info>a</info>"]);

    let mut tester = CommandTester::new(SecretsListCommand::command(shared(vault), None).unwrap());
    assert_eq!(
        0,
        tester
            .execute(php_array!["--reveal" => true], ExecuteOptions::default())
            .unwrap()
    );

    let display = tester.get_display(true).unwrap();
    assert!(display.contains(r#""<info>a</info>""#), "{display}");
}
