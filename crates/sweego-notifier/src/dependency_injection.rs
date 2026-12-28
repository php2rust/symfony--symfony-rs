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

use crate::SweegoTransportFactory;
use crate::webhook::SweegoRequestParser;

const FACTORY: &str = "Symfony\\Component\\Notifier\\Bridge\\Sweego\\SweegoTransportFactory";
const PARSER: &str = "Symfony\\Component\\Notifier\\Bridge\\Sweego\\Webhook\\SweegoRequestParser";
const CLOCK_INTERFACE: &str = "Psr\\Clock\\ClockInterface";

/// `new SweegoRequestParser(...)`.
fn construct_parser(arguments: &PhpArray) -> Arc<dyn RequestParserInterface> {
    let parser = SweegoRequestParser::default();
    Arc::new(match clock_of(&argument(arguments, 0, "clock")) {
        Some(clock) => parser.with_clock(clock),
        None => parser,
    })
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, SweegoTransportFactory::new);
    add_plain_request_parser(
        registry,
        PARSER,
        &[("clock", CLOCK_INTERFACE)],
        construct_parser,
    );
}
