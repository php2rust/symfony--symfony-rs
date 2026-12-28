//! The constructors of the transport factory, the webhook request parser
//! and its payload converter, which `MailerBundle` defines as services
//! (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_mailer::dependency_injection::add_transport_factory;
use symfony_webhook::bundle::services::add_request_parser;
use symfony_webhook::client::RequestParserInterface;

use crate::remote_event::MailjetPayloadConverter;
use crate::transport::MailjetTransportFactory;
use crate::webhook::MailjetRequestParser;

const FACTORY: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailjet\\Transport\\MailjetTransportFactory";
const PARSER: &str = "Symfony\\Component\\Mailer\\Bridge\\Mailjet\\Webhook\\MailjetRequestParser";
const CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailjet\\RemoteEvent\\MailjetPayloadConverter";

/// `new MailjetRequestParser(...)`.
fn construct_parser(_: &PhpArray) -> Arc<dyn RequestParserInterface> {
    Arc::new(MailjetRequestParser::new(MailjetPayloadConverter))
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, MailjetTransportFactory::new);
    add_request_parser(
        registry,
        (PARSER, CONVERTER),
        &[("converter", CONVERTER)],
        construct_parser,
    );
}
