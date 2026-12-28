//! The commands as processes that a real pipe of the shell joins. A tester has its own
//! streams, so it cannot find a payload that a pipe changes.
//!
//! Upstream: symfony/key-management Tests/Command/CommandPipeTest.php

#![cfg(unix)]

use std::io::Write as _;
use std::process::{Command, Output, Stdio};

use php2rs_compatibility_tools::value::base64;

use crate::support::random;

/// `Tests/Fixtures/console.php`: `tests/fixtures/console.rs`.
const CONSOLE: &str = env!("CARGO_BIN_EXE_key-management-console");

/// The shell with one key for all its commands.
struct Shell(String);

impl Shell {
    fn new() -> Self {
        Self(base64::encode(&random(32)))
    }

    /// Runs a command line, where `$0` is the console.
    fn run(&self, line: &str, input: &[u8]) -> Output {
        let mut process = Command::new("sh")
            .args(["-c", line, CONSOLE])
            .env("KMS_TEST_KEY", &self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        process.stdin.take().unwrap().write_all(input).unwrap();
        process.wait_with_output().unwrap()
    }

    /// `mustRun()` and `getOutput()`.
    #[track_caller]
    fn output(&self, line: &str, input: &[u8]) -> Vec<u8> {
        let output = self.run(line, input);
        assert!(output.status.success(), "{output:?}");
        output.stdout
    }
}

const ENCRYPT: &str = r#""$0" key-management:encrypt app"#;
const DECRYPT: &str = r#""$0" key-management:decrypt"#;

fn pipe(upstream: &str, downstream: &str) -> String {
    format!("{upstream} | {downstream}")
}

#[test]
fn testEncryptPipedIntoDecryptRestoresThePayload() {
    let output = Shell::new().output(&pipe(ENCRYPT, DECRYPT), b"hello world\n");
    assert_eq!(b"hello world\n", &output[..]);
}

#[test]
fn testDecryptPipedIntoEncryptReEncryptsThePayload() {
    let shell = Shell::new();
    let payload = b"a secret worth rotating";
    let envelope = shell.output(ENCRYPT, payload);
    let encrypted_again = shell.output(&pipe(DECRYPT, ENCRYPT), &envelope);
    assert_ne!(envelope, encrypted_again);
    assert_eq!(payload, &shell.output(DECRYPT, &encrypted_again)[..]);
}

#[test]
fn testBinaryPayloadSurvivesTheRoundTrip() {
    let payload = b"binary\x00\xFF\x1b[31mred\x1b[0m <info>not a style tag</info>\n\n";
    let output = Shell::new().output(&pipe(ENCRYPT, DECRYPT), payload);
    assert_eq!(payload, &output[..]);
}

#[test]
fn testAadTravelsAcrossThePipeline() {
    let aad = "--aad 'tenant=acme;env=prod'";
    let line = pipe(&format!("{ENCRYPT} {aad}"), &format!("{DECRYPT} {aad}"));
    let output = Shell::new().output(&line, b"bound to a tenant");
    assert_eq!(b"bound to a tenant", &output[..]);
}

#[test]
fn testDiagnosticsStayOutOfThePipeline() {
    let output = Shell::new().run(DECRYPT, b"$$$ not an envelope $$$");
    assert!(!output.status.success());
    assert_eq!(b"", &output.stdout[..]);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(errors.contains("not valid base64"), "{errors}");
}
