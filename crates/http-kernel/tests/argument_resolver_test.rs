//! ArgumentResolverTest.php at symfony/http-kernel v8.2.3. Names and
//! assertions are PHPUnit's.
//!
//! PHP reflects a controller callable for its parameters; here each test
//! controller declares them (`ArgumentResolverTestController`'s methods,
//! `NullableController::action`, `VariadicController::action`, the closure
//! and the function), with the name `ArgumentMetadataFactory` reports. A
//! method, a closure, an invokable object and a function name all reach
//! the resolver as such a declaration.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolverTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::{GenericObject, StdClass};
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::argument_resolver::{
    ArgumentResolver, NamedResolvers, Resolvers, ValueResolver, ValueResolverInterface,
};
use php2rs_rustfony_http_kernel::controller::{
    Controller, ControllerResult, Parameter, as_request,
};
use php2rs_rustfony_http_kernel::controller_metadata::{ArgumentMetadata, ArgumentMetadataFactory};
use php2rs_rustfony_http_kernel::date_time_value_resolver::{DateTimeValueResolver, MapDateTime};
use php2rs_rustfony_http_kernel::exception::{
    HttpException, PhpClass, PhpException, Throwable, instance_of, message_of,
};
use php2rs_rustfony_http_kernel::query_parameter_value_resolver::{
    MapQueryParameter, QueryParameterValueResolver,
};
use php2rs_rustfony_http_kernel::request_header_value_resolver::{
    MapRequestHeader, RequestHeaderValueResolver,
};
use php2rs_rustfony_http_kernel::traceable_value_resolver::TraceableValueResolver;
use php2rs_rustfony_http_kernel::value_resolver::{
    DefaultValueResolver, RequestAttributeValueResolver,
};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session_object::{SESSION, SESSION_INTERFACE, declare_session_class};
use symfony_stopwatch::Stopwatch;

use crate::sessions::{self, EXTENDING_SESSION, ExtendingSession, is_same_session};

const TEST_CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Controller\\ArgumentResolverTestController";
const POST: &str = "Symfony\\Component\\HttpKernel\\Tests\\Controller\\Post";

fn get_resolver(
    chainable_resolvers: Resolvers,
    named_resolvers: Option<Vec<(String, Arc<dyn ValueResolverInterface>)>>,
) -> ArgumentResolver {
    ArgumentResolver::new(
        Some(Arc::new(ArgumentMetadataFactory)),
        chainable_resolvers,
        named_resolvers.map(NamedResolvers::locator),
    )
}

fn create(uri: &str) -> RequestHandle {
    Handle::new(Request::create(uri).unwrap())
}

fn set(request: &RequestHandle, name: &str, value: Value) {
    request.with_mut(|r| r.attributes_mut().set(name, value));
}

fn controller(name: &str, parameters: Vec<Parameter>) -> Controller {
    Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_name(name)
        .with_parameters(parameters)
}

fn method(method: &str, parameters: Vec<Parameter>) -> Controller {
    controller(&format!("{TEST_CONTROLLER}::{method}"), parameters)
}

fn p(name: &str) -> Parameter {
    Parameter::new(name)
}

fn arguments(
    resolver: &ArgumentResolver,
    request: &RequestHandle,
    controller: &Controller,
) -> Vec<Value> {
    resolver.get_arguments(request, controller, None).unwrap()
}

fn error(
    resolver: &ArgumentResolver,
    request: &RequestHandle,
    controller: &Controller,
) -> Throwable {
    resolver
        .get_arguments(request, controller, None)
        .unwrap_err()
}

fn s(value: &str) -> Value {
    Value::string(value)
}

/// `[new ArgumentResolverTestController(), 'controllerWithFoo']`.
fn controller_with_foo() -> Controller {
    method("controllerWithFoo", vec![p("foo")])
}

fn controller_with_foo_and_default_bar() -> Controller {
    method(
        "controllerWithFooAndDefaultBar",
        vec![p("foo"), p("bar").with_default(Value::Null)],
    )
}

fn post(title: &str) -> Value {
    Value::Object(Arc::new(GenericObject::new(
        POST,
        php_array!["title" => title],
    )))
}

/// `TestEntityValueResolver`.
struct TestEntityValueResolver;

impl ValueResolverInterface for TestEntityValueResolver {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\HttpKernel\\Tests\\Controller\\TestEntityValueResolver"
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        let title = request.with(|r| {
            if r.request().has("title") {
                r.request().get("title", Value::Null).ok()
            } else {
                None
            }
        });
        Ok(match (argument.get_type(), title) {
            (Some(POST), Some(Value::String(title))) => vec![post(&title.to_string_lossy())],
            _ => Vec::new(),
        })
    }
}

/// A value resolver that throws a `NearMissValueResolverException`.
struct NearMiss(&'static str);

impl ValueResolverInterface for NearMiss {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\HttpKernel\\Controller\\ValueResolverInterface@anonymous"
    }

    fn resolve(&self, _: &RequestHandle, _: &ArgumentMetadata) -> Result<Vec<Value>, Throwable> {
        Err(PhpException::new(PhpClass::NearMissValueResolverException, self.0).throwable())
    }
}

/// A mock that returns `[123]` and counts its calls.
#[derive(Default)]
struct Returns123(AtomicUsize);

impl ValueResolverInterface for Returns123 {
    fn class(&self) -> &'static str {
        "MockObject_ValueResolverInterface"
    }

    fn resolve(&self, _: &RequestHandle, _: &ArgumentMetadata) -> Result<Vec<Value>, Throwable> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(vec![Value::Int(123)])
    }
}

fn resolver_classes(resolver: &ArgumentResolver) -> Vec<String> {
    resolver
        .resolvers()
        .iter()
        .map(|(_, r)| r.class().to_owned())
        .collect()
}

#[test]
fn testDefaultState() {
    assert_eq!(
        resolver_classes(&get_resolver(Vec::new(), None)),
        resolver_classes(&ArgumentResolver::default())
    );
    assert_ne!(
        resolver_classes(&get_resolver(Vec::new(), None)),
        resolver_classes(&ArgumentResolver::new(
            None,
            vec![(None, Arc::new(RequestAttributeValueResolver))],
            None
        ))
    );
}

#[test]
fn testGetArguments() {
    let request = create("/");
    set(&request, "foo", s("foo"));
    let controller = controller_with_foo();

    assert_eq!(
        vec![s("foo")],
        arguments(&get_resolver(Vec::new(), None), &request, &controller),
        "->getArguments() returns an array of arguments for the controller method"
    );
}

#[test]
fn testGetArgumentsReturnsEmptyArrayWhenNoArguments() {
    let request = create("/");
    let controller = method("controllerWithoutArguments", Vec::new());

    assert!(
        arguments(&get_resolver(Vec::new(), None), &request, &controller).is_empty(),
        "->getArguments() returns an empty array if the method takes no arguments"
    );
}

#[test]
fn testGetArgumentsUsesDefaultValue() {
    let request = create("/");
    set(&request, "foo", s("foo"));
    let controller = controller_with_foo_and_default_bar();

    assert_eq!(
        vec![s("foo"), Value::Null],
        arguments(&get_resolver(Vec::new(), None), &request, &controller),
        "->getArguments() uses default values if present"
    );
}

#[test]
fn testGetArgumentsOverrideDefaultValueByRequestAttribute() {
    let request = create("/");
    set(&request, "foo", s("foo"));
    set(&request, "bar", s("bar"));
    let controller = controller_with_foo_and_default_bar();

    assert_eq!(
        vec![s("foo"), s("bar")],
        arguments(&get_resolver(Vec::new(), None), &request, &controller),
        "->getArguments() overrides default values if provided in the request attributes"
    );
}

#[test]
fn testGetArgumentsFromClosure() {
    let request = create("/");
    set(&request, "foo", s("foo"));
    // static function ($foo) {}
    let controller = controller("{closure}", vec![p("foo")]);

    assert_eq!(
        vec![s("foo")],
        arguments(&get_resolver(Vec::new(), None), &request, &controller)
    );
}

#[test]
fn testGetArgumentsUsesDefaultValueFromClosure() {
    let request = create("/");
    set(&request, "foo", s("foo"));
    // static function ($foo, $bar = 'bar') {}
    let controller = controller("{closure}", vec![p("foo"), p("bar").with_default(s("bar"))]);

    assert_eq!(
        vec![s("foo"), s("bar")],
        arguments(&get_resolver(Vec::new(), None), &request, &controller)
    );
}

#[test]
fn testGetArgumentsFromInvokableObject() {
    let request = create("/");
    set(&request, "foo", s("foo"));
    // new ArgumentResolverTestController(): __invoke($foo, $bar = null)
    let controller = method(
        "__invoke",
        vec![p("foo"), p("bar").with_default(Value::Null)],
    );

    assert_eq!(
        vec![s("foo"), Value::Null],
        arguments(&get_resolver(Vec::new(), None), &request, &controller)
    );

    // Test default bar overridden by request attribute
    set(&request, "bar", s("bar"));

    assert_eq!(
        vec![s("foo"), s("bar")],
        arguments(&get_resolver(Vec::new(), None), &request, &controller)
    );
}

#[test]
fn testGetArgumentsFromFunctionName() {
    let request = create("/");
    set(&request, "foo", s("foo"));
    set(&request, "foobar", s("foobar"));
    let controller = controller(
        "Symfony\\Component\\HttpKernel\\Tests\\Controller\\controller_function",
        vec![p("foo"), p("foobar")],
    );

    assert_eq!(
        vec![s("foo"), s("foobar")],
        arguments(&get_resolver(Vec::new(), None), &request, &controller)
    );
}

#[test]
fn testGetArgumentsFailsOnUnresolvedValue() {
    let request = create("/");
    set(&request, "foo", s("foo"));
    set(&request, "foobar", s("foobar"));
    let controller = method(
        "controllerWithFooBarFoobar",
        vec![p("foo"), p("bar"), p("foobar")],
    );

    let e = error(&get_resolver(Vec::new(), None), &request, &controller);
    assert!(
        instance_of(e.as_ref(), "RuntimeException"),
        "->getArguments() throws a \\RuntimeException exception if it cannot determine the argument value"
    );
}

#[test]
fn testGetArgumentsInjectsRequest() {
    let request = create("/");
    let controller = method(
        "controllerWithRequest",
        vec![p("request").typed("Symfony\\Component\\HttpFoundation\\Request")],
    );

    let arguments = arguments(&get_resolver(Vec::new(), None), &request, &controller);
    assert_eq!(1, arguments.len(), "->getArguments() injects the request");
    assert!(as_request(&arguments[0]).unwrap().same(&request));
}

fn variadic_controller() -> Controller {
    controller(
        "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Controller\\VariadicController::action",
        vec![p("foo"), p("bar").variadic()],
    )
}

#[test]
fn testGetVariadicArguments() {
    let request = create("/");
    set(&request, "foo", s("foo"));
    set(&request, "bar", Value::Array(php_array!["foo", "bar"]));

    assert_eq!(
        vec![s("foo"), s("foo"), s("bar")],
        arguments(
            &get_resolver(Vec::new(), None),
            &request,
            &variadic_controller()
        )
    );
}

#[test]
fn testGetVariadicArgumentsWithoutArrayInRequest() {
    let request = create("/");
    set(&request, "foo", s("foo"));
    set(&request, "bar", s("foo"));

    let e = error(
        &get_resolver(Vec::new(), None),
        &request,
        &variadic_controller(),
    );
    assert!(instance_of(e.as_ref(), "InvalidArgumentException"));
}

#[test]
fn testIfExceptionIsThrownWhenMissingAnArgument() {
    let request = create("/");
    let controller = controller_with_foo();

    let e = error(&get_resolver(Vec::new(), None), &request, &controller);
    assert!(instance_of(e.as_ref(), "RuntimeException"));
    assert!(message_of(e.as_ref()).to_string_lossy().contains(&format!(
        "Controller \"{TEST_CONTROLLER}::controllerWithFoo\" requires the \"$foo\" argument that could not be resolved. Either the argument is nullable and no null value has been provided, no default value has been provided or there is a non-optional argument after this one."
    )));
}

/// `NullableController::action(?string $foo, ?\stdClass $bar, ?string
/// $baz = 'value', string $last = '')`.
fn nullable_controller() -> Controller {
    controller(
        "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Controller\\NullableController::action",
        vec![
            p("foo").typed("string").nullable(),
            p("bar").typed("stdClass").nullable(),
            p("baz").typed("string").nullable().with_default(s("value")),
            p("last").typed("string").with_default(s("")),
        ],
    )
}

#[test]
fn testGetNullableArguments() {
    let request = create("/");
    set(&request, "foo", s("foo"));
    let bar = StdClass::object(PhpArray::new());
    set(&request, "bar", bar);
    set(&request, "last", s("last"));

    let arguments = arguments(
        &get_resolver(Vec::new(), None),
        &request,
        &nullable_controller(),
    );
    assert_eq!(4, arguments.len());
    assert_eq!(s("foo"), arguments[0]);
    assert!(matches!(&arguments[1], Value::Object(o) if o.class() == "stdClass"));
    assert_eq!(s("value"), arguments[2]);
    assert_eq!(s("last"), arguments[3]);
}

#[test]
fn testGetNullableArgumentsWithDefaults() {
    let request = create("/");
    set(&request, "last", s("last"));

    assert_eq!(
        vec![Value::Null, Value::Null, s("value"), s("last")],
        arguments(
            &get_resolver(Vec::new(), None),
            &request,
            &nullable_controller()
        )
    );
}

/// `Request::create('/')` with `setSession($session)`.
fn with_session(session: &Arc<dyn SessionInterface>) -> RequestHandle {
    let request = create("/");
    request.with_mut(|r| r.set_session(Arc::clone(session)));
    request
}

fn session_method(method_name: &str, type_name: &str) -> Controller {
    method(method_name, vec![p("session").typed(type_name)])
}

#[test]
fn testGetSessionArguments() {
    let session: Arc<dyn SessionInterface> = Arc::new(sessions::session());
    let request = with_session(&session);
    let controller = session_method("controllerWithSession", SESSION);

    assert!(is_same_session(
        &arguments(&get_resolver(Vec::new(), None), &request, &controller),
        &session
    ));
}

#[test]
fn testGetSessionArgumentsWithExtendedSession() {
    let session: Arc<dyn SessionInterface> = Arc::new(ExtendingSession::new());
    let request = with_session(&session);
    let controller = session_method("controllerWithExtendingSession", EXTENDING_SESSION);

    assert!(is_same_session(
        &arguments(&get_resolver(Vec::new(), None), &request, &controller),
        &session
    ));
}

#[test]
fn testGetSessionArgumentsWithInterface() {
    let session: Arc<dyn SessionInterface> = Arc::new(sessions::session());
    let request = with_session(&session);
    let controller = session_method("controllerWithSessionInterface", SESSION_INTERFACE);

    assert!(is_same_session(
        &arguments(&get_resolver(Vec::new(), None), &request, &controller),
        &session
    ));
}

#[test]
fn testGetSessionMissMatchWithInterface() {
    declare_session_class(EXTENDING_SESSION);
    let session: Arc<dyn SessionInterface> = Arc::new(sessions::session());
    let request = with_session(&session);
    let controller = session_method("controllerWithExtendingSession", EXTENDING_SESSION);

    let e = error(&get_resolver(Vec::new(), None), &request, &controller);
    assert!(instance_of(e.as_ref(), "RuntimeException"));
}

#[test]
fn testGetSessionMissMatchWithImplementation() {
    declare_session_class(EXTENDING_SESSION);
    let session: Arc<dyn SessionInterface> = Arc::new(sessions::session());
    let request = with_session(&session);
    let controller = session_method("controllerWithExtendingSession", EXTENDING_SESSION);

    let e = error(&get_resolver(Vec::new(), None), &request, &controller);
    assert!(instance_of(e.as_ref(), "RuntimeException"));
}

#[test]
fn testGetSessionMissMatchOnNull() {
    let request = create("/");
    let controller = method(
        "controllerWithExtendingSession",
        vec![p("session").typed(EXTENDING_SESSION)],
    );

    let e = error(&get_resolver(Vec::new(), None), &request, &controller);
    assert!(instance_of(e.as_ref(), "RuntimeException"));
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "getResolver()'s nullable $namedResolvers"
)]
fn named(
    resolvers: Vec<(&str, Arc<dyn ValueResolverInterface>)>,
) -> Option<Vec<(String, Arc<dyn ValueResolverInterface>)>> {
    Some(
        resolvers
            .into_iter()
            .map(|(name, r)| (name.to_owned(), r))
            .collect(),
    )
}

fn targeting(resolver: &str, disabled: bool) -> Value {
    ValueResolver::new(resolver, disabled).object()
}

#[test]
fn testTargetedResolver() {
    let resolver = get_resolver(
        Vec::new(),
        named(vec![(
            DefaultValueResolver::CLASS,
            Arc::new(DefaultValueResolver),
        )]),
    );

    let request = create("/");
    set(&request, "foo", s("bar"));
    let controller = method(
        "controllerTargetingResolver",
        vec![
            p("foo")
                .typed("int")
                .with_default(Value::Int(1))
                .with_attributes([targeting(DefaultValueResolver::CLASS, false)]),
        ],
    );

    assert_eq!(
        vec![Value::Int(1)],
        arguments(&resolver, &request, &controller)
    );
}

#[test]
fn testTargetedResolverWithDefaultValue() {
    let resolver = get_resolver(
        Vec::new(),
        named(vec![(
            "Symfony\\Component\\HttpKernel\\Tests\\Controller\\TestEntityValueResolver",
            Arc::new(TestEntityValueResolver),
        )]),
    );

    let request = create("/");
    let controller = method(
        "controllerTargetingResolverWithDefaultValue",
        vec![
            p("foo")
                .typed(POST)
                .with_default(post("Default"))
                .with_attributes([targeting(
                    "Symfony\\Component\\HttpKernel\\Tests\\Controller\\TestEntityValueResolver",
                    false,
                )]),
        ],
    );

    let arguments = arguments(&resolver, &request, &controller);

    assert_eq!(1, arguments.len());
    let Value::Object(post) = &arguments[0] else {
        panic!("a Post");
    };
    assert_eq!(Some(&s("Default")), post.properties().get(&"title".into()));
}

#[test]
fn testTargetedResolverWithNullableValue() {
    let resolver = get_resolver(
        Vec::new(),
        named(vec![(
            "Symfony\\Component\\HttpKernel\\Tests\\Controller\\TestEntityValueResolver",
            Arc::new(TestEntityValueResolver),
        )]),
    );

    let request = create("/");
    let controller = method(
        "controllerTargetingResolverWithNullableValue",
        vec![p("foo").typed(POST).nullable().with_attributes([targeting(
            "Symfony\\Component\\HttpKernel\\Tests\\Controller\\TestEntityValueResolver",
            false,
        )])],
    );

    assert_eq!(
        vec![Value::Null],
        arguments(&resolver, &request, &controller)
    );
}

#[test]
fn testTargetedResolverWithRequestAttributeValue() {
    let resolver = get_resolver(
        Vec::new(),
        named(vec![(
            "Symfony\\Component\\HttpKernel\\Tests\\Controller\\TestEntityValueResolver",
            Arc::new(TestEntityValueResolver),
        )]),
    );

    let request = create("/");
    let object = post("Random 1700000000");
    set(&request, "foo", object.clone());
    let controller = method(
        "controllerTargetingResolverWithTestEntity",
        vec![p("foo").typed(POST).with_attributes([targeting(
            "Symfony\\Component\\HttpKernel\\Tests\\Controller\\TestEntityValueResolver",
            false,
        )])],
    );

    let arguments = arguments(&resolver, &request, &controller);
    assert_eq!(1, arguments.len());
    assert!(arguments[0].identical(&object));
}

#[test]
fn testDisabledResolver() {
    let resolver = get_resolver(Vec::new(), named(Vec::new()));

    let request = create("/");
    set(&request, "foo", s("bar"));
    let controller = method(
        "controllerDisablingResolver",
        vec![
            p("foo")
                .typed("int")
                .with_default(Value::Int(1))
                .with_attributes([targeting(RequestAttributeValueResolver::CLASS, true)]),
        ],
    );

    assert_eq!(
        vec![Value::Int(1)],
        arguments(&resolver, &request, &controller)
    );
}

// --- Source resolvers ---

type NamedResolver = (&'static str, Arc<dyn ValueResolverInterface>);

fn query_resolver() -> NamedResolver {
    (
        QueryParameterValueResolver::CLASS,
        Arc::new(QueryParameterValueResolver::new(Arc::new(
            Registry::default(),
        ))),
    )
}

fn header_resolver() -> NamedResolver {
    (
        RequestHeaderValueResolver::CLASS,
        Arc::new(RequestHeaderValueResolver),
    )
}

fn date_time_resolver() -> NamedResolver {
    (
        DateTimeValueResolver::CLASS,
        Arc::new(DateTimeValueResolver::new(None)),
    )
}

/// `getResolver([new DateTimeValueResolver(), new
/// RequestAttributeValueResolver(), new DefaultValueResolver()],
/// $namedResolvers)`, or without the first one.
fn source_resolver(with_date_time: bool, named_resolvers: Vec<NamedResolver>) -> ArgumentResolver {
    let mut resolvers: Resolvers = Vec::new();
    if with_date_time {
        resolvers.push((None, date_time_resolver().1));
    }
    resolvers.push((None, Arc::new(RequestAttributeValueResolver)));
    resolvers.push((None, Arc::new(DefaultValueResolver)));
    get_resolver(resolvers, named(named_resolvers))
}

/// `controllerWith...(#[$attributes] \DateTimeImmutable $name)`.
fn date_time_controller(name: &str, attributes: impl IntoIterator<Item = Value>) -> Controller {
    method(
        "controllerWithDateTime",
        vec![
            p(name)
                .typed("DateTimeImmutable")
                .with_attributes(attributes),
        ],
    )
}

fn map_query_parameter() -> Value {
    MapQueryParameter::new().object()
}

/// `$arguments[0]->format('Y-m-d')`, for one `\DateTimeImmutable`.
#[track_caller]
fn assert_date(arguments: &[Value]) {
    assert_eq!(1, arguments.len());
    let object = arguments[0].as_object().unwrap();
    assert!(object.instance_of("DateTimeImmutable"));
    let date = date_of(&arguments[0]).unwrap();
    assert_eq!("2026-01-15", date.format("Y-m-d"));
}

#[test]
fn testSourceResolverStagesTheValueForATypeResolver() {
    let resolver = source_resolver(true, vec![query_resolver()]);
    let controller = date_time_controller("from", [map_query_parameter()]);

    assert_date(&arguments(
        &resolver,
        &create("/?from=2026-01-15"),
        &controller,
    ));
}

#[test]
fn testTracedSourceResolverStagesTheValueForATypeResolver() {
    let (name, inner) = query_resolver();
    let traced = TraceableValueResolver::wrap(inner, Arc::new(Stopwatch::new(false)));
    let resolver = source_resolver(true, vec![(name, traced)]);
    let controller = date_time_controller("from", [map_query_parameter()]);

    assert_date(&arguments(
        &resolver,
        &create("/?from=2026-01-15"),
        &controller,
    ));
}

#[test]
fn testSourceResolverStagesTheValueUnderTheArgumentName() {
    let resolver = source_resolver(true, vec![query_resolver()]);
    let renamed = MapQueryParameter {
        name: Some("d".into()),
        ..MapQueryParameter::new()
    };
    let controller = date_time_controller("from", [renamed.object()]);

    assert_date(&arguments(
        &resolver,
        &create("/?d=2026-01-15"),
        &controller,
    ));
}

#[test]
fn testHeaderSourceResolverStagesTheValueForATypeResolver() {
    let resolver = source_resolver(true, vec![header_resolver()]);
    let request = create("/");
    request
        .with_mut(|r| r.headers_mut().set(b"x-since", "2026-01-15", true))
        .unwrap();
    let controller =
        date_time_controller("since", [MapRequestHeader::new(Some("x-since")).object()]);

    assert_date(&arguments(&resolver, &request, &controller));
}

/// `new Post($request->attributes->get($argument->getName()) ??
/// $request->attributes->get('id'))`.
struct PostResolver;

impl ValueResolverInterface for PostResolver {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\HttpKernel\\Controller\\ValueResolverInterface@anonymous"
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        let title = request.with(|r| {
            let id = r.attributes().get("id", Value::Null);
            r.attributes().get(argument.get_name(), id)
        });
        let title = title.to_php_string().unwrap_or_default();
        Ok(vec![post(&title.to_string_lossy())])
    }
}

#[rstest]
#[case::query_parameter(map_query_parameter())]
#[case::header(MapRequestHeader::new(None).object())]
fn testNextResolversDoNotReplaceAMissingSourceValue(#[case] attribute: Value) {
    let resolver = get_resolver(
        vec![
            (None, Arc::new(PostResolver)),
            (None, Arc::new(RequestAttributeValueResolver)),
            (None, Arc::new(DefaultValueResolver)),
        ],
        named(vec![query_resolver(), header_resolver()]),
    );
    let related = p("related")
        .typed(POST)
        .nullable()
        .with_default(Value::Null)
        .with_attributes([attribute]);
    let controller = method("closure", vec![related]);

    let request = create("/");
    set(&request, "id", s("5"));

    assert_eq!(
        vec![Value::Null],
        arguments(&resolver, &request, &controller)
    );

    let request = create("/?related=7");
    set(&request, "id", s("5"));
    request
        .with_mut(|r| r.headers_mut().set(b"related", "7", true))
        .unwrap();

    let arguments = arguments(&resolver, &request, &controller);
    let title = arguments[0]
        .as_object()
        .and_then(|o| o.properties().get(&"title".into()).cloned());
    assert_eq!(Some(s("7")), title);
}

#[test]
fn testSourceResolverStillReportsWhenNothingTypesTheValue() {
    let resolver = source_resolver(false, vec![query_resolver()]);
    let controller = date_time_controller("from", [map_query_parameter()]);

    let e = error(&resolver, &create("/?from=2026-01-15"), &controller);

    assert!(instance_of(e.as_ref(), "RuntimeException"));
    let message = message_of(e.as_ref()).to_string_lossy().into_owned();
    assert!(
        message.contains("no resolver converted the staged value"),
        "{message}"
    );
}

#[test]
fn testSourceResolverRunsFirstWhenPinnedTogetherWithATypeResolver() {
    let resolver = source_resolver(false, vec![query_resolver(), date_time_resolver()]);
    let controller = date_time_controller(
        "to",
        [
            MapDateTime::new(Some("d/m/Y")).object(),
            map_query_parameter(),
        ],
    );

    assert_date(&arguments(
        &resolver,
        &create("/?to=15/01/2026"),
        &controller,
    ));
}

/// The `\LogicException` for two pinned resolvers.
#[track_caller]
fn assert_only_one_can_be_pinned(resolver: &ArgumentResolver, uri: &str, controller: &Controller) {
    let e = error(resolver, &create(uri), controller);
    assert!(instance_of(e.as_ref(), "LogicException"));
    let message = message_of(e.as_ref()).to_string_lossy().into_owned();
    assert!(
        message.contains("You can only pin one resolver per argument"),
        "{message}"
    );
}

#[test]
fn testPinningTwoSourceResolversIsRejected() {
    let resolver = get_resolver(
        vec![(None, Arc::new(DefaultValueResolver))],
        named(vec![query_resolver(), header_resolver()]),
    );
    let controller = date_time_controller(
        "from",
        [map_query_parameter(), MapRequestHeader::new(None).object()],
    );

    assert_only_one_can_be_pinned(&resolver, "/?from=2026-01-15", &controller);
}

#[test]
fn testPinningTwoNonSourceResolversIsRejected() {
    let resolver = get_resolver(
        vec![(None, Arc::new(DefaultValueResolver))],
        named(vec![
            date_time_resolver(),
            (
                TestEntityValueResolver.class(),
                Arc::new(TestEntityValueResolver),
            ),
        ]),
    );
    let controller = date_time_controller(
        "from",
        [
            MapDateTime::new(None).object(),
            targeting(TestEntityValueResolver.class(), false),
        ],
    );

    assert_only_one_can_be_pinned(&resolver, "/", &controller);
}

#[test]
fn testSourceResolverRejectsAnArrayForASingleValueArgument() {
    let resolver = source_resolver(true, vec![query_resolver()]);
    let controller = date_time_controller("from", [map_query_parameter()]);

    let e = error(&resolver, &create("/?from[]=2026-01-15"), &controller);

    assert_eq!(
        Some(404),
        e.downcast_ref::<HttpException>()
            .map(HttpException::get_status_code)
    );
    assert_eq!(
        "Invalid query parameter \"from\".",
        message_of(e.as_ref()).to_string_lossy()
    );
}

#[test]
fn testManyTargetedResolvers() {
    let resolver = get_resolver(Vec::new(), named(Vec::new()));

    let request = create("/");
    let controller = method(
        "controllerTargetingManyResolvers",
        vec![p("foo").typed("int").with_attributes([
            targeting(RequestAttributeValueResolver::CLASS, false),
            targeting(DefaultValueResolver::CLASS, false),
        ])],
    );

    let e = error(&resolver, &request, &controller);
    assert!(instance_of(e.as_ref(), "LogicException"));
}

#[test]
fn testUnknownTargetedResolver() {
    let resolver = get_resolver(Vec::new(), named(Vec::new()));

    let request = create("/");
    let controller = method(
        "controllerTargetingUnknownResolver",
        vec![
            p("bar")
                .typed("int")
                .with_attributes([targeting("foo", false)]),
        ],
    );

    let e = error(&resolver, &request, &controller);
    assert!(instance_of(
        e.as_ref(),
        "Symfony\\Component\\HttpKernel\\Exception\\ResolverNotFoundException"
    ));
}

#[test]
fn testResolversChainCompletionWhenResolverThrowsSpecialException() {
    let failing_value_resolver: Arc<dyn ValueResolverInterface> =
        Arc::new(NearMiss("This resolver throws an exception"));
    // Put failing value resolver in the beginning
    let expected_to_call_value_resolver = Arc::new(Returns123::default());

    let mut resolvers: Resolvers = vec![(None, failing_value_resolver)];
    resolvers.extend(
        ArgumentResolver::get_default_argument_value_resolvers()
            .into_iter()
            .map(|r| (None, r)),
    );
    resolvers.push((None, expected_to_call_value_resolver.clone()));
    let resolver = get_resolver(resolvers, None);
    let request = create("/");
    let controller = controller_with_foo();

    let actual_arguments = arguments(&resolver, &request, &controller);
    assert_eq!(vec![Value::Int(123)], actual_arguments);
    assert_eq!(1, expected_to_call_value_resolver.0.load(Ordering::SeqCst));
}

#[test]
fn testExceptionListSingle() {
    let resolver = get_resolver(
        vec![(
            None,
            Arc::new(NearMiss("Some reason why value could not be resolved.")),
        )],
        None,
    );
    let request = create("/");
    let controller = controller_with_foo();

    let e = error(&resolver, &request, &controller);
    assert!(instance_of(e.as_ref(), "RuntimeException"));
    assert!(message_of(e.as_ref()).to_string_lossy().contains(
        "Controller \"Symfony\\Component\\HttpKernel\\Tests\\Controller\\ArgumentResolverTestController::controllerWithFoo\" requires the \"$foo\" argument that could not be resolved. Some reason why value could not be resolved."
    ));
}

#[test]
fn testExceptionListMultiple() {
    let resolver = get_resolver(
        vec![
            (
                None,
                Arc::new(NearMiss("Some reason why value could not be resolved.")),
            ),
            (
                None,
                Arc::new(NearMiss("Another reason why value could not be resolved.")),
            ),
        ],
        None,
    );
    let request = create("/");
    let controller = controller_with_foo();

    let e = error(&resolver, &request, &controller);
    assert!(instance_of(e.as_ref(), "RuntimeException"));
    assert!(message_of(e.as_ref()).to_string_lossy().contains(
        "Controller \"Symfony\\Component\\HttpKernel\\Tests\\Controller\\ArgumentResolverTestController::controllerWithFoo\" requires the \"$foo\" argument that could not be resolved. Possible reasons: 1) Some reason why value could not be resolved. 2) Another reason why value could not be resolved."
    ));
}
