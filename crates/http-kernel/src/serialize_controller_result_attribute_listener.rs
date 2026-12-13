//! Port of
//! Symfony\Component\HttpKernel\EventListener\SerializeControllerResultAttributeListener.php:
//! makes the response of a controller that has a `#[Serialize]` attribute
//! by serializing its result in the request format.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/SerializeControllerResultAttributeListener.php
//!
//! symfony/serializer depends on this crate (for its data collector), so
//! the listener is given a [`ResultSerializer`]: the serializer crate
//! implements it behind its `http-kernel` feature.

use std::sync::{Arc, LazyLock};

use php_value::{Handle, Key, PhpArray, PhpString, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;

use crate::controller_attribute_event::{AttributeKernelEvent, ControllerAttributeEvent};
use crate::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};
use crate::http_kernel::{KernelEvents, foundation, header_values_of};
use crate::serialize_attribute::{self, Serialize, SerializeObject};

/// `Symfony\Component\HttpKernel\EventListener\SerializeControllerResultAttributeListener`.
pub const CLASS: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\SerializeControllerResultAttributeListener";

/// `KernelEvents::VIEW.'.'.Serialize::class`.
static VIEW_EVENT: LazyLock<String> =
    LazyLock::new(|| format!("{}.{}", KernelEvents::VIEW, serialize_attribute::CLASS));

/// What `SerializerInterface::serialize()` threw.
#[derive(Debug, Clone)]
pub enum SerializeError {
    /// `UnsupportedFormatException`, with its `getPrevious()`.
    UnsupportedFormat { previous: Option<Throwable> },
    /// Anything else.
    Other(Throwable),
}

/// `SerializerInterface`: what the listener calls.
pub trait ResultSerializer: Send + Sync {
    /// `serialize($data, $format, $context)`.
    ///
    /// # Errors
    ///
    /// What the serializer throws.
    fn serialize(
        &self,
        data: &Value,
        format: &str,
        context: &PhpArray,
    ) -> Result<PhpString, SerializeError>;
}

/// `SerializeControllerResultAttributeListener`.
#[derive(Clone, Default)]
pub struct SerializeControllerResultAttributeListener {
    serializer: Option<Arc<dyn ResultSerializer>>,
}

impl std::fmt::Debug for SerializeControllerResultAttributeListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SerializeControllerResultAttributeListener")
            .field("serializer", &self.serializer.is_some())
            .finish()
    }
}

impl SerializeControllerResultAttributeListener {
    /// `new SerializeControllerResultAttributeListener($serializer)`.
    pub fn new(serializer: Option<Arc<dyn ResultSerializer>>) -> Self {
        Self { serializer }
    }

    /// `onView($event)`.
    ///
    /// # Errors
    ///
    /// A `\LogicException` without a serializer, an
    /// `UnsupportedMediaTypeHttpException` for a format the serializer
    /// does not support, and what the serializer or the response throws.
    pub fn on_view(&self, event: &mut ControllerAttributeEvent) -> Result<(), Throwable> {
        let Some(attribute) = SerializeObject::of(&event.attribute).cloned() else {
            return Ok(());
        };
        let AttributeKernelEvent::View(kernel_event) = &mut event.kernel_event else {
            return Ok(());
        };

        let Some(serializer) = &self.serializer else {
            return Err(PhpException::new(
                PhpClass::LogicException,
                format!(
                    "The \"symfony/serializer\" component is required to use the \"#[{}]\" attribute. Try running \"composer require symfony/serializer\".",
                    serialize_attribute::CLASS
                ),
            )
            .throwable());
        };

        let request = kernel_event.get_request().clone();
        let format = request
            .with_mut(|r| r.get_request_format(Some("json")))
            .map_err(foundation)?
            .unwrap_or_default();
        let format = String::from_utf8_lossy(format.as_bytes()).into_owned();

        let data = match serializer.serialize(
            kernel_event.get_controller_result(),
            &format,
            &attribute.context,
        ) {
            Ok(data) => data,
            Err(SerializeError::UnsupportedFormat { previous }) => {
                return Err(HttpException::unsupported_media_type(HttpArgs {
                    message: PhpString::from(format!("Unsupported format \"{format}\".")),
                    previous,
                    ..HttpArgs::default()
                })
                .throwable());
            }
            Err(SerializeError::Other(e)) => return Err(e),
        };

        let headers = merge_headers(&attribute, &request, &format);
        let headers = ResponseHeaderBag::new(header_values_of(&headers)?).map_err(foundation)?;
        let response = Response::new(Some(data), attribute.code, headers).map_err(foundation)?;

        kernel_event.set_response(Handle::new(response));
        Ok(())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(VIEW_EVENT.as_str(), Subscription::Method("onView"))]
    }
}

/// `mergeHeaders($attribute, $request, $format)`: the attribute's headers
/// with lowercase names, and a `content-type` for the format when they
/// have none.
fn merge_headers(
    attribute: &Serialize,
    request: &symfony_http_foundation::request_stack::RequestHandle,
    format: &str,
) -> PhpArray {
    let mut headers = PhpArray::new();
    for (name, value) in attribute.headers.iter() {
        let name = name.to_value().to_php_string().unwrap_or_default();
        headers.insert(
            Key::from_bytes(&name.as_bytes().to_ascii_lowercase()),
            value.clone(),
        );
    }

    if !headers.contains_key(&Key::from("content-type")) {
        let mime_type = request.with(|r| r.get_mime_type(format.as_bytes()));
        headers.insert("content-type", mime_type.map_or(Value::Null, Value::String));
    }

    headers
}

impl Callable for SerializeControllerResultAttributeListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        let result = match method {
            "onView" => match event.downcast_mut::<ControllerAttributeEvent>() {
                Some(event) => self.on_view(event),
                None => Err(PhpException::new(
                    PhpClass::TypeError,
                    format!(
                        "{CLASS}::onView(): Argument #1 ($event) must be of type {}",
                        ControllerAttributeEvent::CLASS
                    ),
                )
                .throwable()),
            },
            other => return Err(UndefinedMethod::error(CLASS, other)),
        };
        result.map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
    }
}

impl EventSubscriber for SerializeControllerResultAttributeListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
