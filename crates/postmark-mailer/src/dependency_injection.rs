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

use crate::remote_event::PostmarkPayloadConverter;
use crate::transport::PostmarkTransportFactory;
use crate::webhook::PostmarkRequestParser;

const FACTORY: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Postmark\\Transport\\PostmarkTransportFactory";
const PARSER: &str = "Symfony\\Component\\Mailer\\Bridge\\Postmark\\Webhook\\PostmarkRequestParser";
const CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Postmark\\RemoteEvent\\PostmarkPayloadConverter";

/// `new PostmarkRequestParser(...)`.
fn construct_parser(arguments: &PhpArray) -> Arc<dyn RequestParserInterface> {
    let allowed = argument(arguments, 1, "allowedIPs");
    let parser = match allowed.as_array() {
        Some(ips) => PostmarkRequestParser::with_allowed_ips(
            PostmarkPayloadConverter,
            ips.values().map(config::string),
        ),
        None => PostmarkRequestParser::new(PostmarkPayloadConverter),
    };
    Arc::new(parser)
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, PostmarkTransportFactory::new);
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
        &config::strings(PostmarkRequestParser::PROVIDER_IPS).into(),
    );
}
