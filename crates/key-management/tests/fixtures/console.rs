//! The console application that `command_pipe_test` runs in a process of its own.
//!
//! Upstream: symfony/key-management Tests/Fixtures/console.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::base64;
use php2rs_rustfony_key_management::KmsInterface;
use php2rs_rustfony_key_management::command::{DecryptCommand, EncryptCommand};
use php2rs_rustfony_key_management::container::KmsLocator;
use php2rs_rustfony_key_management::key_loader::InMemoryKeyLoader;
use php2rs_rustfony_key_management::local::OpenSslKms;
use symfony_console::application::Application;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let key = std::env::var("KMS_TEST_KEY").unwrap_or_default();
    let Some(key) = base64::decode_strict(key.as_bytes()).filter(|key| key.len() == 32) else {
        return Err(
            "The KMS_TEST_KEY environment variable must hold a base64-encoded 32-byte key.".into(),
        );
    };

    let keys = InMemoryKeyLoader::new([("app", key)]);
    let kms: Arc<dyn KmsInterface> = Arc::new(OpenSslKms::new(Arc::new(keys)));
    let clients = Arc::new(KmsLocator::new([("default", kms)]));

    let mut application = Application::default();
    application.add_command(EncryptCommand::command(Some(clients.clone()))?)?;
    application.add_command(DecryptCommand::command(Some(clients))?)?;
    let status = application.run_default()?;
    std::process::exit(i32::try_from(status)?);
}
