//! `key-management:generate-data-key`.
//!
//! Upstream: symfony/key-management Tests/Command/GenerateDataKeyCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, base64, php_array};
use php2rs_rustfony_key_management::command::GenerateDataKeyCommand;
use php2rs_rustfony_key_management::test::InMemoryKms;
use php2rs_rustfony_key_management::{Ciphertext, DecrypterInterface as _, KmsInterface};
use symfony_console::command::command::{FAILURE, INVALID, SUCCESS};

use super::{Run, run};
use crate::fixtures::{EncryptOnlyKms, in_memory, locator};

fn execute(kms: Arc<dyn KmsInterface>, input: PhpArray) -> Run {
    let clients = locator([("default", kms)]);
    let command = GenerateDataKeyCommand::command(Some(clients));
    run(command.unwrap(), input)
}

/// The JSON that a successful run prints.
struct Payload(PhpArray);

impl Payload {
    #[track_caller]
    fn of(run: &Run) -> Self {
        assert_eq!(SUCCESS, run.status, "{}", run.display);
        let decoded = php2rs_compatibility_tools::value::json::decode_assoc(
            run.display.trim().as_bytes(),
            512,
            false,
        );
        Self(decoded.unwrap().as_array().unwrap().clone())
    }

    fn get(&self, key: &str) -> Value {
        self.0.get(&key.into()).unwrap().clone()
    }

    fn bytes(&self, key: &str) -> Vec<u8> {
        let text = self.get(key).to_php_string().unwrap();
        base64::decode_strict(text.as_bytes()).unwrap()
    }

    /// The plaintext is what the wrapped form decrypts to.
    #[track_caller]
    fn assert_wraps(&self, kms: &InMemoryKms, aad: &[u8]) {
        let wrapped = Ciphertext::new(self.bytes("wrapped"), "app");
        assert_eq!(self.bytes("plaintext"), kms.decrypt(&wrapped, aad).unwrap());
    }
}

#[test]
fn testOutputIsJsonWithBothFormsAndMetadata() {
    let payload = Payload::of(&execute(in_memory(), php_array!["key-id" => "app"]));
    assert_eq!(Value::string("app"), payload.get("key_id"));
    assert_eq!(Value::Int(32), payload.get("length"));
    assert_eq!(32, payload.bytes("plaintext").len());
    assert_ne!(Value::string(""), payload.get("wrapped"));
}

#[test]
fn testWrappedFormDecryptsBackToThePlaintext() {
    let kms = in_memory();
    let run = execute(kms.clone(), php_array!["key-id" => "app"]);
    Payload::of(&run).assert_wraps(&kms, b"");
}

#[test]
fn testCustomLengthIsHonored() {
    let input = php_array!["key-id" => "app", "--length" => "64"];
    let payload = Payload::of(&execute(in_memory(), input));
    assert_eq!(Value::Int(64), payload.get("length"));
    assert_eq!(64, payload.bytes("plaintext").len());
}

#[test]
fn testTooShortLengthIsRejected() {
    let input = php_array!["key-id" => "app", "--length" => "8"];
    execute(in_memory(), input).assert(INVALID, "at least 16 bytes");
}

#[test]
fn testAadIsBoundToTheWrappedForm() {
    let kms = in_memory();
    let input = php_array!["key-id" => "app", "--aad" => "tenant=acme"];
    Payload::of(&execute(kms.clone(), input)).assert_wraps(&kms, b"tenant=acme");
}

#[test]
fn testKmsWithoutDataKeyCapabilityIsRejected() {
    execute(Arc::new(EncryptOnlyKms), php_array!["key-id" => "app"])
        .assert(FAILURE, "does not support data-key generation");
}
