//! The `Client` namespace: parsing a webhook request into remote events.
//!
//! Upstream: none

mod abstract_request_parser;
mod request_clock;
mod request_parser;
mod request_parser_interface;

pub use abstract_request_parser::AbstractRequestParser;
pub use request_clock::RequestClock;
pub use request_parser::RequestParser;
pub use request_parser_interface::{Parsed, RequestParserInterface};
pub use symfony_clock::SharedClock;
