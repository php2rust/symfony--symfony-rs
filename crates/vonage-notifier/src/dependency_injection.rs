//! The constructors of the transport factory and the webhook
//! request parser, which `NotifierBundle` defines as
//! services (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_clock::object::clock_of;
use symfony_dependency_injection::bundle_support::service::argument;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_notifier::dependency_injection::add_transport_factory;
use symfony_webhook::bundle::services::add_plain_request_parser;
use symfony_webhook::client::RequestParserInterface;

use crate::VonageTransportFactory;
use crate::webhook::VonageRequestParser;

const FACTORY: &str = "Symfony\\Component\\Notifier\\Bridge\\Vonage\\VonageTransportFactory";
const PARSER: &str = "Symfony\\Component\\Notifier\\Bridge\\Vonage\\Webhook\\VonageRequestParser";
const CLOCK_INTERFACE: &str = "Psr\\Clock\\ClockInterface";

/// `new VonageRequestParser(...)`.
fn construct_parser(arguments: &PhpArray) -> Arc<dyn RequestParserInterface> {
    let parser = VonageRequestParser::default();
    Arc::new(match clock_of(&argument(arguments, 0, "clock")) {
        Some(clock) => parser.with_clock(clock),
        None => parser,
    })
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, VonageTransportFactory::new);
    add_plain_request_parser(
        registry,
        PARSER,
        &[("clock", CLOCK_INTERFACE)],
        construct_parser,
    );
}
