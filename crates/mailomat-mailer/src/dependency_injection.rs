//! The constructors of the transport factory, the webhook request parser
//! and its payload converter, which `MailerBundle` defines as services
//! (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_compatibility_tools::value::ops::to_int;
use symfony_clock::object::clock_of;
use symfony_dependency_injection::bundle_support::service::argument;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_mailer::dependency_injection::add_transport_factory;
use symfony_webhook::bundle::services::add_request_parser;
use symfony_webhook::client::RequestParserInterface;

use crate::remote_event::MailomatPayloadConverter;
use crate::transport::MailomatTransportFactory;
use crate::webhook::MailomatRequestParser;

const FACTORY: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailomat\\Transport\\MailomatTransportFactory";
const PARSER: &str = "Symfony\\Component\\Mailer\\Bridge\\Mailomat\\Webhook\\MailomatRequestParser";
const CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailomat\\RemoteEvent\\MailomatPayloadConverter";
const CLOCK_INTERFACE: &str = "Psr\\Clock\\ClockInterface";

/// `new MailomatRequestParser(...)`.
fn construct_parser(arguments: &PhpArray) -> Arc<dyn RequestParserInterface> {
    let tolerance = argument(arguments, 1, "timestampTolerance");
    let tolerance = if tolerance.is_null() {
        43200
    } else {
        to_int(&tolerance)
    };
    let parser = MailomatRequestParser::new(MailomatPayloadConverter, tolerance);
    let parser = match clock_of(&argument(arguments, 2, "clock")) {
        Some(clock) => parser.with_clock(clock),
        None => parser,
    };
    Arc::new(parser)
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, MailomatTransportFactory::new);
    add_request_parser(
        registry,
        (PARSER, CONVERTER),
        &[
            ("converter", CONVERTER),
            ("timestampTolerance", "int"),
            ("clock", CLOCK_INTERFACE),
        ],
        construct_parser,
    );
}
