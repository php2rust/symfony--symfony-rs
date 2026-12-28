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

use crate::remote_event::TurboSmtpPayloadConverter;
use crate::transport::TurboSmtpTransportFactory;
use crate::webhook::TurboSmtpRequestParser;

const FACTORY: &str =
    "Symfony\\Component\\Mailer\\Bridge\\TurboSmtp\\Transport\\TurboSmtpTransportFactory";
const PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\TurboSmtp\\Webhook\\TurboSmtpRequestParser";
const CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\TurboSmtp\\RemoteEvent\\TurboSmtpPayloadConverter";

/// `new TurboSmtpRequestParser(...)`.
fn construct_parser(_: &PhpArray) -> Arc<dyn RequestParserInterface> {
    Arc::new(TurboSmtpRequestParser::new(TurboSmtpPayloadConverter))
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, TurboSmtpTransportFactory::new);
    add_request_parser(
        registry,
        (PARSER, CONVERTER),
        &[("converter", CONVERTER)],
        construct_parser,
    );
}
