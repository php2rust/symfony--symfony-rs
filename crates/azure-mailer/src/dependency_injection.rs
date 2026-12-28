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

use crate::remote_event::AzurePayloadConverter;
use crate::transport::AzureTransportFactory;
use crate::webhook::AzureRequestParser;

const FACTORY: &str = "Symfony\\Component\\Mailer\\Bridge\\Azure\\Transport\\AzureTransportFactory";
const PARSER: &str = "Symfony\\Component\\Mailer\\Bridge\\Azure\\Webhook\\AzureRequestParser";
const CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Azure\\RemoteEvent\\AzurePayloadConverter";

/// `new AzureRequestParser(...)`.
fn construct_parser(_: &PhpArray) -> Arc<dyn RequestParserInterface> {
    Arc::new(AzureRequestParser::new(AzurePayloadConverter))
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, AzureTransportFactory::new);
    add_request_parser(
        registry,
        (PARSER, CONVERTER),
        &[("converter", CONVERTER)],
        construct_parser,
    );
}
