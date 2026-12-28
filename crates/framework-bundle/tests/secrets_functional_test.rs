//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\SecretsTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `Secrets`
//! test case (`functional_app`). The vaults are in one directory of the
//! project for all the tests, which run one at a time for this.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/SecretsTest.php
#![cfg(not(windows))]
#![allow(non_snake_case)]

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, base64, php_array};
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::secrets::{AbstractVault as _, SodiumVault};
use php2rs_rustfony_framework_bundle::test::{KernelTestCaseHooks as _, TestKernel};
use sha2::{Digest as _, Sha256};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use super::functional_app::{Case, project_dir, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\SecretsTest";

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// `setUp()`, the test with `VAULTS_DIR`, then `tearDown()`.
fn with_vaults(name: &str, test: impl FnOnce(&Case, &Path)) {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(project) = project_dir() else {
        return;
    };
    let vaults = PathBuf::from(format!("{project}/Secrets/secrets"));
    let _ = std::fs::remove_dir_all(&vaults);
    with_test_case(CLASS, name, |case| test(case, &vaults));
    let _ = std::fs::remove_dir_all(&vaults);
}

fn boot(case: &Case, options: &PhpArray) -> TestKernel {
    case.boot_kernel(options).expect("bootKernel")
}

fn set_decryption_secret(case: &Case, key: &[u8]) {
    case.globals().server.insert(
        "SECRETS_TEST_DECRYPTION_SECRET",
        Value::String(base64::encode(key).into()),
    );
}

/// `static::getContainer()->has('secrets.env_var_loader')`.
fn has_loader(case: &Case) -> bool {
    case.with_test_container(|container| container.has("secrets.env_var_loader"))
        .expect("getContainer")
}

fn parameter(case: &Case, name: &str) -> symfony_dependency_injection::Result<Value> {
    case.with_test_container(|container| container.get_parameter(name))
}

/// The key that `include 'vault.decrypt.private.php'` gives: the file
/// returns one string, the URL-encoded key with `\x` in place of `%`.
fn decryption_key(vault: &Path) -> Vec<u8> {
    let source = std::fs::read_to_string(vault.join("vault.decrypt.private.php"))
        .expect("the decryption key");
    let encoded = source.split('"').nth(1).expect("a string literal");
    php2rs_compatibility_tools::value::url::rawurldecode(encoded.replace("\\x", "%").as_bytes())
}

/// `$application->find($name)`'s tester, run with `input`; its display.
fn run(kernel: &TestKernel, name: &str, input: PhpArray) -> String {
    let mut application = Application::new(kernel.clone()).expect("new Application");
    let mut tester = CommandTester::new(application.find(name).expect("find"));
    let status = tester
        .execute(input, ExecuteOptions::default())
        .expect("execute");
    let display = tester.get_display(false).expect("getDisplay");
    assert_eq!(0, status, "{display}");
    display
}

#[test]
fn testNoLoaderIsRegisteredWithoutVault() {
    with_vaults("testNoLoader", |case, _| {
        set_decryption_secret(case, b"key");
        boot(
            case,
            &php_array!["test_case" => "Secrets", "environment" => "no_vault"],
        );

        assert!(!has_loader(case));
        assert_eq!(
            Value::Null,
            parameter(case, "secrets_test.foo").expect("the parameter")
        );

        let error = parameter(case, "kernel.secret").expect_err("EnvNotFoundException");
        assert!(
            error
                .message()
                .contains("Environment variable not found: \"SECRETS_TEST_APP_SECRET\"."),
            "{error}"
        );
    });
}

#[test]
fn testVaultLoadsSecretsAndDerivesTheKernelSecret() {
    with_vaults("testVaultLoads", |case, vaults| {
        let vault_dir = vaults.join("vault");
        let vault = SodiumVault::new(&vault_dir.to_string_lossy(), Value::Null, None);
        vault.generate_keys(false).expect("generateKeys");
        vault.seal("SECRETS_TEST_FOO", b"bar").expect("seal");
        let decryption_key = decryption_key(&vault_dir);
        set_decryption_secret(case, &decryption_key);

        boot(
            case,
            &php_array!["test_case" => "Secrets", "environment" => "vault"],
        );

        assert!(has_loader(case));
        assert_eq!(
            Value::from("bar"),
            parameter(case, "secrets_test.foo").expect("the parameter")
        );
        assert_eq!(
            Value::from(base64::encode(&Sha256::digest(&decryption_key))),
            parameter(case, "kernel.secret").expect("the parameter")
        );
    });
}

#[test]
fn testCreatingTheDirectoryOfTheVaultsRebuildsTheContainer() {
    with_vaults("testCreatingRebuilds", |case, vaults| {
        let options =
            php_array!["test_case" => "Secrets", "environment" => "new_dir", "debug" => true];
        boot(case, &options);
        assert!(!has_loader(case));

        std::fs::create_dir(vaults).expect("mkdir");
        boot(case, &options);

        assert!(has_loader(case));
    });
}

#[test]
fn testSecretsSetCreatesTheFirstVault() {
    with_vaults("testSetCreates", |case, _| {
        let options =
            php_array!["test_case" => "Secrets", "environment" => "new_vault", "debug" => true];
        let kernel = case
            .hooks()
            .create_kernel(case, &options)
            .expect("createKernel");

        let display = run(&kernel, "secrets:list", PhpArray::new());
        assert!(!display.contains("SECRETS_TEST_FOO"), "{display}");

        let file = format!("{}/secret_value", kernel.get_cache_dir());
        std::fs::write(&file, "bar").expect("file_put_contents");
        run(
            &kernel,
            "secrets:set",
            php_array!["name" => "SECRETS_TEST_FOO", "file" => file],
        );

        let kernel = boot(case, &options);
        assert_eq!(
            Value::from("bar"),
            parameter(case, "secrets_test.foo").expect("the parameter")
        );

        let display = run(&kernel, "secrets:list", php_array!["--reveal" => true]);
        let listed = display
            .lines()
            .any(|line| line.contains("SECRETS_TEST_FOO") && line.contains(" \"bar\""));
        assert!(listed, "{display}");
        case.globals()
            .server
            .remove(&Key::from("SECRETS_TEST_DECRYPTION_SECRET"));
    });
}
