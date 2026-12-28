//! The constructors of the transport factory and the webhook
//! request parser, which `NotifierBundle` defines as
//! services (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_notifier::dependency_injection::add_transport_factory;
use symfony_webhook::bundle::services::add_plain_request_parser;
use symfony_webhook::client::RequestParserInterface;

use crate::TwilioTransportFactory;
use crate::webhook::TwilioRequestParser;

const FACTORY: &str = "Symfony\\Component\\Notifier\\Bridge\\Twilio\\TwilioTransportFactory";
const PARSER: &str = "Symfony\\Component\\Notifier\\Bridge\\Twilio\\Webhook\\TwilioRequestParser";

/// `new TwilioRequestParser(...)`.
fn construct_parser(_: &PhpArray) -> Arc<dyn RequestParserInterface> {
    Arc::new(TwilioRequestParser)
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, TwilioTransportFactory::new);
    add_plain_request_parser(registry, PARSER, &[], construct_parser);
}
