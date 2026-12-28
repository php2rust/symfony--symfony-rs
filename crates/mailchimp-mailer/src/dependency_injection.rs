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

use crate::remote_event::MailchimpPayloadConverter;
use crate::transport::MandrillTransportFactory;
use crate::webhook::MailchimpRequestParser;

const FACTORY: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailchimp\\Transport\\MandrillTransportFactory";
const PARSER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailchimp\\Webhook\\MailchimpRequestParser";
const CONVERTER: &str =
    "Symfony\\Component\\Mailer\\Bridge\\Mailchimp\\RemoteEvent\\MailchimpPayloadConverter";

/// `new MailchimpRequestParser(...)`.
fn construct_parser(_: &PhpArray) -> Arc<dyn RequestParserInterface> {
    Arc::new(MailchimpRequestParser::new(MailchimpPayloadConverter))
}

/// Gives `registry` the classes of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_transport_factory(registry, FACTORY, MandrillTransportFactory::new);
    add_request_parser(
        registry,
        (PARSER, CONVERTER),
        &[("converter", CONVERTER)],
        construct_parser,
    );
}
