//! Port of Symfony\Component\HttpKernel\Tests\EventListener\SerializeControllerResultListenerTest.php.
//!
//! The mocked `SerializerInterface` is a [`ResultSerializer`] that checks
//! its arguments (PHPUnit's `with()` compares loosely) and counts its
//! calls; the controllers carry the attributes PHP reflection gives them
//! (the class's, then the method's).
//!
//! Upstream: symfony/http-kernel Tests/EventListener/SerializeControllerResultListenerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::compare::loose_equals;
use php_value::{Handle, PhpArray, PhpObject, PhpString, Value};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, ResponseHandle};
use symfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use symfony_http_kernel::controller_attributes_listener::ControllerAttributesListener;
use symfony_http_kernel::event::{
    ControllerArgumentsEvent, ControllerArgumentsMetadata, ControllerEvent, ViewEvent,
};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents, KernelRef};
use symfony_http_kernel::serialize_attribute::{self, Serialize, SerializeObject};
use symfony_http_kernel::serialize_controller_result_attribute_listener::{
    ResultSerializer, SerializeControllerResultAttributeListener, SerializeError,
};

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;

const RESPONSE_BODY: &str = "{\"productId\": 10}";

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

fn kernel() -> KernelRef {
    Arc::new(StubKernel)
}

/// `ProductCreated`.
#[derive(Debug)]
struct ProductCreated {
    product_id: i64,
}

impl PhpObject for ProductCreated {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\ProductCreated"
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("productId", Value::Int(self.product_id));
        properties
    }
}

/// `new ProductCreated(10)`.
fn product_created() -> Value {
    Value::new_object(ProductCreated { product_id: 10 })
}

/// A `['key' => 'value']` array.
fn context(key: &str, value: &str) -> PhpArray {
    let mut context = PhpArray::new();
    context.insert(key, Value::from(value));
    context
}

/// The mocked serializer: `expects($this->once())->method('serialize')
/// ->with($data, 'json', $context)->willReturn($responseBody)`.
struct MockSerializer {
    data: Value,
    context: PhpArray,
    calls: Mutex<usize>,
}

impl MockSerializer {
    fn new(data: Value, context: PhpArray) -> Arc<Self> {
        Arc::new(Self {
            data,
            context,
            calls: Mutex::new(0),
        })
    }

    fn calls(&self) -> usize {
        *self.calls.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ResultSerializer for MockSerializer {
    fn serialize(
        &self,
        data: &Value,
        format: &str,
        context: &PhpArray,
    ) -> Result<PhpString, SerializeError> {
        *self.calls.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        assert!(loose_equals(data, &self.data));
        assert_eq!(format, "json");
        assert!(loose_equals(
            &Value::Array(context.clone()),
            &Value::Array(self.context.clone())
        ));
        Ok(PhpString::from(RESPONSE_BODY))
    }
}

/// A controller object of `class`.
#[derive(Debug)]
struct ControllerObject(&'static str);

impl PhpObject for ControllerObject {
    fn class(&self) -> &str {
        self.0
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `new $class()` as an invokable controller with `attributes`.
fn controller(class: &'static str, attributes: Vec<Value>) -> Controller {
    Controller::new(|_| Ok(ControllerResult::Value(product_created())))
        .with_name(format!("{class}::__invoke"))
        .with_callable(Value::Array(PhpArray::list([
            Value::new_object(ControllerObject(class)),
            Value::from("__invoke"),
        ])))
        .with_attributes(attributes)
}

/// `new GetApiController()`.
fn get_api_controller() -> Controller {
    let mut headers = PhpArray::new();
    headers.insert("X-Test-Header", Value::from("abc"));
    controller(
        "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\GetApiController",
        vec![
            Serialize {
                code: 201,
                headers,
                context: context("foo", "bar"),
            }
            .value(),
        ],
    )
}

/// `new ClassLevelSerializeController()`.
fn class_level_serialize_controller() -> Controller {
    controller(
        "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\ClassLevelSerializeController",
        vec![
            Serialize {
                code: 201,
                context: context("foo", "bar"),
                ..Serialize::default()
            }
            .value(),
        ],
    )
}

/// `new BothLevelsSerializeController()`.
fn both_levels_serialize_controller() -> Controller {
    controller(
        "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\BothLevelsSerializeController",
        vec![
            Serialize {
                code: 201,
                context: context("level", "class"),
                ..Serialize::default()
            }
            .value(),
            Serialize {
                code: 202,
                context: context("level", "method"),
                ..Serialize::default()
            }
            .value(),
        ],
    )
}

/// `new ViewEvent($kernel, $request, $requestType, $controllerResult,
/// new ControllerArgumentsMetadata($controllerEvent, new
/// ControllerArgumentsEvent($kernel, $controller, [], $request,
/// $requestType)))`.
fn view_event(request: &RequestHandle, controller_event: ControllerEvent) -> ViewEvent {
    let arguments_event = ControllerArgumentsEvent::new(
        kernel(),
        ControllerEvent::new(
            kernel(),
            controller_event.get_controller(),
            request.clone(),
            Some(MAIN_REQUEST),
        ),
        Vec::new(),
        request.clone(),
        Some(MAIN_REQUEST),
    );
    ViewEvent::new(
        kernel(),
        request.clone(),
        MAIN_REQUEST,
        product_created(),
        Some(ControllerArgumentsMetadata::new(
            controller_event,
            arguments_event,
        )),
    )
}

/// `$listener->onView(new ControllerAttributeEvent($attribute,
/// $viewEvent))`: the view event as the listener left it.
fn on_view(
    listener: &SerializeControllerResultAttributeListener,
    attribute: Value,
    view_event: ViewEvent,
) -> ViewEvent {
    let mut event =
        ControllerAttributeEvent::new(attribute, AttributeKernelEvent::View(view_event));
    listener.on_view(&mut event).unwrap();
    match event.kernel_event {
        AttributeKernelEvent::View(view_event) => view_event,
        _ => unreachable!("the listener keeps the view event"),
    }
}

/// `$viewEvent->getResponse()`'s status code, content and the given
/// header.
fn response_parts(event: &ViewEvent, header: &str) -> (i64, Option<String>, Option<String>) {
    let response = event.get_response().unwrap();
    response.with(|r| {
        (
            r.get_status_code(),
            r.get_content()
                .map(|c| String::from_utf8_lossy(c.as_bytes()).into_owned()),
            r.headers()
                .get(header, None)
                .map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned()),
        )
    })
}

#[test]
fn testSerializeAttribute() {
    let serializer = MockSerializer::new(product_created(), context("foo", "bar"));
    let request = Handle::new(Request::default());
    let controller = get_api_controller();
    let view_event = view_event(
        &request,
        ControllerEvent::new(kernel(), controller, request.clone(), Some(MAIN_REQUEST)),
    );

    let listener = SerializeControllerResultAttributeListener::new(Some(serializer.clone()));
    let mut headers = PhpArray::new();
    headers.insert("X-Test-Header", Value::from("abc"));
    let attribute = Serialize {
        code: 201,
        headers,
        context: context("foo", "bar"),
    }
    .value();
    let view_event = on_view(&listener, attribute, view_event);

    assert_eq!(
        (
            response_parts(&view_event, "X-Test-Header"),
            serializer.calls()
        ),
        (
            (201, Some(RESPONSE_BODY.to_owned()), Some("abc".to_owned())),
            1
        )
    );
}

#[test]
fn testSerializeAttributeOnClass() {
    let request = Handle::new(Request::default());
    let controller = class_level_serialize_controller();

    let controller_event =
        ControllerEvent::new(kernel(), controller, request.clone(), Some(MAIN_REQUEST));
    let attributes = controller_event.get_attributes(Some(serialize_attribute::CLASS));
    let attributes: Vec<Value> = attributes.iter().map(|(_, a)| a.clone()).collect();
    let code = SerializeObject::of(&attributes[0]).map(|a| a.code);

    let serializer = MockSerializer::new(product_created(), context("foo", "bar"));
    let view_event = view_event(&request, controller_event);

    let listener = SerializeControllerResultAttributeListener::new(Some(serializer.clone()));
    let view_event = on_view(&listener, attributes[0].clone(), view_event);
    let (status, content, _) = response_parts(&view_event, "X-Test-Header");

    assert_eq!(
        (attributes.len(), code, status, content, serializer.calls()),
        (1, Some(201), 201, Some(RESPONSE_BODY.to_owned()), 1)
    );
}

#[test]
fn testMethodLevelAttributeTakesPrecedenceOverClassLevel() {
    let request = Handle::new(Request::default());
    let controller = both_levels_serialize_controller();
    let serializer = MockSerializer::new(product_created(), context("level", "method"));

    let controller_event =
        ControllerEvent::new(kernel(), controller, request.clone(), Some(MAIN_REQUEST));
    let mut view_event = view_event(&request, controller_event);

    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_subscriber(Arc::new(SerializeControllerResultAttributeListener::new(
            Some(serializer.clone()),
        )))
        .unwrap();

    let listener = ControllerAttributesListener::new(vec![(
        KernelEvents::VIEW.to_owned(),
        vec![serialize_attribute::CLASS.to_owned()],
    )]);
    listener
        .after_controller(&mut view_event, KernelEvents::VIEW, &dispatcher)
        .unwrap();
    let (status, content, _) = response_parts(&view_event, "X-Test-Header");

    assert_eq!(
        (status, content, serializer.calls()),
        (202, Some(RESPONSE_BODY.to_owned()), 1)
    );
}

#[test]
fn listener_without_serializer_throws_a_logic_exception() {
    // Not upstream's: `new SerializeControllerResultAttributeListener(null)`.
    let request = Handle::new(Request::default());
    let controller_event = ControllerEvent::new(
        kernel(),
        get_api_controller(),
        request.clone(),
        Some(MAIN_REQUEST),
    );
    let view_event = view_event(&request, controller_event);
    let listener = SerializeControllerResultAttributeListener::new(None);
    let mut event = ControllerAttributeEvent::new(
        Serialize::default().value(),
        AttributeKernelEvent::View(view_event),
    );
    let thrown =
        symfony_http_kernel::exception::to_thrown(&*listener.on_view(&mut event).unwrap_err());

    assert_eq!(
        (thrown.class.as_str(), thrown.message.as_bytes()),
        (
            "LogicException",
            format!(
                "The \"symfony/serializer\" component is required to use the \"#[{}]\" attribute. Try running \"composer require symfony/serializer\".",
                serialize_attribute::CLASS
            )
            .as_bytes()
        )
    );
}

#[test]
fn content_type_comes_from_the_request_format() {
    // Not upstream's: `mergeHeaders()` adds the format's MIME type.
    let serializer = MockSerializer::new(product_created(), PhpArray::new());
    let request = Handle::new(Request::default());
    let controller_event = ControllerEvent::new(
        kernel(),
        get_api_controller(),
        request.clone(),
        Some(MAIN_REQUEST),
    );
    let view_event = view_event(&request, controller_event);
    let listener = SerializeControllerResultAttributeListener::new(Some(serializer));
    let view_event = on_view(&listener, Serialize::default().value(), view_event);

    assert_eq!(
        response_parts(&view_event, "Content-Type"),
        (
            200,
            Some(RESPONSE_BODY.to_owned()),
            Some("application/json".to_owned())
        )
    );
}

#[test]
fn unsupported_format_is_an_unsupported_media_type_http_exception() {
    // Not upstream's: the `UnsupportedFormatException` catch block, with
    // the real serializer (JSON only) and a request in the `xml` format.
    let serializer = symfony_serializer::Serializer::new(
        Vec::new(),
        vec![
            Arc::new(symfony_serializer::encoder::JsonEncoder::default())
                as symfony_serializer::Component,
        ],
        PhpArray::new(),
    )
    .unwrap();
    let request = Handle::new(Request::default());
    request.with_mut(|r| r.set_request_format(Some(PhpString::from("xml"))));
    let controller_event = ControllerEvent::new(
        kernel(),
        get_api_controller(),
        request.clone(),
        Some(MAIN_REQUEST),
    );
    let view_event = view_event(&request, controller_event);
    let listener = SerializeControllerResultAttributeListener::new(Some(Arc::new(
        symfony_serializer::http_kernel::ResultSerializerAdapter(serializer),
    )));
    let mut event = ControllerAttributeEvent::new(
        Serialize::default().value(),
        AttributeKernelEvent::View(view_event),
    );
    let thrown =
        symfony_http_kernel::exception::to_thrown(&*listener.on_view(&mut event).unwrap_err());

    assert_eq!(
        (thrown.class.as_str(), thrown.message.as_bytes()),
        (
            "Symfony\\Component\\HttpKernel\\Exception\\UnsupportedMediaTypeHttpException",
            b"Unsupported format \"xml\".".as_slice()
        )
    );
}
