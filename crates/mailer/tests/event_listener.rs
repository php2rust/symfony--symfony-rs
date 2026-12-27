//! Tests of the `EventListener` namespace.
//!
//! Upstream: none

mod dkim_signed_message_listener_test;
mod envelope_listener_test;
mod in_memory_pgp_public_key_repository_test;
mod in_memory_smime_certificate_repository_test;
mod message_listener_test;
mod message_logger_listener_test;
#[cfg(feature = "messenger")]
mod messenger_transport_listener_test;
mod pgp_mime_encrypted_message_listener_test;
mod pgp_mime_sign_and_encrypt_listener_test;
mod pgp_mime_signed_message_listener_test;
mod signing_support;
mod smime_encrypted_message_listener_test;
mod smime_signed_message_listener_test;
