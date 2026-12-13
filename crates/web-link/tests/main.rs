//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

mod event_listener;
mod generic_link_provider_test;
mod http_header_parser_test;
mod http_header_serializer_test;
mod link_test;
