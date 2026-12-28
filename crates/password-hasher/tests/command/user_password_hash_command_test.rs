//! Port of `Tests/Command/UserPasswordHashCommandTest.php`.
//!
//! The oracle's PHP has libsodium with Argon2id (`SodiumPasswordHasher::
//! isSupported()` and `SODIUM_CRYPTO_PWHASH_ALG_ARGON2ID13`), so the Argon2i
//! hashes are verified with `NativePasswordHasher(..., PASSWORD_ARGON2I)`
//! and the Argon2id ones with `SodiumPasswordHasher`, as upstream chooses.
//!
//! Upstream: symfony/password-hasher Tests/Command/UserPasswordHashCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_password_hasher::command::UserPasswordHashCommand;
use php2rs_rustfony_password_hasher::{
    HasherConfig, NativePasswordHasher, PASSWORD_ARGON2I, PASSWORD_BCRYPT, PasswordHasherFactory,
    PasswordHasherInterface, Pbkdf2PasswordHasher, SodiumPasswordHasher,
};
use rstest::rstest;
use symfony_console::env::putenv;
use symfony_console::exception::ConsoleError;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

const IN_MEMORY_USER: &str = "Symfony\\Component\\Security\\Core\\User\\InMemoryUser";

/// `setUp()`'s `putenv('COLUMNS='.(119 + \strlen(\PHP_EOL)))`, undone by
/// `tearDown()`.
struct Columns;

impl Columns {
    fn set() -> Self {
        putenv("COLUMNS", Some("120"));
        Self
    }
}

impl Drop for Columns {
    fn drop(&mut self) {
        putenv("COLUMNS", None);
    }
}

/// The command's tester over `new PasswordHasherFactory($hashers)` and
/// `$userClasses`.
fn tester(hashers: Vec<(&str, PhpArray)>, user_classes: &[&str]) -> CommandTester {
    let factory = PasswordHasherFactory::new(
        hashers
            .into_iter()
            .map(|(class, options)| (class, HasherConfig::options(options))),
    );
    CommandTester::new(
        UserPasswordHashCommand::new(
            Arc::new(factory),
            user_classes.iter().map(|c| (*c).to_owned()).collect(),
        )
        .command()
        .unwrap(),
    )
}

/// `setUp()`.
fn set_up() -> (Columns, CommandTester) {
    let columns = Columns::set();
    let tester = tester(
        vec![
            (IN_MEMORY_USER, php_array!["algorithm" => "plaintext"]),
            (
                "Custom\\Class\\Native\\User",
                php_array!["algorithm" => "native", "cost" => 10],
            ),
            (
                "Custom\\Class\\Pbkdf2\\User",
                php_array![
                    "algorithm" => "pbkdf2",
                    "hash_algorithm" => "sha512",
                    "iterations" => 1000,
                    "encode_as_base64" => true,
                ],
            ),
            (
                "Custom\\Class\\Test\\User",
                php_array!["algorithm" => "test"],
            ),
        ],
        &[
            IN_MEMORY_USER,
            "Custom\\Class\\Native\\User",
            "Custom\\Class\\Pbkdf2\\User",
            "Custom\\Class\\Test\\User",
        ],
    );
    (columns, tester)
}

/// `setupArgon2i()`, `setupArgon2id()` and `setupSodium()`: one user class
/// with the algorithm.
fn set_up_single(class: &str, algorithm: &str) -> (Columns, CommandTester) {
    let columns = Columns::set();
    let tester = tester(
        vec![(class, php_array!["algorithm" => algorithm])],
        &[class],
    );
    (columns, tester)
}

/// `setupBcrypt()`.
fn set_up_bcrypt() -> (Columns, CommandTester) {
    let columns = Columns::set();
    let tester = tester(
        vec![(
            "Custom\\Class\\Bcrypt\\User",
            php_array!["algorithm" => "bcrypt"],
        )],
        &[
            IN_MEMORY_USER,
            "Custom\\Class\\Pbkdf2\\User",
            "Custom\\Class\\Test\\User",
        ],
    );
    (columns, tester)
}

fn options(interactive: Option<bool>, decorated: Option<bool>) -> ExecuteOptions {
    ExecuteOptions {
        interactive,
        decorated,
        ..ExecuteOptions::default()
    }
}

/// `['interactive' => false]`.
fn non_interactive() -> ExecuteOptions {
    options(Some(false), None)
}

fn arguments(password: &str, user_class: &str) -> PhpArray {
    php_array!["password" => password, "user-class" => user_class]
}

fn empty_salt(password: &str) -> PhpArray {
    php_array![
        "password" => password,
        "user-class" => IN_MEMORY_USER,
        "--empty-salt" => true,
    ]
}

/// `preg_match('#<label>\s+(<value>)\s+#', $output, $matches)`: the value
/// after `label` on its table row.
fn value_after(output: &str, label: &str) -> String {
    let start = output
        .find(label)
        .unwrap_or_else(|| panic!("no {label} in {output}"))
        + label.len();
    output[start..]
        .split_whitespace()
        .next()
        .unwrap_or_else(|| panic!("no value after {label}"))
        .to_owned()
}

fn display(tester: &mut CommandTester) -> String {
    tester.get_display(false).unwrap()
}

#[test]
fn testEncodePasswordEmptySalt() {
    let (_columns, mut tester) = set_up();
    tester
        .execute(
            php_array![
                "password" => "password",
                "user-class" => IN_MEMORY_USER,
                "--empty-salt" => true,
            ],
            options(None, Some(false)),
        )
        .unwrap();

    assert!(display(&mut tester).contains(" Password hash   password"));
}

#[test]
fn testEncodeNoPasswordNoInteraction() {
    let (_columns, mut tester) = set_up();
    let status_code = tester.execute(PhpArray::new(), non_interactive()).unwrap();

    assert!(display(&mut tester).contains("[ERROR] The password must not be empty."));
    assert_eq!(status_code, 1);
}

#[test]
fn testEncodePasswordBcrypt() {
    let (_columns, mut tester) = set_up_bcrypt();
    tester
        .execute(
            arguments("password", "Custom\\Class\\Bcrypt\\User"),
            non_interactive(),
        )
        .unwrap();

    let output = display(&mut tester);
    assert!(output.contains("Password hashing succeeded"));

    let hasher = NativePasswordHasher::new(None, None, Some(17), Some(PASSWORD_BCRYPT)).unwrap();
    let hash = value_after(&output, " Password hash");
    assert!(hasher.verify(&hash, "password", None).unwrap());
}

#[test]
fn testEncodePasswordArgon2i() {
    let (_columns, mut tester) = set_up_single("Custom\\Class\\Argon2i\\User", "argon2i");
    tester
        .execute(
            arguments("password", "Custom\\Class\\Argon2i\\User"),
            non_interactive(),
        )
        .unwrap();

    let output = display(&mut tester);
    assert!(output.contains("Password hashing succeeded"));

    let hasher = NativePasswordHasher::new(None, None, None, Some(PASSWORD_ARGON2I)).unwrap();
    let hash = value_after(&output, "  Password hash");
    assert!(hash.starts_with("$argon2i"));
    assert!(hasher.verify(&hash, "password", None).unwrap());
}

#[test]
fn testEncodePasswordArgon2id() {
    let (_columns, mut tester) = set_up_single("Custom\\Class\\Argon2id\\User", "argon2id");
    tester
        .execute(
            arguments("password", "Custom\\Class\\Argon2id\\User"),
            non_interactive(),
        )
        .unwrap();

    let output = display(&mut tester);
    assert!(output.contains("Password hashing succeeded"));

    let hasher = SodiumPasswordHasher::new(None, None).unwrap();
    let hash = value_after(&output, "  Password hash");
    assert!(hash.starts_with("$argon2id"));
    assert!(hasher.verify(&hash, "password", None).unwrap());
}

#[test]
fn testEncodePasswordNative() {
    let (_columns, mut tester) = set_up();
    tester
        .execute(
            arguments("password", "Custom\\Class\\Native\\User"),
            non_interactive(),
        )
        .unwrap();

    let output = display(&mut tester);
    assert!(output.contains("Password hashing succeeded"));

    let hasher = NativePasswordHasher::new(None, None, None, None).unwrap();
    let hash = value_after(&output, " Password hash");
    assert!(hasher.verify(&hash, "password", None).unwrap());
}

#[test]
fn testEncodePasswordSodium() {
    assert!(SodiumPasswordHasher::is_supported());
    let (_columns, mut tester) = set_up_single("Custom\\Class\\Sodium\\User", "sodium");
    tester
        .execute(
            arguments("password", "Custom\\Class\\Sodium\\User"),
            non_interactive(),
        )
        .unwrap();

    let output = display(&mut tester);
    assert!(output.contains("Password hashing succeeded"));

    let hash = value_after(&output, "  Password hash");
    assert!(hash.starts_with('$'));
    assert!(
        SodiumPasswordHasher::new(None, None)
            .unwrap()
            .verify(&hash, "password", None)
            .unwrap()
    );
}

#[test]
fn testEncodePasswordPbkdf2() {
    let (_columns, mut tester) = set_up();
    tester
        .execute(
            arguments("password", "Custom\\Class\\Pbkdf2\\User"),
            non_interactive(),
        )
        .unwrap();

    let output = display(&mut tester);
    assert!(output.contains("Password hashing succeeded"));

    let hasher = Pbkdf2PasswordHasher::new("sha512", true, 1000, 40).unwrap();
    let hash = value_after(&output, " Password hash");
    let salt = value_after(&output, " Generated salt");
    assert!(hasher.verify(&hash, "password", Some(&salt)).unwrap());
}

#[test]
fn testEncodePasswordOutput() {
    let (_columns, mut tester) = set_up();
    tester
        .execute(php_array!["password" => "p@ssw0rd"], non_interactive())
        .unwrap();

    let output = display(&mut tester);
    assert!(output.contains("Password hashing succeeded"));
    assert!(output.contains(" Password hash    p@ssw0rd"));
    assert!(output.contains(" Generated salt "));
}

#[test]
fn testEncodePasswordEmptySaltOutput() {
    let (_columns, mut tester) = set_up();
    tester
        .execute(empty_salt("p@ssw0rd"), ExecuteOptions::default())
        .unwrap();

    let output = display(&mut tester);
    assert!(output.contains("Password hashing succeeded"));
    assert!(output.contains(" Password hash   p@ssw0rd"));
    assert!(!output.contains(" Generated salt "));
}

#[test]
fn testEncodePasswordNativeOutput() {
    let (_columns, mut tester) = set_up();
    tester
        .execute(
            arguments("p@ssw0rd", "Custom\\Class\\Native\\User"),
            non_interactive(),
        )
        .unwrap();

    assert!(!display(&mut tester).contains(" Generated salt "));
}

#[test]
fn testEncodePasswordArgon2iOutput() {
    let (_columns, mut tester) = set_up_single("Custom\\Class\\Argon2i\\User", "argon2i");
    tester
        .execute(
            arguments("p@ssw0rd", "Custom\\Class\\Argon2i\\User"),
            non_interactive(),
        )
        .unwrap();

    assert!(!display(&mut tester).contains(" Generated salt "));
}

#[test]
fn testEncodePasswordArgon2idOutput() {
    let (_columns, mut tester) = set_up_single("Custom\\Class\\Argon2id\\User", "argon2id");
    tester
        .execute(
            arguments("p@ssw0rd", "Custom\\Class\\Argon2id\\User"),
            non_interactive(),
        )
        .unwrap();

    assert!(!display(&mut tester).contains(" Generated salt "));
}

#[test]
fn testEncodePasswordSodiumOutput() {
    let (_columns, mut tester) = set_up_single("Custom\\Class\\Sodium\\User", "sodium");
    tester
        .execute(
            arguments("p@ssw0rd", "Custom\\Class\\Sodium\\User"),
            non_interactive(),
        )
        .unwrap();

    assert!(!display(&mut tester).contains(" Generated salt "));
}

/// `expectException(\RuntimeException::class)` and
/// `expectExceptionMessage($message)`.
fn assert_runtime_exception(error: &ConsoleError, message: &str) {
    match error {
        ConsoleError::Other { class, message: m } => {
            assert_eq!(class, "RuntimeException");
            assert!(m.contains(message), "{m}");
        }
        error => {
            assert!(error.is_runtime(), "{error:?}");
            assert!(error.to_string().contains(message), "{error}");
        }
    }
}

#[test]
fn testEncodePasswordNoConfigForGivenUserClass() {
    let (_columns, mut tester) = set_up();
    let error = tester
        .execute(arguments("password", "Foo\\Bar\\User"), non_interactive())
        .unwrap_err();

    assert_runtime_exception(
        &error,
        "No password hasher has been configured for account \"Foo\\Bar\\User\".",
    );
}

#[test]
fn testEncodePasswordAsksNonProvidedUserClass() {
    let (_columns, mut tester) = set_up();
    tester.set_inputs(["Custom\\Class\\Pbkdf2\\User", "\n"]);
    tester
        .execute(
            php_array!["password" => "password"],
            options(None, Some(false)),
        )
        .unwrap();

    assert!(tester.get_display(true).unwrap().contains(concat!(
        " For which user class would you like to hash a password? [Custom\\Class\\Native\\User]:\n",
        "  [0] Custom\\Class\\Native\\User\n",
        "  [1] Custom\\Class\\Pbkdf2\\User\n",
        "  [2] Custom\\Class\\Test\\User\n",
        "  [3] Symfony\\Component\\Security\\Core\\User\\InMemoryUser",
    )));
}

#[test]
fn testNonInteractiveEncodePasswordUsesFirstUserClass() {
    let (_columns, mut tester) = set_up();
    tester
        .execute(php_array!["password" => "password"], non_interactive())
        .unwrap();

    assert!(display(&mut tester).contains(
        "Hasher used      Symfony\\Component\\PasswordHasher\\Hasher\\PlaintextPasswordHasher"
    ));
}

/// `execute($input, ['interactive' => $interactive,
/// 'capture_stderr_separately' => true])`.
fn execute_capturing(tester: &mut CommandTester, input: PhpArray, interactive: bool) {
    tester.set_capture_stderr_separately(true);
    tester
        .execute(input, options(Some(interactive), None))
        .unwrap();
}

fn error_output(tester: &CommandTester) -> String {
    tester.get_error_output(false).unwrap()
}

#[test]
fn testWarningWhenPasswordPassedAsArgumentInInteractiveMode() {
    let (_columns, mut tester) = set_up();
    execute_capturing(&mut tester, empty_salt("p@ssw0rd"), true);

    let error_output = error_output(&tester);
    assert!(error_output.contains("[WARNING]"));
    assert!(error_output.contains("shell history"));
    assert!(error_output.contains("process list"));
    assert!(!display(&mut tester).contains("[WARNING]"));
}

#[test]
fn testNoWarningWhenPasswordPassedAsArgumentInNonInteractiveMode() {
    let (_columns, mut tester) = set_up();
    execute_capturing(&mut tester, empty_salt("p@ssw0rd"), false);

    assert!(!error_output(&tester).contains("[WARNING]"));
    assert!(!display(&mut tester).contains("[WARNING]"));
    assert!(error_output(&tester).contains("Password hashing succeeded"));
}

#[test]
fn testNoWarningWhenPasswordReadInteractively() {
    let (_columns, mut tester) = set_up();
    tester.set_inputs(["p@ssw0rd"]);
    execute_capturing(
        &mut tester,
        php_array!["user-class" => IN_MEMORY_USER, "--empty-salt" => true],
        true,
    );

    assert!(!error_output(&tester).contains("[WARNING]"));
    assert!(!display(&mut tester).contains("[WARNING]"));
}

#[test]
fn testReadsPasswordFromStdinWhenPasswordIsDashNonInteractive() {
    let (_columns, mut tester) = set_up();
    tester.set_inputs(["p@ssw0rd"]);
    execute_capturing(&mut tester, empty_salt("-"), false);

    assert!(!error_output(&tester).contains("[WARNING]"));
    assert!(error_output(&tester).contains("Password hashing succeeded"));
    assert!(display(&mut tester).contains(" Password hash   p@ssw0rd"));
}

#[test]
fn testReadsPasswordFromStdinWhenPasswordIsDashInteractive() {
    let (_columns, mut tester) = set_up();
    tester.set_inputs(["p@ssw0rd"]);
    execute_capturing(&mut tester, empty_salt("-"), true);

    assert!(!error_output(&tester).contains("[WARNING]"));
    assert!(!display(&mut tester).contains("[WARNING]"));
    assert!(display(&mut tester).contains(" Password hash   p@ssw0rd"));
}

#[test]
fn testThrowsExceptionOnNoConfiguredHashers() {
    let _columns = Columns::set();
    let mut tester = tester(Vec::new(), &[]);

    let error = tester
        .execute(php_array!["password" => "password"], non_interactive())
        .unwrap_err();
    assert_runtime_exception(
        &error,
        "There are no configured password hashers for the \"security\" extension.",
    );
}

#[rstest]
#[case::user_class_empty(&["p@ssw0rd", ""], &["App\\Entity\\User"])]
#[case::user_class_given(&["p@ssw0rd", "App"], &["App\\Entity\\User"])]
fn testCompletionSuggestions(#[case] input: &[&str], #[case] expected_suggestions: &[&str]) {
    let command = UserPasswordHashCommand::new(
        Arc::new(PasswordHasherFactory::new(
            Vec::<(&str, HasherConfig)>::new(),
        )),
        vec!["App\\Entity\\User".to_owned()],
    )
    .command()
    .unwrap();
    let tester = CommandCompletionTester::new(command);

    assert_eq!(tester.complete(input).unwrap(), expected_suggestions);
}
