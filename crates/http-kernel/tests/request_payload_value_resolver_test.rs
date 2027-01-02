//! Port of Symfony\Component\HttpKernel\Tests\Controller\ArgumentResolver\RequestPayloadValueResolverTest.php.
//!
//! The serializer and the validator are the real ones, through their
//! `http-kernel` adapters. PHPUnit's mocks are [`MockValidator`] (a
//! validator that records its `validate()` calls and fails the test on an
//! unexpected one) and [`ThrowingSerializer`] (the `SerializerDenormalizer`
//! stub whose `deserialize()` throws). The DTO classes of the test file
//! are declared in `common/payload_fixtures.rs`.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/RequestPayloadValueResolverTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::object::{Closure, GenericObject};
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface;
use php2rs_rustfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use php2rs_rustfony_http_kernel::controller_attributes_listener::ControllerAttributesListener;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::event::{ControllerArgumentsEvent, ControllerEvent};
use php2rs_rustfony_http_kernel::exception::{
    HttpException, PhpClass, PhpException, Throwable, instance_of, message_of,
};
use php2rs_rustfony_http_kernel::http_kernel::KernelEvents;
use php2rs_rustfony_http_kernel::map_payload_attribute::{MapQueryString, MapRequestPayload};
use php2rs_rustfony_http_kernel::request_payload_value_resolver::{
    PayloadError, PayloadSerializer, PayloadValidator, PayloadViolationList,
    RequestPayloadValueResolver,
};
use rstest::rstest;
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface as _, EventDispatcher, EventDispatcherInterface as _,
    Listener,
};
use symfony_expression_language::expression::Expression;
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_http_foundation::request::{Content, Create, Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::uploaded_file::UploadedFile;
use symfony_property_info::PropertyInfoExtractor;
use symfony_property_info::extractor::{PhpStanExtractor, ReflectionExtractor};
use symfony_serializer::encoder::csv_encoder::{AS_COLLECTION_KEY, CsvEncoder};
use symfony_serializer::encoder::xml_encoder::XmlEncoder;
use symfony_serializer::encoder::{DecoderInterface, JsonEncoder};
use symfony_serializer::exception::Error as SerializerError;
use symfony_serializer::http_kernel::{
    PayloadSerializerAdapter, UploadedFileDenormalizer, payload_error,
};
use symfony_serializer::mapping::factory::ClassMetadataFactory;
use symfony_serializer::mapping::loader::AttributeLoader;
use symfony_serializer::name_converter::CamelCaseToSnakeCaseNameConverter;
use symfony_serializer::normalizer::{
    ArrayDenormalizer, BackedEnumNormalizer, DenormalizerInterface, NormalizerInterface,
    ObjectNormalizer, ObjectNormalizerArgs, SupportedTypes, SupportedTypesInterface,
};
use symfony_serializer::{Component, Context, Serializer, SerializerComponent};
use symfony_validator::constraint_violation::ConstraintViolation;
use symfony_validator::constraint_violation_list::ConstraintViolationList;
use symfony_validator::constraints::group_sequence::GroupSequence;
use symfony_validator::exception::{Class as ValidatorClass, Error as ValidatorError};
use symfony_validator::http_kernel::{
    self as validator_adapter, PayloadValidatorAdapter, ViolationList,
};
use symfony_validator::validator_builder::ValidatorBuilder;

use crate::event_fixtures::{MAIN_REQUEST, empty_closure, equals, kernel, method_callable};
use crate::payload_fixtures::{self, class, get, new, set};

const NEAR_MISS: &str = "Symfony\\Component\\HttpKernel\\Exception\\NearMissValueResolverException";
const BUZ: &str = "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Attribute\\Buz";
const CONTROLLER_ATTRIBUTES_CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Controller\\ControllerAttributesController";
const BASIC_TYPES_CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Controller\\BasicTypesController";

/// `self::FIXTURES_BASE_PATH`.
fn fixtures_base_path() -> String {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../upstream/symfony/http-kernel/Tests/Fixtures/Controller/ArgumentResolver/UploadedFile"
    )
    .to_owned()
}

/// Whether `upstream/` is fetched; a note on stderr when it is not.
fn upstream_fetched() -> bool {
    let fetched = std::path::Path::new(&fixtures_base_path()).is_dir();
    if !fetched {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
    }
    fetched
}

// ---------------------------------------------------------------------
// The serializer
// ---------------------------------------------------------------------

/// `new ObjectNormalizer()`, or `new ObjectNormalizer(null, null, null,
/// new ReflectionExtractor())`.
fn object_normalizer(reflection: bool) -> Component {
    payload_fixtures::declare();
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        property_type_extractor: reflection.then(|| Arc::new(ReflectionExtractor::default()) as _),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    Arc::new(normalizer)
}

fn json() -> Component {
    Arc::new(JsonEncoder::default())
}

/// `new Serializer($normalizers, $encoders)`.
fn serializer(normalizers: Vec<Component>, encoders: Vec<Component>) -> Arc<dyn PayloadSerializer> {
    payload_fixtures::declare();
    let serializer = Serializer::new(normalizers, encoders, PhpArray::new()).unwrap();
    Arc::new(PayloadSerializerAdapter(serializer))
}

/// `new Serializer([new ObjectNormalizer()], ['json' => new
/// JsonEncoder()])`.
fn object_json_serializer() -> Arc<dyn PayloadSerializer> {
    serializer(vec![object_normalizer(false)], vec![json()])
}

/// `$this->createStub(SerializerDenormalizer::class)` whose
/// `deserialize()` throws `$exception`.
struct ThrowingSerializer(SerializerError);

impl PayloadSerializer for ThrowingSerializer {
    fn denormalize(
        &self,
        _: &Value,
        _: &str,
        _: Option<&str>,
        _: &PhpArray,
    ) -> Result<Value, PayloadError> {
        Ok(Value::Null)
    }

    fn deserialize(
        &self,
        _: &PhpString,
        _: &str,
        _: &str,
        _: &PhpArray,
    ) -> Result<Value, PayloadError> {
        Err(payload_error(self.0.clone()))
    }
}

/// `RequestPayloadDenormalizer`: denormalizes a `RequestPayload` into
/// `$payload`.
#[derive(Debug)]
struct RequestPayloadDenormalizer {
    payload: Value,
}

impl SupportedTypesInterface for RequestPayloadDenormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![(class("RequestPayload"), Some(true))]
    }
}

impl DenormalizerInterface for RequestPayloadDenormalizer {
    fn denormalize(
        &self,
        _: Value,
        _: &str,
        _: Option<&str>,
        _: &Context,
    ) -> symfony_serializer::Result<Value> {
        Ok(self.payload.clone())
    }

    fn supports_denormalization(
        &self,
        _: &Value,
        ty: &str,
        _: Option<&str>,
        _: &Context,
    ) -> symfony_serializer::Result<bool> {
        Ok(class("RequestPayload") == ty)
    }
}

impl SerializerComponent for RequestPayloadDenormalizer {
    fn debug_type(&self) -> String {
        class("RequestPayloadDenormalizer")
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}

// ---------------------------------------------------------------------
// The validator
// ---------------------------------------------------------------------

/// `(new ValidatorBuilder())->getValidator()`, with
/// `enableAttributeMapping()` when `attributes`.
fn validator(attributes: bool) -> Arc<dyn PayloadValidator> {
    payload_fixtures::declare();
    let mut builder = ValidatorBuilder::new();
    if attributes {
        builder.enable_attribute_mapping().unwrap();
    }
    Arc::new(PayloadValidatorAdapter(builder.get_validator()))
}

/// `$this->createMock(ValidatorInterface::class)`: `validate()` returns
/// `$returns`; a call when `never` fails the test.
struct MockValidator {
    never: bool,
    returns: ConstraintViolationList,
    calls: Mutex<Vec<(Value, Value, Value)>>,
}

impl MockValidator {
    /// `->expects($this->never())->method('validate')`.
    fn never() -> Arc<Self> {
        Arc::new(Self {
            never: true,
            returns: ConstraintViolationList::default(),
            calls: Mutex::default(),
        })
    }

    /// `->method('validate')->willReturn($returns)`.
    fn returning(returns: ConstraintViolationList) -> Arc<Self> {
        Arc::new(Self {
            never: false,
            returns,
            calls: Mutex::default(),
        })
    }

    /// `->willReturn(new ConstraintViolationList())`.
    fn valid() -> Arc<Self> {
        Self::returning(ConstraintViolationList::default())
    }

    /// The `validate()` calls: value, constraints, groups.
    fn calls(&self) -> Vec<(Value, Value, Value)> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl PayloadValidator for MockValidator {
    fn violation_list(&self) -> Box<dyn PayloadViolationList> {
        Box::new(ViolationList::default())
    }

    fn validate(
        &self,
        value: &Value,
        constraints: &Value,
        groups: &Value,
    ) -> Result<Box<dyn PayloadViolationList>, Throwable> {
        assert!(!self.never, "validate() was not expected to be called");
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((value.clone(), constraints.clone(), groups.clone()));
        Ok(Box::new(ViolationList(self.returns.clone())))
    }

    fn validate_at_path(
        &self,
        _: &str,
        value: &Value,
        constraints: &Value,
        groups: &Value,
    ) -> Result<Box<dyn PayloadViolationList>, Throwable> {
        self.validate(value, constraints, groups)
    }

    fn all(&self, constraints: &Value) -> Result<Value, Throwable> {
        validator_adapter::all(constraints)
    }

    fn validation_failed(&self, value: &Value, violations: &dyn PayloadViolationList) -> Throwable {
        validator_adapter::validation_failed(value, violations)
    }
}

// ---------------------------------------------------------------------
// Requests, arguments, events
// ---------------------------------------------------------------------

/// `Request::create($uri, $method, $parameters, [], $files, $server,
/// $content)`.
fn create(
    uri: &str,
    method: &str,
    parameters: PhpArray,
    files: PhpArray,
    server: PhpArray,
    content: Option<&str>,
) -> RequestHandle {
    let request = Request::create_with(
        uri,
        Create {
            method: Some(PhpString::from(method)),
            parameters,
            files,
            server,
            content: content.map_or(Content::Null, |c| Content::String(PhpString::from(c))),
            ..Create::default()
        },
    )
    .unwrap();
    Handle::new(request)
}

/// `['CONTENT_TYPE' => $content_type]`.
fn content_type(content_type: &str) -> PhpArray {
    php_array! { "CONTENT_TYPE" => content_type }
}

/// `Request::create('/', 'POST', [], [], [], ['CONTENT_TYPE' =>
/// 'application/json'], $content)`.
fn post_json(content: Option<&str>) -> RequestHandle {
    create(
        "/",
        "POST",
        PhpArray::new(),
        PhpArray::new(),
        content_type("application/json"),
        content,
    )
}

/// `new Request([], $request, [], [], [], $server)`.
fn new_request(request: PhpArray, server: PhpArray) -> RequestHandle {
    Handle::new(
        Request::new(Parameters {
            request,
            server,
            ..Parameters::default()
        })
        .unwrap(),
    )
}

/// `new ArgumentMetadata($name, $type, $isVariadic, $hasDefaultValue,
/// $defaultValue, $isNullable, [$attribute::class => $attribute])`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "ArgumentMetadata's constructor"
)]
fn argument(
    name: &str,
    ty: Option<&str>,
    is_variadic: bool,
    default_value: Option<Value>,
    is_nullable: bool,
    attribute: Value,
) -> ArgumentMetadata {
    ArgumentMetadata::new(
        name,
        ty,
        is_variadic,
        default_value.is_some(),
        default_value.unwrap_or(Value::Null),
        is_nullable,
        vec![attribute],
        "n/a",
    )
}

/// An argument of class `name` of the test file.
fn class_argument(name: &str, dto: &str, attribute: Value) -> ArgumentMetadata {
    argument(name, Some(&class(dto)), false, None, false, attribute)
}

fn payload_attribute() -> Value {
    MapRequestPayload::default().object()
}

fn query_attribute() -> Value {
    MapQueryString::default().object()
}

fn resolver(
    serializer: Arc<dyn PayloadSerializer>,
    validator: Option<Arc<dyn PayloadValidator>>,
) -> RequestPayloadValueResolver {
    RequestPayloadValueResolver::new(serializer, validator, None, None, None)
}

/// `resolver(..., expressionLanguage: new ExpressionLanguage())`.
fn resolver_with_expression_language(
    serializer: Arc<dyn PayloadSerializer>,
    validator: Arc<dyn PayloadValidator>,
) -> RequestPayloadValueResolver {
    RequestPayloadValueResolver::new(
        serializer,
        Some(validator),
        None,
        None,
        Some(Arc::new(ExpressionLanguage::new())),
    )
}

/// `$resolver->resolve($request, $argument)`, an event of a closure
/// controller with those arguments, and `onKernelControllerArguments()`:
/// the event's arguments.
fn run(
    resolver: &RequestPayloadValueResolver,
    request: &RequestHandle,
    argument: &ArgumentMetadata,
) -> Result<Vec<Value>, Throwable> {
    let arguments = resolver.resolve(request, argument)?;
    let event = ControllerArgumentsEvent::with_controller(
        kernel(),
        empty_closure(),
        arguments,
        request.clone(),
        Some(MAIN_REQUEST),
    );
    resolver.on_kernel_controller_arguments(&event)?;
    Ok(event.get_arguments())
}

/// `[new BasicTypesController(), 'action']`: `action(string $foo, int
/// $bar, float $baz)`.
fn basic_types_action() -> (Controller, Value) {
    let object = Value::new_object(GenericObject::new(BASIC_TYPES_CONTROLLER, PhpArray::new()));
    let controller = Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_callable(method_callable(&object, "action"))
        .with_parameters([
            Parameter::new("foo").typed("string"),
            Parameter::new("bar").typed("int"),
            Parameter::new("baz").typed("float"),
        ]);
    (controller, object)
}

/// The arguments `resolve()` returns after `'foo', 15, 1.23`, in an event
/// of `BasicTypesController::action()`, through
/// `onKernelControllerArguments()`.
fn run_with_basic_types_controller(
    resolver: &RequestPayloadValueResolver,
    request: &RequestHandle,
    argument: &ArgumentMetadata,
) -> Result<(), Throwable> {
    let mut arguments = vec![Value::string("foo"), Value::Int(15), Value::Float(1.23)];
    arguments.extend(resolver.resolve(request, argument)?);
    let (controller, _) = basic_types_action();
    let controller_event =
        ControllerEvent::new(kernel(), controller, request.clone(), Some(MAIN_REQUEST));
    let event = ControllerArgumentsEvent::new(
        kernel(),
        controller_event,
        arguments,
        request.clone(),
        Some(MAIN_REQUEST),
    );
    resolver.on_kernel_controller_arguments(&event)
}

// ---------------------------------------------------------------------
// What the tests read of the exceptions
// ---------------------------------------------------------------------

/// The `HttpException` thrown: `getStatusCode()` and `getMessage()`.
fn http_exception(error: &Throwable) -> Option<(i64, String)> {
    let exception = error.downcast_ref::<HttpException>()?;
    Some((
        exception.get_status_code(),
        exception.get_message().to_string_lossy().into_owned(),
    ))
}

/// The `HttpException` thrown, and the messages and property paths of the
/// violations of its `ValidationFailedException` (`None` when the
/// previous exception is not one).
/// The messages and property paths of violations.
type Violations = Vec<(String, String)>;

fn validation_failed(error: &Throwable) -> Option<(i64, Option<Violations>)> {
    let exception = error.downcast_ref::<HttpException>()?;
    let violations = exception
        .get_previous()
        .and_then(|p| p.downcast_ref::<ValidatorError>())
        .and_then(|e| match &e.class {
            ValidatorClass::ValidationFailed(failed) => Some(
                failed
                    .1
                    .iter()
                    .map(|v| {
                        (
                            v.get_message()
                                .to_php_string()
                                .to_string_lossy()
                                .into_owned(),
                            v.get_property_path().to_owned(),
                        )
                    })
                    .collect(),
            ),
            _ => None,
        });
    Some((exception.get_status_code(), violations))
}

/// The first violation's message.
fn first_message(error: &Throwable) -> Option<String> {
    validation_failed(error)
        .and_then(|(_, violations)| violations)
        .and_then(|v| v.first().map(|(message, _)| message.clone()))
}

/// The `PhpException` thrown: its class and message.
fn php_exception(error: &(dyn std::error::Error + 'static)) -> Option<(PhpClass, String)> {
    let exception = error.downcast_ref::<PhpException>()?;
    Some((
        exception.class(),
        exception.get_message().to_string_lossy().into_owned(),
    ))
}

/// `new RequestPayload($price)`.
fn request_payload(price: i64) -> Value {
    new("RequestPayload", &[Value::Int(price)])
}

/// `assertEquals($expected, $actual)` for two lists.
fn equal_lists(expected: &[Value], actual: &[Value]) -> bool {
    equals(
        &Value::Array(PhpArray::list(expected.iter().cloned())),
        &Value::Array(PhpArray::list(actual.iter().cloned())),
    )
}

// ---------------------------------------------------------------------
// The tests
// ---------------------------------------------------------------------

#[test]
fn testNotTypedArgument() {
    let resolver = resolver(serializer(vec![], vec![]), Some(validator(false)));
    let argument = argument("notTyped", None, false, None, false, payload_attribute());
    let request = create(
        "/",
        "POST",
        PhpArray::new(),
        PhpArray::new(),
        php_array! { "HTTP_CONTENT_TYPE" => "application/json" },
        None,
    );

    let error = run(&resolver, &request, &argument).unwrap_err();

    assert_eq!(
        Some((
            PhpClass::LogicException,
            "Could not resolve the \"$notTyped\" controller argument: argument should be typed."
                .to_owned()
        )),
        php_exception(&*error)
    );
}

#[test]
fn testDefaultValueArgument() {
    let payload = request_payload(50);
    let resolver = resolver(serializer(vec![], vec![]), Some(MockValidator::never()));
    let argument = argument(
        "valid",
        Some(&class("RequestPayload")),
        false,
        Some(payload.clone()),
        false,
        payload_attribute(),
    );

    let arguments = run(&resolver, &post_json(None), &argument).unwrap();

    assert!(equal_lists(&[payload], &arguments));
}

#[test]
fn testQueryDefaultValueArgument() {
    let payload = request_payload(50);
    let resolver = resolver(serializer(vec![], vec![]), Some(MockValidator::never()));
    let argument = argument(
        "valid",
        Some(&class("RequestPayload")),
        false,
        Some(payload.clone()),
        false,
        query_attribute(),
    );
    let request = create(
        "/",
        "GET",
        PhpArray::new(),
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert!(equal_lists(&[payload], &arguments));
}

fn nullable_value_argument(dto: &str, attribute: Value, method: &str) {
    let resolver = resolver(object_json_serializer(), Some(MockValidator::never()));
    let argument = argument("valid", Some(&class(dto)), false, None, true, attribute);
    let request = create(
        "/",
        method,
        PhpArray::new(),
        PhpArray::new(),
        if method == "POST" {
            content_type("application/json")
        } else {
            PhpArray::new()
        },
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert_eq!(vec![Value::Null], arguments);
}

#[test]
fn testNullableValueArgument() {
    nullable_value_argument("RequestPayload", payload_attribute(), "POST");
}

#[test]
fn testQueryNullableValueArgument() {
    nullable_value_argument("QueryPayload", query_attribute(), "GET");
}

/// `new Serializer([new RequestPayloadDenormalizer($payload)])`.
fn denormalizer_serializer(payload: &Value) -> Arc<dyn PayloadSerializer> {
    serializer(
        vec![Arc::new(RequestPayloadDenormalizer {
            payload: payload.clone(),
        })],
        vec![],
    )
}

#[test]
fn testMapQueryStringEmpty() {
    let payload = request_payload(50);
    let resolver = resolver(denormalizer_serializer(&payload), None);
    let attribute = MapQueryString {
        map_when_empty: true,
        ..MapQueryString::default()
    };
    let argument = class_argument("valid", "RequestPayload", attribute.object());
    let request = create(
        "/",
        "GET",
        PhpArray::new(),
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert!(
        arguments.len() == 1 && arguments[0].identical(&payload),
        "{arguments:?}"
    );
}

#[test]
fn testMapRequestPayloadEmpty() {
    let payload = request_payload(50);
    let resolver = resolver(denormalizer_serializer(&payload), None);
    let attribute = MapRequestPayload {
        map_when_empty: true,
        ..MapRequestPayload::default()
    };
    let argument = class_argument("valid", "RequestPayload", attribute.object());
    let request = create(
        "/",
        "POST",
        PhpArray::new(),
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert!(
        arguments.len() == 1 && arguments[0].identical(&payload),
        "{arguments:?}"
    );
}

#[test]
fn testNullPayloadAndNotDefaultOrNullableArgument() {
    let resolver = resolver(object_json_serializer(), Some(MockValidator::never()));
    let argument = class_argument("valid", "RequestPayload", payload_attribute());

    let error = run(&resolver, &post_json(None), &argument).unwrap_err();

    assert_eq!(Some(400), http_exception(&error).map(|(status, _)| status));
}

#[test]
fn testRequestPayloadWithoutContentTypeOnNullableArgumentReturnsNull() {
    let resolver = resolver(serializer(vec![], vec![]), Some(MockValidator::never()));
    let argument = argument(
        "valid",
        Some(&class("RequestPayload")),
        false,
        None,
        true,
        payload_attribute(),
    );
    let request = create(
        "/",
        "POST",
        PhpArray::new(),
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert_eq!(vec![Value::Null], arguments);
}

#[test]
fn testQueryNullPayloadAndNotDefaultOrNullableArgument() {
    let resolver = resolver(
        serializer(vec![object_normalizer(false)], vec![]),
        Some(MockValidator::never()),
    );
    let argument = class_argument("valid", "QueryPayload", query_attribute());
    let request = create(
        "/",
        "GET",
        PhpArray::new(),
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    let error = run(&resolver, &request, &argument).unwrap_err();

    assert_eq!(Some(404), http_exception(&error).map(|(status, _)| status));
}

#[test]
fn testWithoutValidatorAndCouldNotDenormalize() {
    let resolver = resolver(object_json_serializer(), None);
    let argument = class_argument("invalid", "RequestPayload", payload_attribute());
    let request = post_json(Some(r#"{"price": 50, "title": ["not a string"]}"#));

    let error = run(&resolver, &request, &argument).unwrap_err();

    let previous = error
        .downcast_ref::<HttpException>()
        .and_then(HttpException::get_previous)
        .and_then(|p| p.downcast_ref::<SerializerError>())
        .is_some_and(|e| e.partial().is_some());
    assert!(previous, "{error}");
}

#[test]
fn testValidationNotPassed() {
    let resolver = resolver(object_json_serializer(), Some(MockValidator::never()));
    let argument = class_argument("invalid", "RequestPayload", payload_attribute());
    let request = post_json(Some(r#"{"price": 50.0, "title": ["not a string"]}"#));

    let error = run(&resolver, &request, &argument).unwrap_err();

    assert_eq!(
        Some("title: This value should be of type string.".to_owned()),
        http_exception(&error).map(|(_, message)| message)
    );

    assert_eq!(
        (
            Some(422),
            Some("This value should be of type string.".to_owned())
        ),
        (
            validation_failed(&error).map(|(status, _)| status),
            first_message(&error)
        )
    );
}

#[test]
fn testControllerAttributeListenersRunBeforePayloadMapping() {
    let resolver = resolver(object_json_serializer(), Some(validator(false)));
    let argument = class_argument("invalid", "RequestPayload", payload_attribute());
    let request = post_json(Some(r#"{"price": 50.0, "title": ["not a string"]}"#));
    let arguments = resolver.resolve(&request, &argument).unwrap();
    // [new ControllerAttributesController(), 'buzAction']: #[Buz] on the
    // class and on the method
    let buz = || Value::new_object(GenericObject::new(BUZ, PhpArray::new()));
    let controller = Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_name(format!("{CONTROLLER_ATTRIBUTES_CONTROLLER}::buzAction"))
        .with_attributes([buz(), buz()]);
    let mut event = ControllerArgumentsEvent::with_controller(
        kernel(),
        controller,
        arguments,
        request,
        Some(MAIN_REQUEST),
    );

    let dispatcher = EventDispatcher::new();
    dispatcher.add_subscriber(Arc::new(resolver)).unwrap();
    dispatcher
        .add_subscriber(Arc::new(ControllerAttributesListener::new(vec![(
            KernelEvents::CONTROLLER_ARGUMENTS.to_owned(),
            vec![BUZ.to_owned()],
        )])))
        .unwrap();
    dispatcher
        .add_listener(
            &format!("{}.{BUZ}", KernelEvents::CONTROLLER_ARGUMENTS),
            Listener::closure(|_, _, _| {
                Err(Box::new(PhpException::new(
                    PhpClass::RuntimeException,
                    "Access denied by a controller attribute listener.",
                )))
            }),
            0,
        )
        .unwrap();

    let error = dispatcher
        .dispatch(&mut event, Some(KernelEvents::CONTROLLER_ARGUMENTS))
        .unwrap_err();

    assert_eq!(
        Some((
            PhpClass::RuntimeException,
            "Access denied by a controller attribute listener.".to_owned()
        )),
        php_exception(&*error)
    );
}

#[test]
fn testValidationFailedOnInvalidBackedEnum() {
    let resolver = resolver(
        serializer(
            vec![Arc::new(BackedEnumNormalizer), object_normalizer(false)],
            vec![json()],
        ),
        Some(MockValidator::never()),
    );
    let argument = class_argument(
        "invalid",
        "RequestPayloadWithBackedEnum",
        payload_attribute(),
    );
    let request = post_json(Some(r#"{"method": "INVALID"}"#));

    let error = run(&resolver, &request, &argument).unwrap_err();

    let message = first_message(&error).unwrap_or_default();
    assert_eq!(
        (Some(422), true),
        (
            validation_failed(&error).map(|(status, _)| status),
            [
                "This value was of an unexpected type.".to_owned(),
                "This value should be of type int|string.".to_owned(),
                format!(
                    "The data must belong to a backed enumeration of type {}",
                    class("RequestMethod")
                ),
            ]
            .contains(&message)
        ),
        "{message}"
    );
}

#[test]
fn testValidationNotPerformedWhenPartialDenormalizationReturnsViolation() {
    let resolver = resolver(object_json_serializer(), Some(MockValidator::never()));
    let argument = class_argument("invalid", "User", payload_attribute());
    let request = post_json(Some(r#"{"password": "abc"}"#));

    let error = run(&resolver, &request, &argument).unwrap_err();

    assert_eq!(
        Some("email: This value should be of type string.".to_owned()),
        http_exception(&error).map(|(_, message)| message)
    );

    assert_eq!(
        Some("This value should be of type string.".to_owned()),
        first_message(&error)
    );
}

#[test]
fn testUnsupportedMedia() {
    let resolver = resolver(serializer(vec![], vec![]), None);
    let argument = argument(
        "invalid",
        Some("stdClass"),
        false,
        None,
        false,
        payload_attribute(),
    );
    let request = create(
        "/",
        "POST",
        PhpArray::new(),
        PhpArray::new(),
        content_type("foo/bar"),
        Some("foo-bar"),
    );

    let error = run(&resolver, &request, &argument).unwrap_err();

    assert_eq!(Some(415), http_exception(&error).map(|(status, _)| status));
}

#[test]
fn testRequestContentValidationPassed() {
    let payload = request_payload(50);
    let validator = MockValidator::valid();
    let resolver = resolver(object_json_serializer(), Some(validator.clone()));
    let argument = class_argument("valid", "RequestPayload", payload_attribute());

    let arguments = run(&resolver, &post_json(Some(r#"{"price": 50}"#)), &argument).unwrap();

    assert_eq!(
        (true, 1),
        (equal_lists(&[payload], &arguments), validator.calls().len())
    );
}

#[rstest]
#[case::null(None)]
#[case::empty(Some(Vec::new()))]
fn testRequestContentWithUntypedErrors(#[case] types: Option<Vec<&str>>) {
    let exception = match types {
        None => SerializerError::not_normalizable("Error with no types"),
        Some(types) => SerializerError::for_unexpected_data_type(
            "Error with no types",
            &Value::string(""),
            &types,
            None,
            false,
        ),
    };
    let serializer = ThrowingSerializer(SerializerError::partial_denormalization(
        Value::Array(PhpArray::new()),
        vec![exception],
        &[],
    ));
    let resolver = resolver(Arc::new(serializer), Some(validator(false)));
    let argument = class_argument("valid", "RequestPayload", payload_attribute());

    let error = run(&resolver, &post_json(Some(r#"{"price": 50}"#)), &argument).unwrap_err();

    assert_eq!(
        Some("This value was of an unexpected type.".to_owned()),
        http_exception(&error).map(|(_, message)| message)
    );
}

#[test]
fn testExtraAttributesErrorsAreSurfacedAsViolations() {
    let serializer = ThrowingSerializer(SerializerError::partial_denormalization(
        Value::Array(PhpArray::new()),
        Vec::new(),
        &[SerializerError::extra_attributes(vec![
            "foo".to_owned(),
            "bar".to_owned(),
        ])],
    ));
    let resolver = resolver(Arc::new(serializer), Some(validator(false)));
    let argument = class_argument("valid", "RequestPayload", payload_attribute());

    let error = run(
        &resolver,
        &post_json(Some(r#"{"foo": 1, "bar": 2}"#)),
        &argument,
    )
    .unwrap_err();

    let expected = vec![
        (
            "This attribute was not expected.".to_owned(),
            "foo".to_owned(),
        ),
        (
            "This attribute was not expected.".to_owned(),
            "bar".to_owned(),
        ),
    ];
    assert_eq!(
        Some(Some(expected)),
        validation_failed(&error).map(|(_, violations)| violations)
    );
}

#[test]
fn testQueryStringValidationPassed() {
    let payload = request_payload(50);
    let validator = MockValidator::valid();
    let resolver = resolver(object_json_serializer(), Some(validator.clone()));
    let argument = class_argument("valid", "RequestPayload", query_attribute());
    let request = create(
        "/",
        "GET",
        php_array! { "price" => "50" },
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert_eq!(
        (true, 1),
        (equal_lists(&[payload], &arguments), validator.calls().len())
    );
}

fn type_mismatch(attribute: Value, method: &str) {
    let resolver = resolver(
        serializer(vec![object_normalizer(true)], vec![json()]),
        Some(MockValidator::never()),
    );
    let argument = class_argument("invalid", "RequestPayload", attribute);
    let request = create(
        "/",
        method,
        php_array! { "price" => "not a float" },
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    let error = run(&resolver, &request, &argument).unwrap_err();

    assert_eq!(
        Some("price: This value should be of type float.".to_owned()),
        http_exception(&error).map(|(_, message)| message)
    );

    assert_eq!(
        Some("This value should be of type float.".to_owned()),
        first_message(&error)
    );
}

#[test]
fn testQueryStringParameterTypeMismatch() {
    type_mismatch(query_attribute(), "GET");
}

/// Resolves `$dto $valid` with `#[MapQueryString(key: $key)]` from the
/// query `['foo' => $foo]`.
fn query_string_argument(
    dto: &str,
    key: Option<&str>,
    parameter: Value,
) -> Result<Vec<Value>, Throwable> {
    let resolver = resolver(
        serializer(vec![object_normalizer(true)], vec![json()]),
        None,
    );
    let attribute = MapQueryString {
        key: key.map(str::to_owned),
        ..MapQueryString::default()
    };
    let argument = class_argument("valid", dto, attribute.object());
    let request = create(
        "/",
        "GET",
        php_array! { "foo" => parameter },
        PhpArray::new(),
        PhpArray::new(),
        None,
    );
    run(&resolver, &request, &argument)
}

#[test]
fn testQueryStringKeyDeserializesJsonPayload() {
    let arguments = query_string_argument(
        "NestedQueryPayload",
        Some("foo"),
        Value::string(r#"{"poo":1}"#),
    )
    .unwrap();

    assert!(
        arguments[0]
            .as_object()
            .is_some_and(|o| o.instance_of(&class("NestedQueryPayload")))
    );
    assert_eq!(Value::Int(1), get(&arguments[0], "poo"));
}

#[test]
fn testQueryStringKeyJsonAndBracketNotationAreEquivalent() {
    let resolve =
        |parameter| query_string_argument("NestedQueryPayload", Some("foo"), parameter).unwrap();
    let brackets = resolve(Value::Array(php_array! { "poo" => "1" }));
    let json = resolve(Value::string(r#"{"poo":1}"#));

    assert!(equal_lists(&brackets, &json), "{brackets:?} {json:?}");
}

#[test]
fn testQueryStringKeyWithInvalidJson() {
    let error = query_string_argument(
        "NestedQueryPayload",
        Some("foo"),
        Value::string(r#"{"poo":1"#),
    )
    .unwrap_err();

    assert!(instance_of(
        &*error,
        "Symfony\\Component\\HttpKernel\\Exception\\BadRequestHttpException"
    ));
    assert_eq!(
        Some((
            400,
            "Query parameter \"foo\" contains invalid \"json\" data.".to_owned()
        )),
        http_exception(&error)
    );
}

#[test]
fn testQueryStringWithoutKeyIgnoresJsonLookingValues() {
    let arguments = query_string_argument(
        "QueryPayloadWithStringProperty",
        None,
        Value::string(r#"{"poo":1}"#),
    )
    .unwrap();

    assert_eq!(Value::string(r#"{"poo":1}"#), get(&arguments[0], "foo"));
}

#[test]
fn testRequestInputValidationPassed() {
    let payload = request_payload(50);
    let validator = MockValidator::valid();
    let resolver = resolver(object_json_serializer(), Some(validator.clone()));
    let argument = class_argument("valid", "RequestPayload", payload_attribute());
    let request = create(
        "/",
        "POST",
        php_array! { "price" => "50" },
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert_eq!(
        (true, 1),
        (equal_lists(&[payload], &arguments), validator.calls().len())
    );
}

/// `[['price' => '50'], ['price' => '23']]`.
fn two_prices() -> PhpArray {
    PhpArray::list([
        Value::Array(php_array! { "price" => "50" }),
        Value::Array(php_array! { "price" => "23" }),
    ])
}

/// `new Serializer([new ArrayDenormalizer(), new ObjectNormalizer()],
/// ['json' => new JsonEncoder()])`.
fn array_serializer() -> Arc<dyn PayloadSerializer> {
    serializer(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            object_normalizer(false),
        ],
        vec![json()],
    )
}

#[test]
fn testRequestArrayDenormalization() {
    let payload = Value::Array(PhpArray::list([request_payload(50), request_payload(23)]));
    let validator = MockValidator::valid();
    let resolver = resolver(array_serializer(), Some(validator.clone()));
    let attribute = MapRequestPayload {
        type_: Some(class("RequestPayload")),
        ..MapRequestPayload::default()
    };
    let argument = argument(
        "prices",
        Some("array"),
        false,
        None,
        false,
        attribute.object(),
    );
    let request = create(
        "/",
        "POST",
        two_prices(),
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert_eq!(
        (true, 1),
        (equal_lists(&[payload], &arguments), validator.calls().len())
    );
}

/// `#[MapRequestPayload(type: RequestPayload::class)] array $prices`.
fn prices_argument() -> ArgumentMetadata {
    let attribute = MapRequestPayload {
        type_: Some(class("RequestPayload")),
        ..MapRequestPayload::default()
    };
    argument(
        "prices",
        Some("array"),
        false,
        None,
        false,
        attribute.object(),
    )
}

#[rstest]
#[case::null("application/json", "null")]
#[case::int("application/json", "1")]
#[case::string("application/json", "\"foo\"")]
#[case::bool("application/json", "true")]
#[case::xml("application/xml", "<response>foo</response>")]
fn testRequestArrayDenormalizationWithNonArrayPayload(#[case] type_: &str, #[case] content: &str) {
    let serializer = serializer(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            object_normalizer(false),
        ],
        vec![json(), Arc::new(XmlEncoder::default())],
    );
    let validator = MockValidator::valid();
    let resolver = resolver(serializer, Some(validator.clone()));
    let request = create(
        "/",
        "POST",
        PhpArray::new(),
        PhpArray::new(),
        content_type(type_),
        Some(content),
    );

    let error = run(&resolver, &request, &prices_argument()).unwrap_err();

    assert_eq!(
        (
            Some(422),
            Some("This value should be of type array.".to_owned()),
            0
        ),
        (
            validation_failed(&error).map(|(status, _)| status),
            first_message(&error),
            validator.calls().len()
        )
    );
}

#[test]
fn testRequestArrayDenormalizationWithoutSupportingDenormalizer() {
    let resolver = resolver(object_json_serializer(), None);
    let request = post_json(Some(r#"[{"price": 50}]"#));

    let error = run(&resolver, &request, &prices_argument()).unwrap_err();

    let message = message_of(error.as_ref()).to_string_lossy().into_owned();
    assert!(
        error
            .downcast_ref::<SerializerError>()
            .is_some_and(|e| e
                .is_a("Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException")),
        "{message}"
    );
    assert!(
        message.contains("no supporting normalizer found"),
        "{message}"
    );
}

#[test]
fn testRequestInputTypeMismatch() {
    type_mismatch(payload_attribute(), "POST");
}

/// `$request->attributes->set('_controller',
/// 'App\Controller\SomeController::someMethod')` on `Request::create('/',
/// 'POST')`.
fn some_controller_request() -> RequestHandle {
    let request = create(
        "/",
        "POST",
        PhpArray::new(),
        PhpArray::new(),
        PhpArray::new(),
        None,
    );
    request.with_mut(|r| {
        r.attributes_mut().set(
            "_controller",
            Value::string("App\\Controller\\SomeController::someMethod"),
        );
    });
    request
}

#[test]
fn testItThrowsOnMissingAttributeType() {
    let resolver = resolver(serializer(vec![], vec![]), Some(validator(false)));
    let argument = argument(
        "prices",
        Some("array"),
        false,
        None,
        false,
        payload_attribute(),
    );

    let error = resolver
        .resolve(&some_controller_request(), &argument)
        .unwrap_err();

    assert_eq!(
        (
            true,
            "Please set the $type argument of the #[Symfony\\Component\\HttpKernel\\Attribute\\MapRequestPayload] attribute to the type of the objects in the expected array.".to_owned()
        ),
        (instance_of(&*error, NEAR_MISS), error.to_string())
    );
}

#[test]
fn testItThrowsOnInvalidAttributeTypeUsage() {
    let resolver = resolver(serializer(vec![], vec![]), Some(validator(false)));
    let attribute = MapRequestPayload {
        type_: Some(class("RequestPayload")),
        ..MapRequestPayload::default()
    };
    let argument = argument("prices", None, false, None, false, attribute.object());

    let error = resolver
        .resolve(&some_controller_request(), &argument)
        .unwrap_err();

    assert_eq!(
        (
            true,
            "Please set its type to \"array\" when using argument $type of #[Symfony\\Component\\HttpKernel\\Attribute\\MapRequestPayload].".to_owned()
        ),
        (instance_of(&*error, NEAR_MISS), error.to_string())
    );
}

#[test]
fn testItThrowsOnVariadicArgument() {
    let resolver = resolver(serializer(vec![], vec![]), Some(validator(false)));
    let argument = argument(
        "variadic",
        Some(&class("RequestPayload")),
        true,
        None,
        false,
        query_attribute(),
    );
    let request = create(
        "/",
        "POST",
        PhpArray::new(),
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    let error = resolver.resolve(&request, &argument).unwrap_err();

    assert_eq!(
        Some((
            PhpClass::LogicException,
            "Mapping variadic argument \"$variadic\" is not supported.".to_owned()
        )),
        php_exception(&*error)
    );
}

/// `[new JsonEncoder(), new XmlEncoder(), new
/// CsvEncoder([CsvEncoder::AS_COLLECTION_KEY => false])]`.
fn format_serializer() -> Arc<dyn PayloadSerializer> {
    serializer(
        vec![object_normalizer(false)],
        vec![
            json(),
            Arc::new(XmlEncoder::new(&PhpArray::new())),
            Arc::new(CsvEncoder::new(&php_array! { AS_COLLECTION_KEY => false })),
        ],
    )
}

fn formats(formats: &[&str]) -> Value {
    Value::Array(PhpArray::list(formats.iter().map(|f| Value::string(*f))))
}

const JSON_CONTENT: &str = r#"{"price": 50}"#;
const XML_CONTENT: &str = r#"<?xml version="1.0"?><request><price>50</price></request>"#;

/// `provideMatchedFormatContext()`.
#[rstest]
#[case::configure_with_json_as_string_sends_json(
    Value::string("json"),
    "application/json",
    JSON_CONTENT
)]
#[case::configure_with_json_as_array_sends_json(formats(&["json"]), "application/json", JSON_CONTENT)]
#[case::configure_with_xml_as_string_sends_xml(
    Value::string("xml"),
    "application/xml",
    XML_CONTENT
)]
#[case::configure_with_xml_as_array_sends_xml(formats(&["xml"]), "application/xml", XML_CONTENT)]
#[case::configure_with_json_or_xml_sends_json(formats(&["json", "xml"]), "application/json", JSON_CONTENT)]
#[case::configure_with_json_or_xml_sends_xml(formats(&["json", "xml"]), "application/xml", XML_CONTENT)]
#[case::configure_with_no_format_sends_json(Value::Null, "application/json", JSON_CONTENT)]
#[case::configure_with_no_format_sends_xml(Value::Null, "application/xml", XML_CONTENT)]
#[case::configure_with_csv_sends_csv(Value::string("csv"), "text/csv", "price\n50")]
#[case::configure_with_no_format_sends_jsonld_without_a_decoder(
    Value::Null,
    "application/ld+json",
    JSON_CONTENT
)]
#[case::configure_with_no_format_sends_jsonapi_without_a_decoder(
    Value::Null,
    "application/vnd.api+json",
    JSON_CONTENT
)]
#[case::configure_with_no_format_sends_a_json_variant_with_parameters(
    Value::Null,
    "application/ld+json; charset=utf-8; profile=\"urn:example+yaml\"",
    JSON_CONTENT
)]
#[case::configure_with_no_format_sends_an_xml_variant_without_a_decoder(
    Value::Null,
    "application/hal+xml",
    XML_CONTENT
)]
#[case::configure_with_no_format_sends_an_xml_variant_with_parameters(
    Value::Null,
    "application/atom+xml; charset=utf-8",
    XML_CONTENT
)]
#[case::configure_with_jsonapi_sends_jsonapi_without_a_decoder(
    Value::string("jsonapi"),
    "application/vnd.api+json",
    JSON_CONTENT
)]
#[case::configure_with_hal_sends_an_xml_variant_without_a_decoder(
    Value::string("hal"),
    "application/hal+xml",
    XML_CONTENT
)]
fn testAcceptFormatPassed(
    #[case] accept_format: Value,
    #[case] content_type_header: &str,
    #[case] content: &str,
) {
    let resolver = resolver(format_serializer(), Some(validator(false)));
    let request = create(
        "/",
        "POST",
        PhpArray::new(),
        PhpArray::new(),
        content_type(content_type_header),
        Some(content),
    );
    let attribute = MapRequestPayload {
        accept_format,
        ..MapRequestPayload::default()
    };
    let argument = class_argument("valid", "RequestPayload", attribute.object());

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert!(
        equal_lists(&[request_payload(50)], &arguments),
        "{arguments:?}"
    );
}

/// `provideStructuredSuffixContext()`.
#[rstest]
#[case::registered_json_alias_uses_the_json_encoder(
    Value::Null,
    "application/vnd.api+json",
    JSON_CONTENT
)]
#[case::unregistered_json_media_type_uses_the_json_encoder(
    Value::Null,
    "application/vnd.acme.error+json",
    JSON_CONTENT
)]
#[case::registered_xml_alias_uses_the_xml_encoder(Value::Null, "application/hal+xml", XML_CONTENT)]
#[case::accept_format_matches_the_alias_before_normalization(
    Value::string("jsonapi"),
    "application/vnd.api+json",
    JSON_CONTENT
)]
fn testPayloadWithStructuredSuffixMediaTypeUsesSuffixFormat(
    #[case] accept_format: Value,
    #[case] content_type_header: &str,
    #[case] content: &str,
) {
    let resolver = resolver(
        serializer(vec![object_normalizer(false)], vec![json(), xml()]),
        Some(validator(false)),
    );
    let request = create(
        "/",
        "POST",
        PhpArray::new(),
        PhpArray::new(),
        content_type(content_type_header),
        Some(content),
    );
    let attribute = MapRequestPayload {
        accept_format,
        ..MapRequestPayload::default()
    };
    let argument = class_argument("valid", "RequestPayload", attribute.object());

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert!(
        equal_lists(&[request_payload(50)], &arguments),
        "{arguments:?}"
    );
}

/// `provideMismatchedFormatContext()`.
#[rstest]
#[case::configure_with_json_as_string_sends_xml(
    Value::string("json"),
    "application/xml",
    XML_CONTENT,
    "Unsupported format, expects \"json\", but \"xml\" given."
)]
#[case::configure_with_json_as_array_sends_xml(formats(&["json"]), "application/xml", XML_CONTENT, "Unsupported format, expects \"json\", but \"xml\" given.")]
#[case::configure_with_xml_as_string_sends_json(
    Value::string("xml"),
    "application/json",
    JSON_CONTENT,
    "Unsupported format, expects \"xml\", but \"json\" given."
)]
#[case::configure_with_xml_as_array_sends_json(formats(&["xml"]), "application/json", JSON_CONTENT, "Unsupported format, expects \"xml\", but \"json\" given.")]
#[case::configure_with_json_or_xml_sends_jsonld(formats(&["json", "xml"]), "application/ld+json", r#"{"@context": "https://schema.org", "@type": "FakeType", "price": 50}"#, "Unsupported format, expects \"json\", \"xml\", but \"jsonld\" given.")]
#[case::configure_with_no_format_sends_yaml(
    Value::Null,
    "application/x-yaml",
    "price: 50",
    "Unsupported format, \"yaml\" must be explicitly listed in \"acceptFormat\"."
)]
#[case::configure_with_no_format_sends_a_yaml_media_type(
    Value::Null,
    "application/vnd.example+yaml",
    "price: 50",
    "Unsupported format, \"yaml\" must be explicitly listed in \"acceptFormat\"."
)]
#[case::configure_with_no_format_sends_csv(
    Value::Null,
    "text/csv",
    "price\n50",
    "Unsupported format, \"csv\" must be explicitly listed in \"acceptFormat\"."
)]
#[case::configure_with_no_format_sends_plain_text(
    Value::Null,
    "text/plain",
    "price: 50",
    "Unsupported format, \"txt\" must be explicitly listed in \"acceptFormat\"."
)]
#[case::configure_with_xml_sends_an_xml_variant(
    Value::string("xml"),
    "application/hal+xml",
    "<request><price>50</price></request>",
    "Unsupported format, expects \"xml\", but \"hal\" given."
)]
#[case::configure_with_no_format_sends_yaml_with_a_json_suffix_in_a_parameter(
    Value::Null,
    "application/x-yaml; profile=+json",
    "price: 50",
    "Unsupported format, \"yaml\" must be explicitly listed in \"acceptFormat\"."
)]
#[case::configure_with_no_format_sends_plain_text_with_an_xml_suffix_in_a_parameter(
    Value::Null,
    "text/plain; profile=+xml",
    "price: 50",
    "Unsupported format, \"txt\" must be explicitly listed in \"acceptFormat\"."
)]
fn testAcceptFormatNotPassed(
    #[case] accept_format: Value,
    #[case] content_type_header: &str,
    #[case] content: &str,
    #[case] expected_exception_message: &str,
) {
    let resolver = resolver(format_serializer(), Some(validator(false)));
    let request = create(
        "/",
        "POST",
        PhpArray::new(),
        PhpArray::new(),
        content_type(content_type_header),
        Some(content),
    );
    let attribute = MapRequestPayload {
        accept_format,
        ..MapRequestPayload::default()
    };
    let argument = class_argument("valid", "RequestPayload", attribute.object());

    let error = run(&resolver, &request, &argument).unwrap_err();

    assert_eq!(
        Some((415, expected_exception_message.to_owned())),
        http_exception(&error)
    );
}

fn strict_sequence() -> Value {
    Value::new_object(GroupSequence::new(["strict"]))
}

fn strict_list() -> Value {
    Value::Array(PhpArray::list([Value::string("strict")]))
}

/// `provideValidationGroupsOnManyTypes()`: the method and the attribute.
fn groups_attribute(query: bool, groups: Value) -> Value {
    if query {
        MapQueryString {
            validation_groups: groups,
            ..MapQueryString::default()
        }
        .object()
    } else {
        MapRequestPayload {
            validation_groups: groups,
            ..MapRequestPayload::default()
        }
        .object()
    }
}

#[rstest]
#[case::request_payload_with_validation_group_as_string("POST", false, Value::string("strict"))]
#[case::request_payload_with_validation_group_as_array("POST", false, strict_list())]
#[case::request_payload_with_validation_group_as_group_sequence("POST", false, strict_sequence())]
#[case::query_with_validation_group_as_string("GET", true, Value::string("strict"))]
#[case::query_with_validation_group_as_array("GET", true, strict_list())]
#[case::query_with_validation_group_as_group_sequence("GET", true, strict_sequence())]
fn testValidationGroupsPassed(#[case] method: &str, #[case] query: bool, #[case] groups: Value) {
    let input = php_array! {
        "price" => "50",
        "title" => "A long title, so the validation passes",
    };
    let payload = request_payload(50);
    set(
        &payload,
        "title",
        Value::string("A long title, so the validation passes"),
    );
    let resolver = resolver(
        serializer(vec![object_normalizer(false)], vec![]),
        Some(validator(true)),
    );
    let request = create("/", method, input, PhpArray::new(), PhpArray::new(), None);
    let argument = class_argument("valid", "RequestPayload", groups_attribute(query, groups));

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert!(equal_lists(&[payload], &arguments), "{arguments:?}");
}

#[rstest]
#[case::request_payload_with_validation_group_as_string("POST", false, Value::string("strict"))]
#[case::request_payload_with_validation_group_as_array("POST", false, strict_list())]
#[case::request_payload_with_validation_group_as_group_sequence("POST", false, strict_sequence())]
#[case::query_with_validation_group_as_string("GET", true, Value::string("strict"))]
#[case::query_with_validation_group_as_array("GET", true, strict_list())]
#[case::query_with_validation_group_as_group_sequence("GET", true, strict_sequence())]
fn testValidationGroupsNotPassed(#[case] method: &str, #[case] query: bool, #[case] groups: Value) {
    let input = php_array! { "price" => "50", "title" => "Too short" };
    let resolver = resolver(
        serializer(vec![object_normalizer(false)], vec![]),
        Some(validator(true)),
    );
    let argument = class_argument("valid", "RequestPayload", groups_attribute(query, groups));
    let request = create("/", method, input, PhpArray::new(), PhpArray::new(), None);

    let error = run(&resolver, &request, &argument).unwrap_err();

    assert_eq!(
        Some("title: This value is too short. It should have 10 characters or more.".to_owned()),
        http_exception(&error).map(|(_, message)| message)
    );

    let first = validation_failed(&error)
        .and_then(|(_, violations)| violations)
        .and_then(|v| v.first().cloned());
    assert_eq!(
        Some((
            "This value is too short. It should have 10 characters or more.".to_owned(),
            "title".to_owned()
        )),
        first
    );
}

#[test]
fn testQueryValidationErrorCustomStatusCode() {
    let violation = ConstraintViolation::new(
        "Page is invalid",
        None,
        PhpArray::new(),
        Value::string(""),
        None,
        Value::string(""),
    );
    let validator = MockValidator::returning(ConstraintViolationList::from_violations([Arc::new(
        violation,
    )]));
    let resolver = resolver(
        serializer(vec![object_normalizer(false)], vec![]),
        Some(validator.clone()),
    );
    let attribute = MapQueryString {
        validation_failed_status_code: 400,
        ..MapQueryString::default()
    };
    let argument = class_argument("page", "QueryPayload", attribute.object());
    let request = create(
        "/?page=123",
        "GET",
        PhpArray::new(),
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    let error = run(&resolver, &request, &argument).unwrap_err();

    assert_eq!(
        Some("Page is invalid".to_owned()),
        http_exception(&error).map(|(_, message)| message)
    );

    assert_eq!(
        (Some(400), Some("Page is invalid".to_owned()), 1),
        (
            validation_failed(&error).map(|(status, _)| status),
            first_message(&error),
            validator.calls().len()
        )
    );
}

#[test]
fn testRequestPayloadValidationErrorCustomStatusCode() {
    let resolver = resolver(object_json_serializer(), Some(MockValidator::never()));
    let attribute = MapRequestPayload {
        validation_failed_status_code: 400,
        ..MapRequestPayload::default()
    };
    let argument = class_argument("invalid", "RequestPayload", attribute.object());
    let request = post_json(Some(r#"{"price": 50, "title": ["not a string"]}"#));

    let error = run(&resolver, &request, &argument).unwrap_err();

    assert_eq!(
        Some("title: This value should be of type string.".to_owned()),
        http_exception(&error).map(|(_, message)| message)
    );

    assert_eq!(
        (
            Some(400),
            Some("This value should be of type string.".to_owned())
        ),
        (
            validation_failed(&error).map(|(status, _)| status),
            first_message(&error)
        )
    );
}

/// `provideBoolArgument()`.
#[rstest]
#[case::default_value(Value::Null, None)]
#[case::zero(Value::Bool(false), Some("0"))]
#[case::false_(Value::Bool(false), Some("false"))]
#[case::no(Value::Bool(false), Some("no"))]
#[case::off(Value::Bool(false), Some("off"))]
#[case::one(Value::Bool(true), Some("1"))]
#[case::true_(Value::Bool(true), Some("true"))]
#[case::yes(Value::Bool(true), Some("yes"))]
#[case::on(Value::Bool(true), Some("on"))]
fn testBoolArgumentInQueryString(
    #[case] expected_value: Value,
    #[case] parameter_value: Option<&str>,
) {
    let resolver = resolver(
        serializer(vec![object_normalizer(false)], vec![]),
        Some(validator(false)),
    );
    let argument = class_argument("filtered", "ObjectWithBoolArgument", query_attribute());
    let request = create(
        "/",
        "GET",
        php_array! { "value" => parameter_value.map_or(Value::Null, Value::string) },
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert!(
        expected_value.identical(&get(&arguments[0], "value")),
        "{arguments:?}"
    );
}

/// `provideBoolArgument()`.
#[rstest]
#[case::default_value(Value::Null, None)]
#[case::zero(Value::Bool(false), Some("0"))]
#[case::false_(Value::Bool(false), Some("false"))]
#[case::no(Value::Bool(false), Some("no"))]
#[case::off(Value::Bool(false), Some("off"))]
#[case::one(Value::Bool(true), Some("1"))]
#[case::true_(Value::Bool(true), Some("true"))]
#[case::yes(Value::Bool(true), Some("yes"))]
#[case::on(Value::Bool(true), Some("on"))]
fn testBoolArgumentInBody(#[case] expected_value: Value, #[case] parameter_value: Option<&str>) {
    let resolver = resolver(
        serializer(vec![object_normalizer(false)], vec![]),
        Some(validator(false)),
    );
    let argument = class_argument("filtered", "ObjectWithBoolArgument", payload_attribute());
    let request = create(
        "/",
        "POST",
        php_array! { "value" => parameter_value.map_or(Value::Null, Value::string) },
        PhpArray::new(),
        content_type("multipart/form-data"),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert!(
        expected_value.identical(&get(&arguments[0], "value")),
        "{arguments:?}"
    );
}

#[test]
fn testBoolArgumentInJsonBody() {
    let resolver = resolver(
        serializer(vec![object_normalizer(false)], vec![]),
        Some(validator(false)),
    );
    let argument = class_argument("filtered", "ObjectWithBoolArgument", payload_attribute());
    let request = create(
        "/",
        "POST",
        php_array! { "value" => "off" },
        PhpArray::new(),
        content_type("application/json"),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert!(
        Value::Bool(true).identical(&get(&arguments[0], "value")),
        "{arguments:?}"
    );
}

#[test]
fn testConfigKeyForQueryString() {
    let resolver = resolver(
        serializer(vec![object_normalizer(false)], vec![]),
        Some(validator(false)),
    );
    let attribute = MapQueryString {
        key: Some("value".to_owned()),
        ..MapQueryString::default()
    };
    let argument = class_argument("filtered", "QueryPayload", attribute.object());
    let request = create(
        "/",
        "GET",
        php_array! { "value" => Value::Array(php_array! { "page" => 1.0 }) },
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert_eq!(
        (true, Value::Float(1.0)),
        (
            arguments[0]
                .as_object()
                .is_some_and(|o| o.instance_of(&class("QueryPayload"))),
            get(&arguments[0], "page")
        )
    );
}

#[test]
fn testMapRequestPayloadVariadic() {
    let payload = [request_payload(50), request_payload(23)];
    let validator = MockValidator::valid();
    let resolver = resolver(array_serializer(), Some(validator.clone()));
    let argument = argument(
        "prices",
        Some(&class("RequestPayload")),
        true,
        None,
        false,
        payload_attribute(),
    );
    let request = create(
        "/",
        "POST",
        two_prices(),
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert_eq!(
        (true, 1),
        (equal_lists(&payload, &arguments), validator.calls().len())
    );
}

#[test]
fn testMapRequestPayloadVariadicJson() {
    let payload = [request_payload(50), request_payload(23)];
    let validator = MockValidator::valid();
    let resolver = resolver(array_serializer(), Some(validator.clone()));
    let argument = argument(
        "prices",
        Some(&class("RequestPayload")),
        true,
        None,
        false,
        payload_attribute(),
    );
    let request = post_json(Some(r#"[{"price": 50}, {"price": 23}]"#));

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert_eq!(
        (true, 1),
        (equal_lists(&payload, &arguments), validator.calls().len())
    );
}

/// `new UploadedFile(self::FIXTURES_BASE_PATH.'/file-small.txt',
/// 'file-small.txt')`.
fn small_image() -> Value {
    uploaded_file("file-small.txt", "file-small.txt")
}

/// `new UploadedFile(self::FIXTURES_BASE_PATH.'/'.$file, $originalName)`.
fn uploaded_file(file: &str, original_name: &str) -> Value {
    let file = UploadedFile::new(
        format!("{}/{file}", fixtures_base_path()),
        original_name,
        None,
        None,
        false,
    )
    .unwrap();
    Value::new_object(file)
}

#[test]
fn testMapRequestPayloadWithUploadedFiles() {
    if !upstream_fetched() {
        return;
    }
    let image = small_image();
    let payload = new("RequestPayloadWithFile", &[Value::Int(50)]);
    set(&payload, "image", image.clone());
    let validator = MockValidator::valid();
    let resolver = resolver(
        serializer(vec![object_normalizer(false)], vec![]),
        Some(validator.clone()),
    );
    let argument = class_argument("data", "RequestPayloadWithFile", payload_attribute());
    let request = create(
        "/",
        "POST",
        php_array! { "price" => "50" },
        php_array! { "image" => image },
        PhpArray::new(),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert_eq!(
        (true, 1),
        (equal_lists(&[payload], &arguments), validator.calls().len())
    );
}

fn scalars_converted(with_file: bool) {
    let resolver = resolver(
        serializer(vec![object_normalizer(true)], vec![]),
        Some(MockValidator::valid()),
    );
    let argument = class_argument(
        "data",
        "RequestPayloadWithFileAndScalars",
        payload_attribute(),
    );
    let files = if with_file {
        php_array! { "image" => small_image() }
    } else {
        PhpArray::new()
    };
    let request = create(
        "/",
        "POST",
        php_array! { "skuNumber" => "42", "published" => "true" },
        files,
        PhpArray::new(),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert_eq!(
        (Value::Int(42), Value::Bool(true)),
        (
            get(&arguments[0], "skuNumber"),
            get(&arguments[0], "published")
        )
    );
}

#[test]
fn testMapRequestPayloadWithUploadedFileConvertsScalars() {
    if !upstream_fetched() {
        return;
    }
    scalars_converted(true);
}

#[test]
fn testMapRequestPayloadWithoutUploadedFileConvertsScalars() {
    scalars_converted(false);
}

/// `->expects($this->once())->method('validate')->with($payload, null,
/// 'foo')`.
fn validated_once_with(validator: &MockValidator, payload: &Value) -> bool {
    let calls = validator.calls();
    let [(value, constraints, groups)] = calls.as_slice() else {
        return false;
    };
    equals(payload, value) && constraints.is_null() && *groups == Value::string("foo")
}

/// `new MapRequestPayload(validationGroups: $groups)`.
fn payload_groups(groups: Value) -> Value {
    MapRequestPayload {
        validation_groups: groups,
        ..MapRequestPayload::default()
    }
    .object()
}

/// `Request::create('/{foo}/{bar}/{baz}', 'POST', server: ['CONTENT_TYPE'
/// => 'application/json'], content: '{"price": 24}')`.
fn foo_bar_baz_request() -> RequestHandle {
    create(
        "/{foo}/{bar}/{baz}",
        "POST",
        PhpArray::new(),
        PhpArray::new(),
        content_type("application/json"),
        Some(r#"{"price": 24}"#),
    )
}

fn expression_as_validation_group(expression: &str) {
    let validator = MockValidator::valid();
    let resolver = resolver_with_expression_language(object_json_serializer(), validator.clone());
    let argument = class_argument(
        "payload",
        "RequestPayload",
        payload_groups(Expression::object(expression)),
    );

    run_with_basic_types_controller(&resolver, &foo_bar_baz_request(), &argument).unwrap();

    assert!(validated_once_with(
        &validator,
        &new("RequestPayload", &[Value::Float(24.0)])
    ));
}

#[test]
fn testExpressionAsValidationGroup() {
    expression_as_validation_group(r#"args["foo"]"#);
}

#[test]
fn testExpressionAsValidationGroupCanUseController() {
    expression_as_validation_group(r#"this ? args["foo"] : "bar""#);
}

#[test]
fn testClosureAsValidationGroup() {
    let validator = MockValidator::valid();
    let resolver = resolver_with_expression_language(object_json_serializer(), validator.clone());
    let asserted: Arc<Mutex<Option<bool>>> = Arc::default();
    let seen = asserted.clone();
    let closure = Closure::object(move |arguments| {
        // $self->assertInstanceOf(BasicTypesController::class, $controller)
        let controller = arguments
            .get(2)
            .and_then(Value::as_object)
            .is_some_and(|o| o.class() == BASIC_TYPES_CONTROLLER);
        *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(controller);
        arguments
            .first()
            .and_then(Value::as_array)
            .and_then(|args| args.get(&Key::from("foo")).cloned())
            .unwrap_or(Value::Null)
    });
    let argument = class_argument("payload", "RequestPayload", payload_groups(closure));

    run_with_basic_types_controller(&resolver, &foo_bar_baz_request(), &argument).unwrap();

    assert_eq!(
        (Some(true), true),
        (
            *asserted.lock().unwrap_or_else(PoisonError::into_inner),
            validated_once_with(&validator, &new("RequestPayload", &[Value::Float(24.0)]))
        )
    );
}

#[test]
fn testExpressionAsValidationGroupForQueryString() {
    let validator = MockValidator::valid();
    let resolver = resolver_with_expression_language(
        serializer(vec![object_normalizer(false)], vec![]),
        validator.clone(),
    );
    let attribute = MapQueryString {
        validation_groups: Expression::object(r#"args["foo"]"#),
        ..MapQueryString::default()
    };
    let argument = class_argument("payload", "QueryPayload", attribute.object());
    let request = create(
        "/",
        "GET",
        php_array! { "page" => 1.0 },
        PhpArray::new(),
        PhpArray::new(),
        None,
    );

    run_with_basic_types_controller(&resolver, &request, &argument).unwrap();

    assert!(validated_once_with(
        &validator,
        &new("QueryPayload", &[Value::Float(1.0)])
    ));
}

#[test]
fn testNestedExpressionsInValidationGroupsAreNotSupported() {
    let resolver =
        resolver_with_expression_language(object_json_serializer(), MockValidator::never());
    let groups = Value::Array(PhpArray::list([
        Value::string("foo"),
        Expression::object(r#"args["foo"]"#),
    ]));
    let argument = class_argument("payload", "RequestPayload", payload_groups(groups));
    let request = create(
        "/",
        "POST",
        PhpArray::new(),
        PhpArray::new(),
        content_type("application/json"),
        Some(r#"{"price": 24}"#),
    );

    let error = run_with_basic_types_controller(&resolver, &request, &argument).unwrap_err();

    assert!(instance_of(&*error, "LogicException"), "{error}");
}

#[test]
fn testMapRequestPayloadWithPreParsedJsonIntCoercesToFloat() {
    let resolver = resolver(
        serializer(vec![object_normalizer(true)], vec![json()]),
        None,
    );
    let argument = class_argument("payload", "RequestPayload", payload_attribute());
    let request = new_request(
        php_array! { "price" => 0 },
        content_type("application/json"),
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert_eq!(
        (true, Value::Float(0.0)),
        (
            arguments[0]
                .as_object()
                .is_some_and(|o| o.instance_of(&class("RequestPayload"))),
            get(&arguments[0], "price")
        )
    );
}

fn string_coerced_to_bool(content_type_header: &str) {
    let resolver = resolver(serializer(vec![object_normalizer(true)], vec![]), None);
    let argument = class_argument("payload", "FormPayloadWithBool", payload_attribute());
    let request = new_request(
        php_array! { "active" => "0" },
        content_type(content_type_header),
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert_eq!(
        (true, Value::Bool(false)),
        (
            arguments[0]
                .as_object()
                .is_some_and(|o| o.instance_of(&class("FormPayloadWithBool"))),
            get(&arguments[0], "active")
        )
    );
}

#[test]
fn testMapRequestPayloadWithFormDataCoercesStringToBool() {
    string_coerced_to_bool("application/x-www-form-urlencoded");
}

#[test]
fn testMapRequestPayloadWithJsonContentTypeStringValuesCoercesToBool() {
    string_coerced_to_bool("application/json");
}

/// `Request::create('/', 'POST', [], [], ['image' => $image],
/// ['CONTENT_TYPE' => 'multipart/form-data; boundary=foo'])`.
fn files_only_request(image: &Value) -> RequestHandle {
    create(
        "/",
        "POST",
        PhpArray::new(),
        php_array! { "image" => image.clone() },
        content_type("multipart/form-data; boundary=foo"),
        None,
    )
}

#[rstest]
#[case::plain(false, false)]
#[case::default_value(true, false)]
#[case::nullable(false, true)]
fn testMapRequestPayloadWithUploadedFilesOnly(
    #[case] has_default_value: bool,
    #[case] is_nullable: bool,
) {
    if !upstream_fetched() {
        return;
    }
    let image = small_image();
    let resolver = resolver(
        serializer(vec![object_normalizer(true)], vec![]),
        Some(MockValidator::valid()),
    );
    let argument = argument(
        "data",
        Some(&class("RequestPayloadWithFileAndScalars")),
        false,
        has_default_value.then_some(Value::Null),
        is_nullable,
        payload_attribute(),
    );

    let arguments = run(&resolver, &files_only_request(&image), &argument).unwrap();

    assert_eq!(
        Some(class("RequestPayloadWithFileAndScalars").as_str()),
        arguments[0].as_object().map(|o| o.class())
    );
    assert!(get(&arguments[0], "image").identical(&image));
}

#[test]
fn testMapRequestPayloadWithUploadedFilesOnlyValidatesMissingProperties() {
    if !upstream_fetched() {
        return;
    }
    let resolver = resolver(
        serializer(vec![object_normalizer(true)], vec![]),
        Some(MockValidator::never()),
    );
    let argument = class_argument("data", "RequestPayloadWithFile", payload_attribute());

    let error = run(&resolver, &files_only_request(&small_image()), &argument).unwrap_err();

    let (status, paths) = violation_paths(&error);
    assert_eq!((422, "price"), (status, paths[0].as_str()));
}

/// The status code and the property paths of the violations.
fn violation_paths(error: &Throwable) -> (i64, Vec<String>) {
    let (status, violations) = validation_failed(error).unwrap();
    let paths = violations.unwrap().into_iter().map(|(_, path)| path);
    (status, paths.collect())
}

#[test]
fn testRequestPayloadWithManyInvalidItemsReportsTheFirstErrors() {
    let content = format!("{{\"users\":[{}]}}", ["{}"; 1000].join(","));
    let resolver = resolver(
        serializer(
            vec![
                Arc::new(ArrayDenormalizer::default()),
                object_normalizer(true),
            ],
            vec![json()],
        ),
        Some(validator(false)),
    );
    let argument = class_argument("invalid", "UserList", payload_attribute());

    let error = run(&resolver, &post_json(Some(&content)), &argument).unwrap_err();

    let (status, paths) = violation_paths(&error);
    assert_eq!((422, 50), (status, paths.len()));
    assert_eq!("users[0].email", paths[0]);
    assert_eq!("users[24].password", paths[49]);
}

#[test]
fn testManyExtraAttributesReportTheFirstOnes() {
    let extra: Vec<String> = (1..=1000).map(|i| format!("\"k{i}\":0")).collect();
    let content = format!("{{\"price\":50,{}}}", extra.join(","));
    payload_fixtures::declare();
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(Arc::new(ClassMetadataFactory::new(Arc::new(
            AttributeLoader::default(),
        )))),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    let resolver = resolver(
        serializer(vec![Arc::new(normalizer)], vec![json()]),
        Some(validator(false)),
    );
    let attribute = MapRequestPayload {
        serialization_context: php_array! {
            "allow_extra_attributes" => false,
            "collect_extra_attributes_errors" => true,
        },
        ..MapRequestPayload::default()
    };
    let argument = class_argument("invalid", "RequestPayload", attribute.object());

    let error = run(&resolver, &post_json(Some(&content)), &argument).unwrap_err();

    let paths = violation_paths(&error).1;
    assert_eq!(50, paths.len());
    assert_eq!(("k1", "k50"), (paths[0].as_str(), paths[49].as_str()));
}

/// The anonymous decoder of one format, which multiplies the price that
/// the inner decoder read by 21.
#[derive(Debug)]
struct PriceDecoder {
    format: &'static str,
    decoder: Component,
}

impl DecoderInterface for PriceDecoder {
    fn decode(
        &self,
        data: &[u8],
        format: &str,
        context: &Context,
    ) -> symfony_serializer::Result<Value> {
        let inner = self.decoder.as_decoder().unwrap();
        let Value::Array(mut decoded) = inner.decode(data, format, context)? else {
            panic!("the payload is not an array")
        };
        let price = decoded.get(&Key::from("price")).unwrap();
        let price = php2rs_compatibility_tools::value::ops::to_int(price) * 21;
        decoded.insert("price", Value::Int(price));
        Ok(Value::Array(decoded))
    }

    fn supports_decoding(&self, format: &str, _: &Context) -> bool {
        self.format == format
    }
}

impl SerializerComponent for PriceDecoder {
    fn debug_type(&self) -> String {
        class("PriceDecoder")
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        Some(self)
    }
}

fn xml() -> Component {
    Arc::new(XmlEncoder::new(&PhpArray::new()))
}

#[rstest]
#[case::jsonld("jsonld", "application/ld+json", JSON_CONTENT, Value::Null, json())]
#[case::jsonapi(
    "jsonapi",
    "application/vnd.api+json",
    JSON_CONTENT,
    Value::Null,
    json()
)]
#[case::xml(
    "hal",
    "application/hal+xml",
    "<request><price>50</price></request>",
    Value::Null,
    xml()
)]
#[case::explicit_format(
    "jsonld",
    "application/ld+json",
    JSON_CONTENT,
    Value::string("jsonld"),
    json()
)]
#[case::parameters(
    "jsonld",
    "application/ld+json; charset=utf-8",
    JSON_CONTENT,
    Value::Null,
    json()
)]
fn testPayloadFormatSupportedByTheSerializerIsNotNormalized(
    #[case] format: &'static str,
    #[case] content_type_header: &str,
    #[case] content: &str,
    #[case] accept_format: Value,
    #[case] decoder: Component,
) {
    let resolver = resolver(
        serializer(
            vec![object_normalizer(false)],
            vec![json(), xml(), Arc::new(PriceDecoder { format, decoder })],
        ),
        None,
    );
    let request = create(
        "/",
        "POST",
        PhpArray::new(),
        PhpArray::new(),
        content_type(content_type_header),
        Some(content),
    );
    let attribute = MapRequestPayload {
        accept_format,
        ..MapRequestPayload::default()
    };
    let argument = class_argument("valid", "RequestPayload", attribute.object());

    let arguments = run(&resolver, &request, &argument).unwrap();

    assert!(
        equal_lists(&[request_payload(1050)], &arguments),
        "{arguments:?}"
    );
}

/// `createSerializerWithUploadedFiles($nameConverter)`.
fn serializer_with_uploaded_files(
    name_converter: Option<CamelCaseToSnakeCaseNameConverter>,
) -> Arc<dyn PayloadSerializer> {
    payload_fixtures::declare();
    let property_info = PropertyInfoExtractor::new(
        vec![],
        vec![
            Arc::new(PhpStanExtractor::default()),
            Arc::new(ReflectionExtractor::default()),
        ],
        vec![],
        vec![],
        vec![],
    );
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        name_converter: name_converter.map(|c| Arc::new(c) as _),
        property_type_extractor: Some(Arc::new(property_info)),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    serializer(
        vec![
            Arc::new(UploadedFileDenormalizer),
            Arc::new(ArrayDenormalizer::default()),
            Arc::new(normalizer),
        ],
        vec![],
    )
}

fn post_with_files(parameters: PhpArray, files: PhpArray) -> RequestHandle {
    create("/", "POST", parameters, files, PhpArray::new(), None)
}

#[test]
fn testMapRequestPayloadGivesUploadedFilesToPropertiesTypedForFiles() {
    if !upstream_fetched() {
        return;
    }
    let small = |name: &str| uploaded_file("file-small.txt", name);
    let big = |name: &str| uploaded_file("file-big.txt", name);
    let (avatar, document, attachment) = (
        small("avatar.txt"),
        small("document.txt"),
        small("attachment.txt"),
    );
    let images = PhpArray::list([small("image1.txt"), big("image2.txt")]);
    let (profile_avatar, cover) = (big("profile.txt"), big("cover.txt"));

    let resolver = resolver(
        serializer_with_uploaded_files(Some(CamelCaseToSnakeCaseNameConverter::new(None, true))),
        Some(MockValidator::valid()),
    );
    let argument = class_argument(
        "data",
        "RequestPayloadWithTypedUploads",
        payload_attribute(),
    );
    let request = post_with_files(
        php_array! { "title" => "Lyon", "profile" => php_array! { "name" => "Lyon" } },
        php_array! {
            "avatar" => avatar.clone(),
            "document" => document.clone(),
            "attachment" => attachment.clone(),
            "images" => images.clone(),
            "profile" => php_array! { "avatar" => profile_avatar.clone() },
            "cover_image" => cover.clone(),
        },
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    let payload = &arguments[0];
    let profile = get(payload, "profile");
    for (expected, actual) in [
        (Value::string("Lyon"), get(payload, "title")),
        (avatar, get(payload, "avatar")),
        (document, get(payload, "document")),
        (attachment, get(payload, "attachment")),
        (Value::Array(images), get(payload, "images")),
        (Value::string("Lyon"), get(&profile, "name")),
        (profile_avatar, get(&profile, "avatar")),
        (cover, get(payload, "coverImage")),
    ] {
        assert!(expected.identical(&actual), "{expected:?} {actual:?}");
    }
}

#[test]
fn testMapRequestPayloadDoesNotGiveUploadedFilesToPropertiesNotTypedForFiles() {
    if !upstream_fetched() {
        return;
    }
    let file = small_image();
    let resolver = resolver(
        serializer_with_uploaded_files(None),
        Some(MockValidator::valid()),
    );
    let argument = class_argument(
        "data",
        "RequestPayloadWithLooseUploads",
        payload_attribute(),
    );
    let request = post_with_files(
        php_array! { "title" => "Lyon" },
        php_array! {
            "nickname" => file.clone(),
            "untyped" => file.clone(),
            "tags" => PhpArray::list([file.clone()]),
            "anything" => file,
        },
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    let payload = &arguments[0];
    assert_eq!(Value::string("Lyon"), get(payload, "title"));
    let tags = get(payload, "tags");
    let tag = tags.as_array().and_then(|t| t.get(&Key::from(0))).cloned();
    for value in [
        get(payload, "nickname"),
        get(payload, "untyped"),
        tag.unwrap(),
        get(payload, "anything"),
    ] {
        let object = value.as_object().unwrap();
        assert!(!object.instance_of("SplFileInfo"));
        assert!(!object.instance_of("Stringable"));
    }

    let serializer =
        Serializer::new(vec![object_normalizer(false)], vec![], PhpArray::new()).unwrap();
    let data = NormalizerInterface::normalize(&*serializer, payload, None, &PhpArray::new());
    let encoded = php2rs_compatibility_tools::value::json::encode(&data.unwrap(), 0, 512)
        .unwrap()
        .json
        .unwrap();
    assert!(!encoded.contains("file-small.txt"), "{encoded}");
}

#[rstest]
#[case::title("title")]
#[case::label("label")]
#[case::scan("scan")]
fn testMapRequestPayloadRefusesUploadedFilesForOtherTypes(#[case] field: &str) {
    if !upstream_fetched() {
        return;
    }
    let resolver = resolver(serializer_with_uploaded_files(None), Some(validator(true)));
    let argument = class_argument(
        "data",
        "RequestPayloadWithLooseUploads",
        payload_attribute(),
    );
    let mut parameters = php_array! { "nickname" => "Lyon" };
    if field != "title" {
        parameters.insert("title", Value::string("Lyon"));
    }
    let request = post_with_files(parameters, php_array! { field => small_image() });

    let error = run(&resolver, &request, &argument).unwrap_err();

    let (status, message) = http_exception(&error).unwrap();
    assert_eq!(422, status);
    assert!(!message.contains(&fixtures_base_path()), "{message}");

    let (_, violations) = validation_failed(&error).unwrap();
    let violations = violations.unwrap();
    assert_eq!(1, violations.len());
    let (message, path) = &violations[0];
    assert_eq!(field, path);
    assert!(
        message.contains("This value should be of type"),
        "{message}"
    );
    let parameters = first_parameters(&error);
    assert!(!parameters.contains(&fixtures_base_path()), "{parameters}");
}

/// `json_encode($violations[0]->getParameters())`.
fn first_parameters(error: &Throwable) -> String {
    let exception = error.downcast_ref::<HttpException>().unwrap();
    let previous = exception.get_previous().unwrap();
    let previous = previous.downcast_ref::<ValidatorError>().unwrap();
    let ValidatorClass::ValidationFailed(failed) = &previous.class else {
        panic!("not a ValidationFailedException")
    };
    format!("{:?}", failed.1.iter().next().unwrap().get_parameters())
}

#[test]
fn testMapRequestPayloadWithEmptyFileInputConvertsScalars() {
    let resolver = resolver(serializer(vec![object_normalizer(true)], vec![]), None);
    let argument = class_argument(
        "data",
        "RequestPayloadWithFileAndScalars",
        payload_attribute(),
    );
    let request = create(
        "/",
        "POST",
        php_array! { "skuNumber" => "42", "published" => "true" },
        php_array! {
            "image" => php_array! {
                "name" => "",
                "type" => "",
                "tmp_name" => "",
                "error" => 4, // UPLOAD_ERR_NO_FILE
                "size" => 0,
            },
        },
        content_type("multipart/form-data; boundary=foo"),
        None,
    );

    let arguments = run(&resolver, &request, &argument).unwrap();

    let payload = &arguments[0];
    assert_eq!(
        (Value::Null, Value::Int(42), Value::Bool(true)),
        (
            get(payload, "image"),
            get(payload, "skuNumber"),
            get(payload, "published")
        )
    );
}
