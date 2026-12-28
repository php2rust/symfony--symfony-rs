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

use crate::remote_event::MailgunPayloadConverter;
use crate::transport::MailgunTransportFactory;
use crate::webhook::MailgunRequestParser;

const FACTORY: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailgun\\Transport\\MailgunTransportFactory";
const PARSER: &str = "Symfony\\Component\\Mailer\\Bridge\\Mailgun\\Webhook\\MailgunRequestParser";
const CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailgun\\RemoteEvent\\MailgunPayloadConverter";
const CLOCK_INTERFACE: &str = "Psr\\Clock\\ClockInterface";

/// `new MailgunRequestParser(...)`.
fn construct_parser(arguments: &PhpArray) -> Arc<dyn RequestParserInterface> {
    let parser = MailgunRequestParser::new(MailgunPayloadConverter);
    let parser = match clock_of(&argument(arguments, 1, "clock")) {
        Some(clock) => parser.with_clock(clock),
        None => parser,
    };
    Arc::new(parser)
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, MailgunTransportFactory::new);
    add_request_parser(
        registry,
        (PARSER, CONVERTER),
        &[("converter", CONVERTER), ("clock", CLOCK_INTERFACE)],
        construct_parser,
    );
}
