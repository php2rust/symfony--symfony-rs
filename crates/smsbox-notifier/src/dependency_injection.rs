//! The constructors of the transport factory and the webhook
//! request parser, which `NotifierBundle` defines as
//! services (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_dependency_injection::bundle_support::config;
use symfony_dependency_injection::bundle_support::service::argument;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_notifier::dependency_injection::add_transport_factory;
use symfony_webhook::bundle::services::add_plain_request_parser;
use symfony_webhook::client::RequestParserInterface;

use crate::SmsboxTransportFactory;
use crate::webhook::SmsboxRequestParser;

const FACTORY: &str = "Symfony\\Component\\Notifier\\Bridge\\Smsbox\\SmsboxTransportFactory";
const PARSER: &str = "Symfony\\Component\\Notifier\\Bridge\\Smsbox\\Webhook\\SmsboxRequestParser";

/// `new SmsboxRequestParser(...)`.
fn construct_parser(arguments: &PhpArray) -> Arc<dyn RequestParserInterface> {
    let allowed = argument(arguments, 0, "allowedIPs");
    Arc::new(
        allowed
            .as_array()
            .map_or_else(SmsboxRequestParser::default, |ips| {
                SmsboxRequestParser::new(ips.values().map(config::string))
            }),
    )
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, SmsboxTransportFactory::new);
    add_plain_request_parser(
        registry,
        PARSER,
        &[("allowedIPs", "array")],
        construct_parser,
    );
}
