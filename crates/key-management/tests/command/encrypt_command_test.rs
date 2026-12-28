//! `key-management:encrypt`.
//!
//! Upstream: symfony/key-management Tests/Command/EncryptCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, base64, php_array};
use php2rs_rustfony_key_management::command::EncryptCommand;
use php2rs_rustfony_key_management::exception::{key_not_found, runtime, unsupported_operation};
use php2rs_rustfony_key_management::key_loader::InMemoryKeyLoader;
use php2rs_rustfony_key_management::local::OpenSslKms;
use php2rs_rustfony_key_management::{
    Envelope, EnvelopeDecrypterInterface as _, EnvelopeEncrypter,
};
use rstest::rstest;
use symfony_console::command::command::{Command, FAILURE, INVALID, SUCCESS};
use symfony_console::tester::command_completion_tester::CommandCompletionTester;

use super::{Run, run, run_apart, run_with_stream};
use crate::fixtures::{Client, EncryptOnlyKms, UnreachableKms, locator, open_ssl};

fn command<const N: usize>(clients: [Client<'_>; N]) -> Command {
    EncryptCommand::command(Some(locator(clients))).unwrap()
}

fn envelope_of(output: &[u8]) -> Envelope {
    let bytes = base64::decode_strict(output.trim_ascii()).unwrap();
    Envelope::from_bytes(&bytes).unwrap()
}

#[track_caller]
fn assert_encrypted(run: &Run, kms: Arc<OpenSslKms>, aad: &[u8]) {
    assert_eq!(SUCCESS, run.status, "{}", run.display);
    let decrypted = EnvelopeEncrypter::new(kms).decrypt(&envelope_of(&run.bytes), aad);
    assert_eq!(b"hello", &decrypted.unwrap()[..]);
}

fn hello() -> php2rs_compatibility_tools::value::PhpArray {
    php_array!["key-id" => "app", "value" => "hello"]
}

#[test]
fn testSingleClientIsAutoSelected() {
    let kms = open_ssl("app");
    let run = run(command([("default", kms.clone())]), hello());
    assert_encrypted(&run, kms, b"");
}

#[test]
fn testKmsOptionPicksTheNamedClient() {
    let kms = open_ssl("app");
    let command = command([("primary", open_ssl("app")), ("aws", kms.clone())]);
    let input = php_array!["key-id" => "app", "value" => "hello", "--client" => "aws"];
    assert_encrypted(&run(command, input), kms, b"");
}

#[test]
fn testDefaultClientIsPreferredWhenNoKmsOption() {
    let kms = open_ssl("app");
    let command = command([("default", kms.clone()), ("aws", open_ssl("app"))]);
    assert_encrypted(&run(command, hello()), kms, b"");
}

fn ambiguous() -> Command {
    command([("primary", open_ssl("app")), ("aws", open_ssl("app"))])
}

#[test]
fn testAmbiguousSelectionWithoutDefaultIsRejected() {
    run(ambiguous(), hello()).assert(INVALID, "Several KMS clients are registered");
}

#[test]
fn testUnknownKmsName() {
    let input = php_array!["key-id" => "app", "value" => "hello", "--client" => "missing"];
    run(command([("default", open_ssl("app"))]), input)
        .assert(INVALID, "Unknown KMS client \"missing\"");
}

#[test]
fn testEmptyLocatorFailsLoudly() {
    run(command([]), hello()).assert(FAILURE, "No KMS service is registered.");
}

#[test]
fn testAadIsForwardedAsOpaqueBytes() {
    let kms = open_ssl("app");
    let input = php_array![
        "key-id" => "app",
        "value" => "hello",
        "--aad" => "tenant=acme;env=prod",
    ];
    let run = run(command([("default", kms.clone())]), input);
    assert_encrypted(&run, kms, b"tenant=acme;env=prod");
}

#[test]
fn testEnvelopeEmbedsTheKeyId() {
    let run = run(command([("default", open_ssl("app"))]), hello());
    assert_eq!(SUCCESS, run.status);
    assert_eq!(Some("app".into()), envelope_of(&run.bytes).key_id);
}

#[test]
fn testKmsWithoutDataKeyCapabilityFailsLoudly() {
    run(command([("default", Arc::new(EncryptOnlyKms))]), hello())
        .assert(FAILURE, "does not support data-key generation");
}

#[test]
fn testAMissingKeyIsReportedWithoutATrace() {
    let keys = InMemoryKeyLoader::new::<&str, Vec<u8>>([]);
    let kms = Arc::new(OpenSslKms::new(Arc::new(keys)));
    let input = php_array!["key-id" => "missing", "value" => "hello"];
    run_apart(command([("default", kms)]), input)
        .assert_diagnostic(INVALID, "Key \"missing\" was not found in the KMS.");
}

/// A backend that is down, and what the command says about it.
#[rstest]
#[case::a_key_the_backend_does_not_have(
    key_not_found(b"app", None),
    "Key \"app\" was not found in the KMS.",
    INVALID
)]
#[case::an_operation_the_backend_does_not_support(
    unsupported_operation("Data keys are not supported."),
    "Data keys are not supported.",
    INVALID
)]
#[case::a_backend_that_is_down(runtime("The backend is down."), "The backend is down.", FAILURE)]
fn testABackendFailureIsReportedWithoutATrace(
    #[case] failure: Thrown,
    #[case] message: &str,
    #[case] status: i64,
) {
    let kms = Arc::new(UnreachableKms::failing_with(failure));
    run_apart(command([("default", kms)]), hello()).assert_diagnostic(status, message);
}

#[test]
fn testTheHelpWarnsThatTheValueArgumentIsVisible() {
    let command = EncryptCommand::command(None).unwrap();
    let help = command.get_help();
    assert!(help.contains("shell history"), "{help}");
    assert!(help.contains("STDIN"), "{help}");
}

#[test]
fn testPlaintextIsReadFromTheInputStreamWhenTheArgumentIsOmitted() {
    let kms = open_ssl("app");
    let payload = b"binary\x00\xFF\npiped plaintext\n\n";
    let command = command([("default", kms.clone())]);
    let (status, output) = run_with_stream(command, php_array!["key-id" => "app"], payload);
    assert_eq!(SUCCESS, status);
    let decrypted = EnvelopeEncrypter::new(kms).decrypt(&envelope_of(&output), b"");
    assert_eq!(payload, &decrypted.unwrap()[..]);
}

#[test]
fn testDiagnosticsAreWrittenToStderr() {
    run_apart(ambiguous(), hello())
        .assert_diagnostic(INVALID, "Several KMS clients are registered");
}

#[test]
fn testCompleteSuggestsKmsNames() {
    let tester = CommandCompletionTester::new(ambiguous());
    assert_eq!(
        vec!["primary", "aws"],
        tester.complete(&["--client", ""]).unwrap()
    );
}
