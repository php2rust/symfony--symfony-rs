//! The ported tests of symfony/key-management, as one test binary.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

// Other crates' tests share files of this directory: they name this crate
// by its dependency key.
extern crate php2rs_rustfony_key_management as symfony_key_management;

mod base64_url_safe_test;
mod blind_index_test;
mod ciphertext_test;
mod command;
mod composite_kms_test;
mod configuration_test;
mod data_collector_test;
mod data_key_handle_test;
mod data_key_test;
mod debug;
mod dsn_test;
mod envelope_encrypter_test;
mod envelope_format_test;
mod envelope_normalizer_test;
mod envelope_test;
mod factory_registry_test;
mod fixtures;
mod key_loader_test;
mod key_management_bundle_extension_test;
mod key_management_bundle_test;
mod key_material_test;
mod local;
mod services;
mod stored_data_key_test;
mod stored_envelope_encrypter_test;
mod stored_payload_key_test;
mod support;
mod test;
