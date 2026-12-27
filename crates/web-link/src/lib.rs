//! Port of the symfony/web-link component: PSR-13 links, a link
//! provider, the `Link` and `Link-Template` HTTP headers and the
//! `application/linkset+json` document (serializers and parsers), and the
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

#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod event_listener;
pub mod exception;
pub mod generic_link_provider;
pub mod http_header_parser;
pub mod http_header_serializer;
pub mod json_linkset_parser;
pub mod json_linkset_serializer;
pub mod link;
pub mod link_template_header_parser;
pub mod link_template_header_serializer;

pub use generic_link_provider::GenericLinkProvider;
pub use http_header_parser::HttpHeaderParser;
pub use http_header_serializer::HttpHeaderSerializer;
pub use json_linkset_parser::JsonLinksetParser;
pub use json_linkset_serializer::JsonLinksetSerializer;
pub use link::Link;
pub use link_template_header_parser::LinkTemplateHeaderParser;
pub use link_template_header_serializer::LinkTemplateHeaderSerializer;
