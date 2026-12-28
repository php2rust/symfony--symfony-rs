//! The constructors of the transport factory and the webhook
//! request parser, which `NotifierBundle` defines as
//! services (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_notifier::dependency_injection::add_transport_factory;
use symfony_webhook::bundle::services::add_plain_request_parser;
use symfony_webhook::client::RequestParserInterface;

use crate::Lox24TransportFactory;
use crate::webhook::Lox24RequestParser;

const FACTORY: &str = "Symfony\\Component\\Notifier\\Bridge\\Lox24\\Lox24TransportFactory";
const PARSER: &str = "Symfony\\Component\\Notifier\\Bridge\\Lox24\\Webhook\\Lox24RequestParser";

/// `new Lox24RequestParser(...)`.
fn construct_parser(_: &PhpArray) -> Arc<dyn RequestParserInterface> {
    Arc::new(Lox24RequestParser)
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, Lox24TransportFactory::new);
    add_plain_request_parser(registry, PARSER, &[], construct_parser);
}
