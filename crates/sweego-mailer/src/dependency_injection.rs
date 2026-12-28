//! The constructors of the transport factory, the webhook request parser
//! and its payload converter, which `MailerBundle` defines as services
//! (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_clock::object::clock_of;
use symfony_dependency_injection::bundle_support::service::argument;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_mailer::dependency_injection::add_transport_factory;
use symfony_webhook::bundle::services::add_request_parser;
use symfony_webhook::client::RequestParserInterface;

use crate::remote_event::SweegoPayloadConverter;
use crate::transport::SweegoTransportFactory;
use crate::webhook::SweegoRequestParser;

const FACTORY: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Sweego\\Transport\\SweegoTransportFactory";
const PARSER: &str = "Symfony\\Component\\Mailer\\Bridge\\Sweego\\Webhook\\SweegoRequestParser";
const CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Sweego\\RemoteEvent\\SweegoPayloadConverter";
const CLOCK_INTERFACE: &str = "Psr\\Clock\\ClockInterface";

/// `new SweegoRequestParser(...)`.
fn construct_parser(arguments: &PhpArray) -> Arc<dyn RequestParserInterface> {
    let parser = SweegoRequestParser::new(SweegoPayloadConverter);
    let parser = match clock_of(&argument(arguments, 1, "clock")) {
        Some(clock) => parser.with_clock(clock),
        None => parser,
    };
    Arc::new(parser)
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, SweegoTransportFactory::new);
    add_request_parser(
        registry,
        (PARSER, CONVERTER),
        &[("converter", CONVERTER), ("clock", CLOCK_INTERFACE)],
        construct_parser,
    );
}
