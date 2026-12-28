//! `key-management:decrypt`.
//!
//! Upstream: symfony/key-management Tests/Command/DecryptCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, base64, php_array};
use php2rs_rustfony_key_management::command::DecryptCommand;
use php2rs_rustfony_key_management::exception::{key_not_found, runtime};
use php2rs_rustfony_key_management::local::OpenSslKms;
use php2rs_rustfony_key_management::{
    Envelope, EnvelopeEncrypter, EnvelopeEncrypterInterface as _, StoredEnvelopeEncrypter,
};
use rstest::rstest;
use symfony_console::command::command::{Command, FAILURE, INVALID, SUCCESS};

use super::{run, run_apart, run_with_stream};
use crate::fixtures::{Client, UnreachableKms, default_store, locator, open_ssl};

fn command<const N: usize>(clients: [Client<'_>; N]) -> Command {
    DecryptCommand::command(Some(locator(clients))).unwrap()
}

fn encoded(envelope: &Envelope) -> String {
    base64::encode(envelope.to_bytes().as_bytes())
}

fn encrypted(kms: &Arc<OpenSslKms>, payload: &[u8], aad: &[u8]) -> String {
    let encrypter = EnvelopeEncrypter::new(kms.clone());
    encoded(&encrypter.encrypt(b"app", payload, aad).unwrap())
}

#[test]
fn testRoundTripWithSingleClient() {
    let kms = open_ssl("app");
    let input = php_array!["envelope" => encrypted(&kms, b"hello", b"")];
    let run = run(command([("default", kms)]), input);
    assert_eq!((SUCCESS, "hello"), (run.status, &*run.display));
}

#[test]
fn testBytesPerfectRoundTrip() {
    let kms = open_ssl("app");
    let payload = b"binary\x00\xFF\nplaintext";
    let input = php_array!["envelope" => encrypted(&kms, payload, b"")];
    let run = run(command([("default", kms)]), input);
    assert_eq!((SUCCESS, &payload[..]), (run.status, &run.bytes[..]));
}

#[test]
fn testKmsOptionPicksTheNamedClient() {
    let kms = open_ssl("app");
    let input = php_array!["envelope" => encrypted(&kms, b"hello", b""), "--client" => "aws"];
    let run = run(command([("primary", open_ssl("app")), ("aws", kms)]), input);
    assert_eq!((SUCCESS, "hello"), (run.status, &*run.display));
}

#[test]
fn testAadMustMatchEncryption() {
    let kms = open_ssl("app");
    let input = php_array![
        "envelope" => encrypted(&kms, b"hello", b"tenant=acme"),
        "--aad" => "tenant=globex",
    ];
    run(command([("default", kms)]), input).assert(FAILURE, "Decryption failed.");
}

#[track_caller]
fn assert_invalid(envelope: String, message: &str) {
    let command = command([("default", open_ssl("app"))]);
    run(command, php_array!["envelope" => envelope]).assert(INVALID, message);
}

#[test]
fn testInvalidBase64IsRejected() {
    assert_invalid("$$$not-base64$$$".to_owned(), "not valid base64");
}

#[test]
fn testMalformedEnvelopeIsRejected() {
    assert_invalid(base64::encode(b"not a real envelope"), "malformed");
}

#[test]
fn testAStoredEnvelopeIsRefusedWithAnActionableMessage() {
    let stored = StoredEnvelopeEncrypter::new(Arc::new(default_store()), None)
        .encrypt(b"user.email", b"hello", b"")
        .unwrap();
    assert_invalid(encoded(&stored), "held in a store");
}

/// A backend that is down, and what the command says about it.
#[rstest]
#[case::a_key_the_backend_does_not_have(
    key_not_found(b"app", None),
    "Key \"app\" was not found in the KMS.",
    INVALID
)]
#[case::a_backend_that_is_down(runtime("The backend is down."), "The backend is down.", FAILURE)]
fn testABackendFailureIsReportedWithoutATrace(
    #[case] failure: Thrown,
    #[case] message: &str,
    #[case] status: i64,
) {
    let kms = Arc::new(UnreachableKms::failing_with(failure));
    let input = php_array!["envelope" => encrypted(&open_ssl("app"), b"hello", b"")];
    run_apart(command([("default", kms)]), input).assert_diagnostic(status, message);
}

#[test]
fn testEmptyLocatorFailsLoudly() {
    run(command([]), php_array!["envelope" => "AAAA"])
        .assert(FAILURE, "No KMS service is registered.");
}

#[test]
fn testEnvelopeIsReadFromTheInputStreamWhenTheArgumentIsOmitted() {
    let kms = open_ssl("app");
    let payload = b"binary\x00\xFF\npiped plaintext\n\n";
    let envelope = format!("{}\n", encrypted(&kms, payload, b""));
    let command = command([("default", kms)]);
    assert_eq!(
        (SUCCESS, payload.to_vec()),
        run_with_stream(command, PhpArray::new(), envelope.as_bytes())
    );
}

#[test]
fn testDiagnosticsAreWrittenToStderr() {
    let input = php_array!["envelope" => "$$$not-base64$$$"];
    run_apart(command([("default", open_ssl("app"))]), input)
        .assert_diagnostic(INVALID, "not valid base64");
}
