//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\SecretsDecryptToLocalCommandTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/Command/SecretsDecryptToLocalCommandTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString};
use php2rs_rustfony_framework_bundle::command::secrets_decrypt_to_local_command::SecretsDecryptToLocalCommand;
use php2rs_rustfony_framework_bundle::secrets::{AbstractVault, SodiumVault};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use super::{SecretsDir, shared};

/// `setUp()`: a main vault with `FOO_SECRET`, an empty local vault.
fn set_up(test: &str) -> (SecretsDir, SecretsDir) {
    let main_dir = SecretsDir::new(test, "main");
    let local_dir = SecretsDir::new(test, "local");

    let main_vault = main_dir.vault();
    main_vault.generate_keys(false).unwrap();
    main_vault
        .seal("FOO_SECRET", b"super_secret_value")
        .unwrap();

    local_dir.vault().generate_keys(false).unwrap();

    (main_dir, local_dir)
}

fn tester(main_vault: SodiumVault, local_vault: Option<SodiumVault>) -> CommandTester {
    CommandTester::new(
        SecretsDecryptToLocalCommand::command(shared(main_vault), local_vault.map(shared)).unwrap(),
    )
}

#[test]
fn testSecretsAreDecryptedAndStoredInLocalVault() {
    let (main_dir, local_dir) = set_up("decrypt_stored");
    let local_vault = local_dir.vault();
    let mut tester = tester(main_dir.vault(), Some(local_vault.clone()));

    assert_eq!(
        0,
        tester
            .execute(PhpArray::new(), ExecuteOptions::default())
            .unwrap()
    );
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("1 secret found in the vault."));
    assert!(display.contains("Secret \"FOO_SECRET\" encrypted"));

    assert!(
        local_vault
            .list(true)
            .unwrap()
            .contains_key(&"FOO_SECRET".into())
    );
    assert_eq!(
        Some(PhpString::from("super_secret_value")),
        local_vault.reveal("FOO_SECRET").unwrap()
    );
}

#[test]
fn testExistingLocalSecretsAreSkippedWithoutForce() {
    let (main_dir, local_dir) = set_up("decrypt_skipped");
    let local_vault = local_dir.vault();
    local_vault.seal("FOO_SECRET", b"old_value").unwrap();
    let mut tester = tester(main_dir.vault(), Some(local_vault.clone()));

    assert_eq!(
        0,
        tester
            .execute(PhpArray::new(), ExecuteOptions::default())
            .unwrap()
    );
    let skipped = php2rs_compatibility_tools::regex::Pcre::new(
        br"/1 secret is already overridden in the local vault and will be\s+skipped\./",
    )
    .unwrap();
    assert!(
        skipped
            .is_match(tester.get_display(false).unwrap().as_bytes())
            .unwrap()
    );
    assert_eq!(
        Some(PhpString::from("old_value")),
        local_vault.reveal("FOO_SECRET").unwrap()
    );
}

#[test]
fn testForceOptionOverridesLocalSecrets() {
    let (main_dir, local_dir) = set_up("decrypt_force");
    let local_vault = local_dir.vault();
    local_vault.seal("FOO_SECRET", b"old_value").unwrap();
    let mut tester = tester(main_dir.vault(), Some(local_vault.clone()));

    assert_eq!(
        0,
        tester
            .execute(
                php2rs_compatibility_tools::value::php_array!["--force" => true],
                ExecuteOptions::default()
            )
            .unwrap()
    );
    assert!(
        tester
            .get_display(false)
            .unwrap()
            .contains("Secret \"FOO_SECRET\" encrypted")
    );
    assert_eq!(
        Some(PhpString::from("super_secret_value")),
        local_vault.reveal("FOO_SECRET").unwrap()
    );
}

#[test]
fn testFailsGracefullyWhenLocalVaultIsDisabled() {
    let (main_dir, _local_dir) = set_up("decrypt_disabled");
    let mut tester = tester(main_dir.vault(), None);

    assert_eq!(
        1,
        tester
            .execute(PhpArray::new(), ExecuteOptions::default())
            .unwrap()
    );
    assert!(
        tester
            .get_display(false)
            .unwrap()
            .contains("The local vault is disabled.")
    );
}
