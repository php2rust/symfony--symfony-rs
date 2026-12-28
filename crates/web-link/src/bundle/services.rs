//! The run-time constructors of the services of `WebLinkBundle`
//! (feature `dependency-injection`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::bundle_support::service::{
    Service, add_class, argument, type_error,
};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_event_dispatcher::dependency_injection::{CallableObject, declare_subscriber};

use crate::event_listener::add_link_header_listener::{self, AddLinkHeaderListener};
use crate::{
    HttpHeaderParser, HttpHeaderSerializer, JsonLinksetParser, JsonLinksetSerializer,
    LinkTemplateHeaderParser, LinkTemplateHeaderSerializer,
};

const HTTP_HEADER_PARSER: &str = "Symfony\\Component\\WebLink\\HttpHeaderParser";
const HTTP_HEADER_SERIALIZER: &str = "Symfony\\Component\\WebLink\\HttpHeaderSerializer";
const JSON_LINKSET_PARSER: &str = "Symfony\\Component\\WebLink\\JsonLinksetParser";
const JSON_LINKSET_SERIALIZER: &str = "Symfony\\Component\\WebLink\\JsonLinksetSerializer";
const LINK_TEMPLATE_HEADER_PARSER: &str = "Symfony\\Component\\WebLink\\LinkTemplateHeaderParser";
const LINK_TEMPLATE_HEADER_SERIALIZER: &str =
    "Symfony\\Component\\WebLink\\LinkTemplateHeaderSerializer";

/// A class without constructor arguments.
fn simple<T: Default + Send + Sync + 'static>(registry: &mut ClassRegistry, class: &'static str) {
    add_class(registry, class, &[], move |_| {
        Ok(Service::new(class, T::default()).into_value())
    });
}

/// Declares the constructors of the serializers, the parsers and the
/// listener to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    simple::<HttpHeaderSerializer>(registry, HTTP_HEADER_SERIALIZER);
    simple::<HttpHeaderParser>(registry, HTTP_HEADER_PARSER);
    simple::<LinkTemplateHeaderSerializer>(registry, LINK_TEMPLATE_HEADER_SERIALIZER);
    simple::<LinkTemplateHeaderParser>(registry, LINK_TEMPLATE_HEADER_PARSER);
    simple::<JsonLinksetSerializer>(registry, JSON_LINKSET_SERIALIZER);
    simple::<JsonLinksetParser>(registry, JSON_LINKSET_PARSER);

    declare_subscriber(
        registry,
        add_link_header_listener::CLASS,
        AddLinkHeaderListener::get_subscribed_events(),
    );
    add_class(
        registry,
        add_link_header_listener::CLASS,
        &[],
        |arguments| {
            let class = add_link_header_listener::CLASS;
            let serializer = match argument(arguments, 0, "serializer") {
                Value::Null => HttpHeaderSerializer,
                given => *Service::<HttpHeaderSerializer>::of(&given).ok_or_else(|| {
                    type_error(class, 0, "serializer", HTTP_HEADER_SERIALIZER, &given)
                })?,
            };
            let template_serializer = match argument(arguments, 1, "templateSerializer") {
                Value::Null => LinkTemplateHeaderSerializer,
                given => *Service::<LinkTemplateHeaderSerializer>::of(&given).ok_or_else(|| {
                    type_error(
                        class,
                        1,
                        "templateSerializer",
                        LINK_TEMPLATE_HEADER_SERIALIZER,
                        &given,
                    )
                })?,
            };
            Ok(Value::new_object(CallableObject::subscriber(Arc::new(
                AddLinkHeaderListener::new(serializer, template_serializer),
            ))))
        },
    );
}
