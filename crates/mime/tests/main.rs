//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod common;
mod crypto;

mod add_mime_type_guesser_pass_test;
mod address_test;
mod character_stream_test;
mod draft_email_test;
mod email_test;
mod encoder;
mod file_binary_mime_type_guesser_test;
mod fileinfo_mime_type_guesser_test;
mod fileinfo_recorded;
mod group_test;
mod header;
mod html_to_text_converter;
mod message_converter_test;
mod message_test;
mod mime_bundle_test;
mod mime_types_object_test;
mod mime_types_test;
mod objects_by_name;
mod part;
mod php;
mod raw_message_test;
mod test;
