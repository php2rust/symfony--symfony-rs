//! Port of Symfony\Component\HttpKernel\Tests\EventListener\SerializeControllerResultListenerTest.php.
//!
//! The mocked `SerializerInterface` is a [`ResultSerializer`] that checks
//! its arguments (PHPUnit's `with()` compares loosely) and counts its
//! calls; the controllers carry the attributes PHP reflection gives them
//! (the class's, then the method's).
//!
//! Upstream: symfony/http-kernel Tests/EventListener/SerializeControllerResultListenerTest.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::iteration::{Generator, Keys, foreach};
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyKind,
};
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_http_kernel::controller::{Controller, ControllerResult, ResponseHandle};
use php2rs_rustfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use php2rs_rustfony_http_kernel::controller_attributes_listener::ControllerAttributesListener;
use php2rs_rustfony_http_kernel::event::{
    ControllerArgumentsEvent, ControllerArgumentsMetadata, ControllerEvent, ViewEvent,
};
use php2rs_rustfony_http_kernel::exception::{Throwable, message_of};
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents, KernelRef};
use php2rs_rustfony_http_kernel::serialize_attribute::{self, Serialize, SerializeObject};
use php2rs_rustfony_http_kernel::serialize_controller_result_attribute_listener::{
    Dependency, ResultMapper, ResultSerializer, ResultStreamWriter,
    SerializeControllerResultAttributeListener, SerializeError, TypeCache,
};
use rstest::rstest;
use symfony_cache::array_adapter::ArrayAdapter;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface};
use symfony_http_foundation::php::{Globals, OutputCall, set_globals, with_output};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_json_streamer::JsonStreamWriter;
use symfony_object_mapper::ObjectMapper;
use symfony_object_mapper::http_kernel::ResultMapperAdapter;
use symfony_object_mapper::php::{self as php_classes, Body, UserClass};
use symfony_type_info::Type;
use symfony_type_info::class_table::{self, ClassKind, ClassSource};
use symfony_type_info::type_resolver::{TypeResolver, TypeResolverInterface};

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;

const RESPONSE_BODY: &str = "{\"productId\": 10}";

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

pub fn kernel() -> KernelRef {
    Arc::new(StubKernel)
}

const NAMESPACE: &str = "Symfony\\Component\\HttpKernel\\Tests\\EventListener\\";

fn product_created_class() -> String {
    format!("{NAMESPACE}ProductCreated")
}

fn product_view_class() -> String {
    format!("{NAMESPACE}ProductView")
}

/// Declares `ProductCreated` and `ProductView` (`public function
/// __construct(public readonly int $productId)`), and the documented
/// methods of the stream controllers.
fn declare_classes() {
    static DECLARED: LazyLock<()> = LazyLock::new(|| {
        for name in [product_created_class(), product_view_class()] {
            let mut info = ClassInfo::new(&name).method(
                MethodInfo::new("__construct")
                    .parameter(ParameterInfo::new("productId").typed("int")),
            );
            info.properties = vec![PropertyInfo {
                class: name,
                kind: PropertyKind::Readonly,
                ..PropertyInfo::new("productId").typed("int")
            }];
            class_table::declare_with_source(
                info.clone(),
                ClassKind::Class,
                ClassSource {
                    promoted_properties: vec!["productId".to_owned()],
                    ..ClassSource::default()
                },
            );
            php_classes::declare(
                UserClass::new(info)
                    .promoted(&["productId"])
                    .body("__construct", Body::Statements(Vec::new())),
            );
        }
        for (class, method) in [
            ("StreamApiController", "list"),
            ("InvokableStreamApiController", "__invoke"),
        ] {
            class_table::declare_with_source(
                ClassInfo::new(&format!("{NAMESPACE}{class}"))
                    .method(MethodInfo::new(method).returns("array")),
                ClassKind::Class,
                ClassSource {
                    method_doc_comments: vec![(
                        method.to_owned(),
                        "/**\n     * @return list<ProductCreated>\n     */".to_owned(),
                    )],
                    ..ClassSource::default()
                },
            );
        }
    });
    LazyLock::force(&DECLARED);
}

/// `new $class($productId)`.
fn product(class: &str, product_id: i64) -> Value {
    declare_classes();
    Value::Object(php_classes::new_instance(class, &[Value::Int(product_id)]).unwrap())
}

/// `new ProductCreated($productId)`.
fn created(product_id: i64) -> Value {
    product(&product_created_class(), product_id)
}

/// `new ProductView($productId)`.
fn view(product_id: i64) -> Value {
    product(&product_view_class(), product_id)
}

/// `new ProductCreated(10)`.
fn product_created() -> Value {
    created(10)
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

fn as_serializer(serializer: &Arc<MockSerializer>) -> Arc<dyn ResultSerializer> {
    serializer.clone()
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
                ..Serialize::default()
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
    view_event_of(product_created(), request, controller_event)
}

pub fn view_event_of(
    controller_result: Value,
    request: &RequestHandle,
    controller_event: ControllerEvent,
) -> ViewEvent {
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
        controller_result,
        Some(ControllerArgumentsMetadata::new(
            controller_event,
            arguments_event,
        )),
    )
}

/// `$listener->onView(new ControllerAttributeEvent($attribute,
/// $viewEvent))`: the view event as the listener left it.
pub fn on_view(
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

    let listener = SerializeControllerResultAttributeListener::new(as_serializer(&serializer));
    let mut headers = PhpArray::new();
    headers.insert("X-Test-Header", Value::from("abc"));
    let attribute = Serialize {
        code: 201,
        headers,
        context: context("foo", "bar"),
        ..Serialize::default()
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

    let listener = SerializeControllerResultAttributeListener::new(as_serializer(&serializer));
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
            as_serializer(&serializer),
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
    let thrown = php2rs_rustfony_http_kernel::exception::to_thrown(
        &*listener.on_view(&mut event).unwrap_err(),
    );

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
    let listener = SerializeControllerResultAttributeListener::new(as_serializer(&serializer));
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
    let listener = SerializeControllerResultAttributeListener::new(Arc::new(
        symfony_serializer::http_kernel::ResultSerializerAdapter(serializer),
    )
        as Arc<dyn ResultSerializer>);
    let mut event = ControllerAttributeEvent::new(
        Serialize::default().value(),
        AttributeKernelEvent::View(view_event),
    );
    let thrown = php2rs_rustfony_http_kernel::exception::to_thrown(
        &*listener.on_view(&mut event).unwrap_err(),
    );

    assert_eq!(
        (thrown.class.as_str(), thrown.message.as_bytes()),
        (
            "Symfony\\Component\\HttpKernel\\Exception\\UnsupportedMediaTypeHttpException",
            b"Unsupported format \"xml\".".as_slice()
        )
    );
}

// --- `map` and `stream` ---

/// `$this->createViewEvent($controllerResult, $controller)`.
fn create_view_event(controller_result: Value, controller: Option<Controller>) -> ViewEvent {
    let request = Handle::new(Request::default());
    let controller = controller.unwrap_or_else(get_api_controller);
    let controller_event =
        ControllerEvent::new(kernel(), controller, request.clone(), Some(MAIN_REQUEST));
    view_event_of(controller_result, &request, controller_event)
}

/// `[new StreamApiController(), $method]`, or `new
/// InvokableStreamApiController()`.
fn stream_controller(class: &'static str, method: &str, return_type: Option<&str>) -> Controller {
    declare_classes();
    let class = format!("{NAMESPACE}{class}");
    let mut reflection = MethodInfo::new(method);
    reflection.class.clone_from(&class);
    if let Some(return_type) = return_type {
        reflection = reflection.returns(return_type);
    }
    Controller::new(|_| Ok(ControllerResult::Value(product_created())))
        .with_name(format!("{class}::{method}"))
        .with_reflection(reflection)
}

fn show() -> Controller {
    stream_controller(
        "StreamApiController",
        "show",
        Some(&product_created_class()),
    )
}

fn untyped() -> Controller {
    stream_controller("StreamApiController", "untyped", None)
}

fn list() -> Controller {
    stream_controller("StreamApiController", "list", Some("array"))
}

fn invokable() -> Controller {
    stream_controller("InvokableStreamApiController", "__invoke", Some("array"))
}

/// `new ObjectMapper()`.
fn object_mapper() -> Arc<dyn ResultMapper> {
    declare_classes();
    Arc::new(ResultMapperAdapter(ObjectMapper::new()))
}

/// `JsonStreamWriter::create([], $this->streamWritersDir)`: the port
/// keeps the generated writers in memory.
fn stream_writer() -> Arc<dyn ResultStreamWriter> {
    declare_classes();
    Arc::new(JsonStreamWriter::create(Vec::new(), None))
}

/// `TypeResolver::create()`.
pub fn type_resolver() -> Arc<dyn TypeResolverInterface> {
    Arc::new(TypeResolver::create(None))
}

/// `fn () => $this->fail('The dependency should not be resolved.')`.
pub fn unexpected<T: ?Sized>() -> Dependency<T> {
    Dependency::lazy(|| panic!("The dependency should not be resolved."))
}

/// `$this->createStub(SerializerInterface::class)`.
fn stub_serializer() -> Arc<dyn ResultSerializer> {
    as_serializer(&MockSerializer::new(Value::Null, PhpArray::new()))
}

/// `new SerializeControllerResultAttributeListener(null, null,
/// $streamWriter)`.
fn stream_listener() -> SerializeControllerResultAttributeListener {
    SerializeControllerResultAttributeListener::new(None).with_stream_writer(stream_writer())
}

/// `new Serialize(map: ProductView::class)`.
fn mapped() -> Serialize {
    Serialize {
        map: Some(product_view_class()),
        ..Serialize::default()
    }
}

/// `new Serialize(stream: true)`.
fn streamed() -> Serialize {
    Serialize {
        stream: true,
        ..Serialize::default()
    }
}

/// `new Serialize(map: ProductView::class, stream: true)`.
fn mapped_and_streamed() -> Serialize {
    Serialize {
        stream: true,
        ..mapped()
    }
}

/// What `$listener->onView(...)` throws.
fn on_view_error(
    listener: &SerializeControllerResultAttributeListener,
    attribute: Serialize,
    view_event: ViewEvent,
) -> (String, String) {
    let mut event =
        ControllerAttributeEvent::new(attribute.value(), AttributeKernelEvent::View(view_event));
    let e = listener.on_view(&mut event).unwrap_err();
    (
        php2rs_rustfony_http_kernel::exception::to_thrown(&*e).class,
        message_of(&*e).to_string_lossy().into_owned(),
    )
}

/// `self::getStreamedContent($viewEvent->getResponse())`.
pub fn streamed_content(event: &ViewEvent) -> String {
    set_globals(Globals::default());
    let response = event.get_response().unwrap();
    response.with_mut(|r| r.send_content().map(|_| ())).unwrap();
    with_output(|o| {
        o.calls
            .iter()
            .filter_map(|call| match call {
                OutputCall::Echo(text) => Some(text.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect()
    })
}

fn content_of(event: &ViewEvent) -> Option<String> {
    response_parts(event, "Content-Type").1
}

#[test]
fn testMapControllerResult() {
    let serializer = MockSerializer::new(view(10), PhpArray::new());
    let listener = SerializeControllerResultAttributeListener::new(as_serializer(&serializer))
        .with_object_mapper(object_mapper());
    let event = on_view(
        &listener,
        mapped().value(),
        create_view_event(created(10), None),
    );

    assert_eq!(
        (Some(RESPONSE_BODY.to_owned()), 1),
        (content_of(&event), serializer.calls())
    );
}

/// `['a' => $a, 'b' => null, 'c' => $c]`.
fn with_null(a: Value, c: Value) -> Value {
    let mut array = PhpArray::new();
    array.insert("a", a);
    array.insert("b", Value::Null);
    array.insert("c", c);
    Value::Array(array)
}

#[test]
fn testMapEachItemOfAnArrayControllerResult() {
    let serializer = MockSerializer::new(with_null(view(1), view(3)), PhpArray::new());
    let listener = SerializeControllerResultAttributeListener::new(as_serializer(&serializer))
        .with_object_mapper(object_mapper());
    let event = on_view(
        &listener,
        mapped().value(),
        create_view_event(with_null(created(1), created(3)), None),
    );

    assert_eq!(
        (Some(RESPONSE_BODY.to_owned()), 1),
        (content_of(&event), serializer.calls())
    );
}

/// The serializer of
/// `testMapEachItemOfAGeneratorControllerResultLazily()`.
struct LazySerializer(Arc<AtomicBool>);

impl ResultSerializer for LazySerializer {
    fn serialize(&self, data: &Value, _: &str, _: &PhpArray) -> Result<PhpString, SerializeError> {
        assert!(!self.0.load(Ordering::SeqCst));
        let object = data.as_object().unwrap();
        assert_eq!("Generator", object.class());

        let mut items = PhpArray::new();
        for pair in foreach(object.as_ref(), Keys::With).unwrap().unwrap() {
            let (key, item) = pair.unwrap();
            items.insert(Key::from_value(&key).unwrap(), item);
        }
        let mut expected = PhpArray::new();
        expected.insert("a", view(1));
        expected.insert("b", view(2));
        assert!(loose_equals(&Value::Array(expected), &Value::Array(items)));

        Ok(PhpString::from("{}"))
    }
}

#[test]
fn testMapEachItemOfAGeneratorControllerResultLazily() {
    let started = Arc::new(AtomicBool::new(false));
    let start = Arc::clone(&started);
    let controller_result =
        Generator::object([("a", 1), ("b", 2)].into_iter().map(move |(key, id)| {
            start.store(true, Ordering::SeqCst);
            Ok((Value::from(key), created(id)))
        }));
    let serializer: Arc<dyn ResultSerializer> = Arc::new(LazySerializer(started));
    let listener = SerializeControllerResultAttributeListener::new(serializer)
        .with_object_mapper(object_mapper());
    let event = on_view(
        &listener,
        mapped().value(),
        create_view_event(controller_result, None),
    );

    assert_eq!(Some("{}".to_owned()), content_of(&event));
}

/// The message for a component that is not installed.
fn missing(component: &str, option: &str) -> String {
    format!(
        "The \"symfony/{component}\" component is required to use the {option}\"#[{}]\" attribute. Try running \"composer require symfony/{component}\".",
        serialize_attribute::CLASS
    )
}

#[test]
fn testMapRequiresTheObjectMapper() {
    let listener = SerializeControllerResultAttributeListener::new(stub_serializer());

    assert_eq!(
        (
            "LogicException".to_owned(),
            missing("object-mapper", "\"map\" option of the ")
        ),
        on_view_error(&listener, mapped(), create_view_event(created(10), None))
    );
}

#[test]
fn testStreamControllerResult() {
    let mut headers = PhpArray::new();
    headers.insert("X-Test-Header", Value::from("abc"));
    let attribute = Serialize {
        code: 201,
        headers,
        ..streamed()
    };
    let event = on_view(
        &stream_listener(),
        attribute.value(),
        create_view_event(created(10), Some(show())),
    );

    let response = event.get_response().unwrap();
    assert!(response.with(|r| r.stream().is_some()));
    let (status, _, content_type) = response_parts(&event, "Content-Type");
    let (_, _, test_header) = response_parts(&event, "X-Test-Header");
    assert_eq!(
        (201, Some("application/json"), Some("abc")),
        (status, content_type.as_deref(), test_header.as_deref())
    );
    assert_eq!("{\"productId\":10}", streamed_content(&event));
}

#[test]
fn testStreamControllerResultMappedToAClass() {
    let controller_result = Generator::object(
        [1, 2]
            .into_iter()
            .map(|id| Ok((Value::Int(id - 1), created(id)))),
    );
    let listener = stream_listener().with_object_mapper(object_mapper());
    let event = on_view(
        &listener,
        mapped_and_streamed().value(),
        create_view_event(controller_result, Some(untyped())),
    );

    assert_eq!(
        "[{\"productId\":1},{\"productId\":2}]",
        streamed_content(&event)
    );
}

#[test]
fn testStreamNullControllerResultMappedToAClass() {
    let listener = stream_listener().with_object_mapper(object_mapper());
    let event = on_view(
        &listener,
        mapped_and_streamed().value(),
        create_view_event(Value::Null, Some(untyped())),
    );

    assert_eq!("null", streamed_content(&event));
}

/// `The "stream" option ... requires the "map" option or a return type on
/// the controller:`.
fn requires_a_type() -> String {
    format!(
        "The \"stream\" option of the \"#[{}]\" attribute requires the \"map\" option or a return type on the controller:",
        serialize_attribute::CLASS
    )
}

#[test]
fn testStreamRequiresTheTypeOfTheControllerResult() {
    let (class, message) = on_view_error(
        &stream_listener(),
        streamed(),
        create_view_event(created(10), Some(untyped())),
    );

    assert_eq!("LogicException", class);
    assert!(message.starts_with(&requires_a_type()), "{message}");
}

#[rstest]
#[case::method(list())]
#[case::invokable(invokable())]
fn testStreamCachesTheReturnTypeOfTheController(#[case] controller: Controller) {
    let cache = Arc::new(ArrayAdapter::new());
    let stream_writer = stream_writer();
    let listener = |type_resolver: Dependency<dyn TypeResolverInterface>| {
        SerializeControllerResultAttributeListener::new(None)
            .with_stream_writer(Arc::clone(&stream_writer))
            .with_type_resolver(type_resolver)
            .with_type_cache(Arc::clone(&cache) as Arc<dyn TypeCache>)
    };
    let stream = |listener: &SerializeControllerResultAttributeListener, id: i64| {
        let result = Value::Array(PhpArray::list([created(id)]));
        streamed_content(&on_view(
            listener,
            streamed().value(),
            create_view_event(result, Some(controller.clone())),
        ))
    };

    assert_eq!(
        "[{\"productId\":1}]",
        stream(&listener(type_resolver().into()), 1)
    );
    assert_eq!("[{\"productId\":2}]", stream(&listener(unexpected()), 2));
}

#[test]
fn testStreamDoesNotCacheTheReturnTypeOfAnAnonymousFunction() {
    let controller = Controller::new(|_| Ok(ControllerResult::Value(product_created())))
        .with_reflection(
            MethodInfo::new("{closure:SerializeControllerResultListenerTest.php:327}")
                .returns(&product_created_class()),
        );
    let listener = stream_listener()
        .with_type_resolver(type_resolver())
        .with_type_cache(unexpected());
    let event = on_view(
        &listener,
        streamed().value(),
        create_view_event(created(10), Some(controller)),
    );

    assert_eq!("{\"productId\":10}", streamed_content(&event));
}

/// The mocked pool: a miss for each key, and `save()` is never called.
struct NeverSaved;

impl TypeCache for NeverSaved {
    fn get(&self, _: &[u8]) -> Result<Option<Type>, Throwable> {
        Ok(None)
    }

    fn save(&self, _: &[u8], _: Type) -> Result<(), Throwable> {
        panic!("save() is never called")
    }
}

#[test]
fn testStreamDoesNotCacheAnUnsupportedReturnType() {
    let listener = stream_listener()
        .with_type_resolver(type_resolver())
        .with_type_cache(Arc::new(NeverSaved) as Arc<dyn TypeCache>);
    let (class, message) = on_view_error(
        &listener,
        streamed(),
        create_view_event(created(10), Some(untyped())),
    );

    assert_eq!("LogicException", class);
    assert!(message.starts_with(&requires_a_type()), "{message}");
}

#[test]
fn testStreamRequiresTheJsonFormat() {
    let view_event = create_view_event(created(10), Some(show()));
    view_event
        .get_request()
        .with_mut(|r| r.set_request_format(Some(PhpString::from("xml"))));

    assert_eq!(
        (
            "Symfony\\Component\\HttpKernel\\Exception\\UnsupportedMediaTypeHttpException"
                .to_owned(),
            "Unsupported format \"xml\".".to_owned()
        ),
        on_view_error(&stream_listener(), streamed(), view_event)
    );
}

#[test]
fn testStreamRequiresTheJsonStreamer() {
    let listener = SerializeControllerResultAttributeListener::new(stub_serializer());

    assert_eq!(
        (
            "LogicException".to_owned(),
            missing("json-streamer", "\"stream\" option of the ")
        ),
        on_view_error(
            &listener,
            streamed(),
            create_view_event(created(10), Some(show()))
        )
    );
}

#[test]
fn testSerializeDoesNotResolveTheStreamingDependencies() {
    let serializer = MockSerializer::new(view(10), PhpArray::new());
    let given = as_serializer(&serializer);
    let listener = SerializeControllerResultAttributeListener::new(Dependency::lazy(move || {
        Some(Arc::clone(&given))
    }))
    .with_object_mapper(Dependency::lazy(|| Some(object_mapper())))
    .with_stream_writer(unexpected())
    .with_type_resolver(unexpected());
    let event = on_view(
        &listener,
        mapped().value(),
        create_view_event(created(10), None),
    );

    assert_eq!(
        (Some(RESPONSE_BODY.to_owned()), 1),
        (content_of(&event), serializer.calls())
    );
}

#[test]
fn testStreamDoesNotResolveTheSerializer() {
    let listener = SerializeControllerResultAttributeListener::new(unexpected())
        .with_object_mapper(unexpected())
        .with_stream_writer(Dependency::lazy(|| Some(stream_writer())))
        .with_type_resolver(Dependency::lazy(|| Some(type_resolver())));
    let event = on_view(
        &listener,
        streamed().value(),
        create_view_event(created(10), Some(show())),
    );

    assert_eq!("{\"productId\":10}", streamed_content(&event));
}

#[rstest]
#[case::serializer(Serialize::default(), false, "serializer", "")]
#[case::object_mapper(mapped(), true, "object-mapper", "\"map\" option of the ")]
#[case::stream_writer(streamed(), false, "json-streamer", "\"stream\" option of the ")]
fn testDependencyResolvedToNull(
    #[case] attribute: Serialize,
    #[case] with_serializer: bool,
    #[case] component: &str,
    #[case] option: &str,
) {
    let listener = SerializeControllerResultAttributeListener::new(Dependency::lazy(move || {
        with_serializer.then(stub_serializer)
    }))
    .with_object_mapper(Dependency::lazy(|| None))
    .with_stream_writer(Dependency::lazy(|| None))
    .with_type_resolver(Dependency::lazy(|| None));

    assert_eq!(
        ("LogicException".to_owned(), missing(component, option)),
        on_view_error(
            &listener,
            attribute,
            create_view_event(created(10), Some(show()))
        )
    );
}
