//! The constructors of the transport factory, the webhook request parser
//! and its payload converter, which `MailerBundle` defines as services
//! (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_dependency_injection::bundle_support::config;
use symfony_dependency_injection::bundle_support::service::argument;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_mailer::dependency_injection::add_transport_factory;
use symfony_webhook::bundle::services::{add_class_constant, add_request_parser};
use symfony_webhook::client::RequestParserInterface;

use crate::remote_event::BrevoPayloadConverter;
use crate::transport::BrevoTransportFactory;
use crate::webhook::BrevoRequestParser;

const FACTORY: &str = "Symfony\\Component\\Mailer\\Bridge\\Brevo\\Transport\\BrevoTransportFactory";
const PARSER: &str = "Symfony\\Component\\Mailer\\Bridge\\Brevo\\Webhook\\BrevoRequestParser";
const CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Brevo\\RemoteEvent\\BrevoPayloadConverter";

/// `new BrevoRequestParser(...)`.
fn construct_parser(arguments: &PhpArray) -> Arc<dyn RequestParserInterface> {
    let allowed = argument(arguments, 1, "allowedIPs");
    let parser = match allowed.as_array() {
        Some(ips) => {
            BrevoRequestParser::new(BrevoPayloadConverter, ips.values().map(config::string))
        }
        None => BrevoRequestParser::default(),
    };
    Arc::new(parser)
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, BrevoTransportFactory::new);
    add_request_parser(
        registry,
        (PARSER, CONVERTER),
        &[("converter", CONVERTER), ("allowedIPs", "array")],
        construct_parser,
    );
    add_class_constant(
        registry,
        PARSER,
        "PROVIDER_IPS",
        &config::strings(BrevoRequestParser::PROVIDER_IPS).into(),
    );
}
