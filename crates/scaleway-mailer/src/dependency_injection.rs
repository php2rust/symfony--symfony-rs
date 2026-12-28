//! The constructors of the transport factory, the webhook request parser
//! and its payload converter, which `MailerBundle` defines as services
//! (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_cache::dependency_injection::pool_of;
use symfony_cache::proxy_adapter::ProxyAdapter;
use symfony_clock::object::clock_of;
use symfony_dependency_injection::bundle_support::service::{argument, string_argument};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_http_client::HttpClientInterface;
use symfony_http_client::dependency_injection::services::{
    HTTP_CLIENT_INTERFACE, HttpClientObject,
};
use symfony_mailer::dependency_injection::add_transport_factory;
use symfony_webhook::bundle::services::add_request_parser;
use symfony_webhook::client::RequestParserInterface;

use crate::remote_event::ScalewayPayloadConverter;
use crate::transport::ScalewayTransportFactory;
use crate::webhook::ScalewayRequestParser;

const FACTORY: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Scaleway\\Transport\\ScalewayTransportFactory";
const PARSER: &str = "Symfony\\Component\\Mailer\\Bridge\\Scaleway\\Webhook\\ScalewayRequestParser";
const CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Scaleway\\RemoteEvent\\ScalewayPayloadConverter";
const CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\CacheInterface";
const CLOCK_INTERFACE: &str = "Psr\\Clock\\ClockInterface";

/// `new ScalewayRequestParser(...)`.
fn construct_parser(arguments: &PhpArray) -> Arc<dyn RequestParserInterface> {
    let client = HttpClientObject::of(&argument(arguments, 1, "httpClient"))
        .map(|client| Arc::new(client) as Arc<dyn HttpClientInterface>);
    let mut parser = ScalewayRequestParser::new(ScalewayPayloadConverter, client);
    if let Some(pool) = pool_of(&argument(arguments, 2, "cache")) {
        // the pool as a `CacheInterface`
        if let Ok(cache) = ProxyAdapter::new(pool, b"", 0) {
            parser = parser.with_cache(Arc::new(cache));
        }
    }
    if let Some(trust_chain) = string_argument(arguments, 3, "trustChain")
        .and_then(|path| php2rs_compatibility_tools::value::path::to_path(path.as_bytes()))
    {
        parser = parser.with_trust_chain(trust_chain);
    }
    let parser = match clock_of(&argument(arguments, 4, "clock")) {
        Some(clock) => parser.with_clock(clock),
        None => parser,
    };
    Arc::new(parser)
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, ScalewayTransportFactory::new);
    add_request_parser(
        registry,
        (PARSER, CONVERTER),
        &[
            ("converter", CONVERTER),
            ("httpClient", HTTP_CLIENT_INTERFACE),
            ("cache", CACHE_INTERFACE),
            ("trustChain", "string"),
            ("clock", CLOCK_INTERFACE),
        ],
        construct_parser,
    );
}
