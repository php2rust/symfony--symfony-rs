//! Port of the symfony/web-link component: PSR-13 links, a link
//! provider, the `Link` HTTP header (serializer and parser) and the
//! listener that adds a request's links to its response. See README.md
//! for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod event_listener;
pub mod generic_link_provider;
pub mod http_header_parser;
pub mod http_header_serializer;
pub mod link;

pub use generic_link_provider::GenericLinkProvider;
pub use http_header_parser::HttpHeaderParser;
pub use http_header_serializer::HttpHeaderSerializer;
pub use link::Link;
