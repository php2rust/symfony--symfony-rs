//! The tests of symfony/kmip-key-management.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod aead_test;
mod aes_gcm_siv_test;
mod cha_cha20_poly1305_test;
mod fixed_nonce_cipher;
mod kmip_integration_test;
mod kmip_kms_test;
mod kmip_wire_examples;
mod kmip_wire_examples_test;
mod protocol_client_test;
mod stream_transport_test;
mod support;
mod tls_server;
mod ttlv_test;
