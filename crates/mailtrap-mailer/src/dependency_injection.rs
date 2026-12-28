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

use crate::remote_event::MailtrapPayloadConverter;
use crate::transport::MailtrapTransportFactory;
use crate::webhook::MailtrapRequestParser;

const FACTORY: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailtrap\\Transport\\MailtrapTransportFactory";
const PARSER: &str = "Symfony\\Component\\Mailer\\Bridge\\Mailtrap\\Webhook\\MailtrapRequestParser";
const CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailtrap\\RemoteEvent\\MailtrapPayloadConverter";

/// `new MailtrapRequestParser(...)`.
fn construct_parser(_: &PhpArray) -> Arc<dyn RequestParserInterface> {
    Arc::new(MailtrapRequestParser::new(MailtrapPayloadConverter))
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, MailtrapTransportFactory::new);
    add_request_parser(
        registry,
        (PARSER, CONVERTER),
        &[("converter", CONVERTER)],
        construct_parser,
    );
}
