//! Port of RateLimitValueResolverTest.php.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/RateLimitValueResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::applied_rate_limit::AppliedRateLimit;
use php2rs_rustfony_http_kernel::argument_resolver::{
    ArgumentResolver, ValueResolverInterface as _,
};
use php2rs_rustfony_http_kernel::controller::{Controller, Parameter, ResponseHandle};
use php2rs_rustfony_http_kernel::controller_attributes_listener::ControllerAttributesListener;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::event::ControllerArgumentsEvent;
use php2rs_rustfony_http_kernel::exception::{
    PhpClass, PhpException, Throwable, instance_of, message_of,
};
use php2rs_rustfony_http_kernel::http_kernel::{
    HttpKernel, HttpKernelInterface as _, KernelEvents,
};
use php2rs_rustfony_http_kernel::rate_limit_attribute_listener::{
    RATE_LIMIT_ATTRIBUTE, RateLimit as RateLimitAttribute, RateLimitAttributeListener, RateLimiters,
};
use php2rs_rustfony_http_kernel::rate_limit_value_resolver::RateLimitValueResolver;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _, Listener};
use symfony_expression_language::expression::Expression;
use symfony_rate_limiter::rate_limit::RateLimit;
use symfony_rate_limiter::rate_limiter_factory::RateLimiterFactory;
use symfony_rate_limiter::rate_limiter_factory_interface::RateLimiterFactoryInterface;
use symfony_rate_limiter::service_object::{RATE_LIMIT, RateLimitObject};
use symfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;

use crate::attribute_kernel::{
    create, make_http_kernel, null_controller, request_to, responding, response, set_attribute,
};
use crate::event_fixtures::{MAIN_REQUEST, kernel};
use crate::http_cache::content;

const CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Controller\\ArgumentResolver\\RateLimitedController";

/// `new RateLimit($available, new \DateTimeImmutable('+1 minute'), true, $limit)`.
fn rate_limit(available: i64, limit: i64) -> RateLimit {
    RateLimit::new(
        available,
        DateTimeImmutable::new("+1 minute", None).unwrap(),
        true,
        limit,
    )
}

fn applied(rate_limit: RateLimit, expose_headers: bool, tokens: i64) -> AppliedRateLimit {
    AppliedRateLimit {
        rate_limit,
        tokens,
        expose_headers,
    }
}

fn applied_value(applied: &[&AppliedRateLimit]) -> Value {
    Value::Array(PhpArray::list(
        applied.iter().map(|a| Value::new_object((*a).clone())),
    ))
}

/// `new ArgumentMetadata('rateLimit', RateLimit::class, false, false, null, true)`.
fn argument() -> ArgumentMetadata {
    metadata("rateLimit", None, true, "n/a")
}

fn metadata(
    name: &str,
    default: Option<Value>,
    nullable: bool,
    controller: &str,
) -> ArgumentMetadata {
    ArgumentMetadata::new(
        name,
        Some(RATE_LIMIT),
        false,
        default.is_some(),
        default.unwrap_or_default(),
        nullable,
        Vec::new(),
        controller,
    )
}

/// `new ControllerArgumentsEvent($kernel, static fn () => null,
/// $arguments, $request, null)`.
fn event(
    arguments: Vec<Value>,
    request: &symfony_http_foundation::request_stack::RequestHandle,
) -> ControllerArgumentsEvent {
    ControllerArgumentsEvent::with_controller(
        kernel(),
        null_controller(),
        arguments,
        request.clone(),
        None,
    )
}

/// `map($applied, ...$arguments)`: the rate limits of the arguments.
fn map(
    applied: &[&AppliedRateLimit],
    arguments: &[ArgumentMetadata],
) -> Result<Vec<Option<RateLimit>>, Throwable> {
    let resolver = RateLimitValueResolver::new();
    let request = create("/", "GET", None);
    set_attribute(&request, RATE_LIMIT_ATTRIBUTE, applied_value(applied));

    let placeholders = arguments
        .iter()
        .map(|argument| resolver.resolve(&request, argument).unwrap().remove(0))
        .collect();

    let event = event(placeholders, &request);
    resolver.on_kernel_controller_arguments(&event)?;
    Ok(event
        .get_arguments()
        .iter()
        .map(|argument| {
            assert!(argument.is_null() || RateLimitObject::of(argument).is_some());
            RateLimitObject::of(argument).cloned()
        })
        .collect())
}

#[test]
fn testResolveSkipsOtherArguments() {
    let resolver = RateLimitValueResolver::new();
    let request = create("/", "GET", None);

    for argument in [
        ArgumentMetadata::simple("id", Some("int"), false, false, Value::Null),
        ArgumentMetadata::simple("limit", None, false, false, Value::Null),
        ArgumentMetadata::simple("limits", Some(RATE_LIMIT), true, false, Value::Null),
    ] {
        assert_eq!(0, resolver.resolve(&request, &argument).unwrap().len());
    }
}

#[test]
fn testVariadicRateLimitsAreLeftToOtherResolvers() {
    let request = create("/", "GET", None);
    let limits = [rate_limit(4, 5), rate_limit(2, 5)];
    set_attribute(
        &request,
        "limits",
        Value::Array(PhpArray::list(limits.clone().map(RateLimitObject::value))),
    );

    let controller =
        null_controller().with_parameters([Parameter::new("limits").typed(RATE_LIMIT).variadic()]);
    let mut resolvers: Vec<
        Arc<dyn php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface>,
    > = vec![Arc::new(RateLimitValueResolver::new())];
    resolvers.extend(ArgumentResolver::get_default_argument_value_resolvers());
    let resolver = ArgumentResolver::new(
        None,
        resolvers.into_iter().map(|r| (None, r)).collect(),
        None,
    );
    let arguments = resolver
        .get_arguments(&request, &controller, Some(controller.parameters()))
        .unwrap();

    let given: Vec<_> = arguments
        .iter()
        .map(|argument| RateLimitObject::of(argument).unwrap().clone())
        .collect();
    assert_eq!(limits.to_vec(), given);
}

#[test]
fn testResolvesTheRateLimitWithTheFewestRemainingCalls() {
    let exposed = applied(rate_limit(8, 10), true, 1);
    let hidden = applied(rate_limit(2, 10), false, 1);
    let other = applied(rate_limit(3, 10), true, 1);

    assert_eq!(
        vec![Some(hidden.rate_limit.clone())],
        map(&[&exposed, &hidden, &other], &[argument()]).unwrap()
    );
}

#[test]
fn testResolvesByRemainingCallsRatherThanRemainingTokens() {
    let cheap = applied(rate_limit(20, 100), false, 1);
    let expensive = applied(rate_limit(90, 100), false, 10);

    assert_eq!(
        vec![Some(expensive.rate_limit.clone())],
        map(&[&cheap, &expensive], &[argument()]).unwrap()
    );
}

#[test]
fn testResolvesARateLimitWithoutResetTime() {
    let unlimited = applied(rate_limit(i64::MAX, i64::MAX), true, 1);

    assert_eq!(
        vec![Some(unlimited.rate_limit.clone())],
        map(&[&unlimited], &[argument()]).unwrap()
    );
    assert!(unlimited.rate_limit.get_reset_at().is_none());
}

#[test]
fn testMissingRateLimitUsesTheDefaultValueOrNull() {
    let default = rate_limit(1, 1);

    assert_eq!(
        vec![None, Some(default.clone())],
        map(
            &[],
            &[
                metadata("nullable", None, true, "n/a"),
                metadata(
                    "withDefault",
                    Some(RateLimitObject::value(default)),
                    false,
                    "n/a"
                ),
            ]
        )
        .unwrap()
    );
}

#[test]
fn testUnrelatedRequestAttributeIsIgnored() {
    let resolver = RateLimitValueResolver::new();
    let request = create("/", "GET", None);
    set_attribute(
        &request,
        RATE_LIMIT_ATTRIBUTE,
        Value::string("a route default"),
    );

    let placeholders = resolver.resolve(&request, &argument()).unwrap();
    let event = event(placeholders, &request);
    resolver.on_kernel_controller_arguments(&event).unwrap();

    let arguments = event.get_arguments();
    assert_eq!(1, arguments.len());
    assert!(arguments[0].is_null());
}

#[test]
fn testMissingRateLimitThrowsForANonNullableArgument() {
    let e = map(
        &[],
        &[metadata("required", None, false, "Controller::action")],
    )
    .unwrap_err();

    assert!(instance_of(&*e, "LogicException"));
    assert_eq!(
        "Cannot resolve the \"$required\" argument of \"Controller::action()\": no \"#[RateLimit]\" attribute applies to the request, either because the controller has none or because their \"$methods\" or \"$if\" options exclude the request. Make the argument nullable if this is expected.",
        message_of(&*e).to_string_lossy()
    );
}

#[test]
fn testArgumentsAreResolvedOncePerRequest() {
    let resolver = RateLimitValueResolver::new();
    let request = create("/", "GET", None);
    set_attribute(
        &request,
        RATE_LIMIT_ATTRIBUTE,
        applied_value(&[&applied(rate_limit(1, 10), true, 1)]),
    );

    let placeholder = resolver.resolve(&request, &argument()).unwrap().remove(0);
    let first = event(vec![placeholder.clone()], &request);
    resolver.on_kernel_controller_arguments(&first).unwrap();
    assert!(RateLimitObject::of(&first.get_arguments()[0]).is_some());

    let second = event(vec![placeholder.clone()], &request);
    resolver.on_kernel_controller_arguments(&second).unwrap();
    assert!(placeholder.identical(&second.get_arguments()[0]));
}

/// `createKernel($onArguments)`.
fn create_kernel(on_arguments: Option<Listener>) -> Arc<HttpKernel> {
    let factory = |name: &str, limit: i64| {
        let config = php_array! {
            "id" => name,
            "policy" => "fixed_window",
            "limit" => limit,
            "interval" => "1 minute",
        };
        let factory = RateLimiterFactory::new(&config, Arc::new(InMemoryStorage::new())).unwrap();
        (
            name.to_owned(),
            Arc::new(factory) as Arc<dyn RateLimiterFactoryInterface>,
        )
    };
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_subscriber(Arc::new(ControllerAttributesListener::new(
            [KernelEvents::CONTROLLER, KernelEvents::CONTROLLER_ARGUMENTS]
                .map(|event| (event.to_owned(), vec![RateLimitAttribute::CLASS.to_owned()]))
                .to_vec(),
        )))
        .unwrap();
    dispatcher
        .add_subscriber(Arc::new(RateLimitAttributeListener::new(
            Arc::new(RateLimiters(vec![factory("api", 5), factory("other", 2)])),
            None,
        )))
        .unwrap();
    let resolver = Arc::new(RateLimitValueResolver::new());
    dispatcher.add_subscriber(resolver.clone()).unwrap();
    if let Some(on_arguments) = on_arguments {
        dispatcher
            .add_listener(KernelEvents::CONTROLLER_ARGUMENTS, on_arguments, 0)
            .unwrap();
    }

    let mut resolvers: Vec<
        Arc<dyn php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface>,
    > = vec![resolver];
    resolvers.extend(ArgumentResolver::get_default_argument_value_resolvers());
    make_http_kernel(dispatcher, None, resolvers)
}

fn attribute(limiter: &str, key: Option<Value>, tokens: i64) -> RateLimitAttribute {
    RateLimitAttribute::new(limiter, key, tokens, &[]).unwrap()
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the attribute takes an optional key"
)]
fn shared() -> Option<Value> {
    Some(Value::string("shared"))
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the attribute takes an optional key"
)]
fn id_key() -> Option<Value> {
    Some(Expression::object("args[\"id\"]"))
}

/// A method of `RateLimitedController`: `(string $id, RateLimit
/// $rateLimit)` with these attributes.
fn method(
    name: &str,
    attributes: impl IntoIterator<Item = RateLimitAttribute>,
    parameter: Parameter,
    f: impl Fn(Option<&RateLimit>) -> Result<ResponseHandle, Throwable> + Send + Sync + 'static,
) -> Controller {
    responding(move |arguments| f(RateLimitObject::of(&arguments[1])))
        .with_name(format!("{CONTROLLER}::{name}"))
        .with_parameters([Parameter::new("id").typed("string"), parameter])
        .with_attributes(attributes.into_iter().map(RateLimitAttribute::object))
}

fn parameter() -> Parameter {
    Parameter::new("rateLimit").typed(RATE_LIMIT)
}

/// `new Response((string) $rateLimit->getRemainingTokens())`.
#[expect(clippy::unnecessary_wraps, reason = "a controller can throw")]
fn remaining(rate_limit: Option<&RateLimit>) -> Result<ResponseHandle, Throwable> {
    Ok(response(
        rate_limit.unwrap().get_remaining_tokens().to_string(),
    ))
}

fn logic_exception(message: &str) -> Throwable {
    PhpException::new(PhpClass::LogicException, message).throwable()
}

fn handle(kernel: &HttpKernel, controller: Controller) -> Result<String, Throwable> {
    let request = request_to("/", controller);
    set_attribute(&request, "id", Value::string("shared"));
    kernel
        .handle(&request, MAIN_REQUEST, true)
        .map(|response| content(&response).unwrap())
}

/// Only for a request whose `id` is `skip`.
fn skipped() -> RateLimitAttribute {
    attribute("api", None, 1).when(Expression::object("args[\"id\"] == \"skip\""))
}

/// `single()` has no `$id` upstream; this one ignores it.
#[test]
fn testKernelResolvesTheRateLimitArgument() {
    let kernel = create_kernel(None);
    let single = || {
        method(
            "single",
            [attribute("api", shared(), 1).expose_headers(true)],
            parameter(),
            remaining,
        )
    };

    assert_eq!("4", handle(&kernel, single()).unwrap());
    assert_eq!("3", handle(&kernel, single()).unwrap());
}

#[test]
fn testKernelResolvesTheRateLimitArgumentOnceTheAttributesThatReadTheArgumentsAreApplied() {
    let kernel = create_kernel(Some(Listener::closure(|event, _, _| {
        let event = event.downcast_ref::<ControllerArgumentsEvent>().unwrap();
        let arguments = event.get_named_arguments();
        let rate_limit = arguments.get(&"rateLimit".into()).unwrap();
        assert_eq!(
            "Symfony\\Component\\HttpKernel\\ControllerMetadata\\ArgumentMetadata",
            rate_limit.debug_type()
        );
        Ok(())
    })));
    let several = method(
        "several",
        [
            attribute("api", shared(), 1),
            attribute("other", id_key(), 1),
        ],
        parameter(),
        remaining,
    );

    assert_eq!("1", handle(&kernel, several).unwrap());
}

#[test]
fn testSkippedAttributesAreIgnored() {
    let skipped = method(
        "skipped",
        [
            attribute("api", shared(), 1),
            RateLimitAttribute::new("other", id_key(), 1, &["POST"]).unwrap(),
            attribute("other", id_key(), 1).when(Value::Bool(false)),
        ],
        parameter(),
        remaining,
    );

    assert_eq!("4", handle(&create_kernel(None), skipped).unwrap());
}

#[test]
fn testNullableArgumentIsNullWhenNoAttributeApplies() {
    let optional = method(
        "optional",
        [skipped()],
        parameter().nullable(),
        |rate_limit| {
            Ok(response(if rate_limit.is_some() {
                "applied"
            } else {
                "none"
            }))
        },
    );

    assert_eq!("none", handle(&create_kernel(None), optional).unwrap());
}

#[test]
fn testArgumentGetsItsDefaultValueWhenNoAttributeApplies() {
    let with_default = method(
        "withDefault",
        [skipped()],
        parameter().with_default(RateLimitObject::value(rate_limit(7, 10))),
        remaining,
    );

    assert_eq!("7", handle(&create_kernel(None), with_default).unwrap());
}

#[test]
fn testArgumentThrowsWhenNoAttributeApplies() {
    let required = method("required", [skipped()], parameter(), |_| {
        Err(logic_exception("The required rate limit was not applied."))
    });

    let e = handle(&create_kernel(None), required).unwrap_err();

    assert!(instance_of(&*e, "LogicException"));
    let message = message_of(&*e).to_string_lossy().into_owned();
    assert!(
        message.contains(&format!(
            "Cannot resolve the \"$rateLimit\" argument of \"{CONTROLLER}::required()\": no \"#[RateLimit]\" attribute applies to the request"
        )),
        "{message}"
    );
}

#[test]
fn testRejectedRequestNeverCallsTheController() {
    let rejected = method(
        "rejected",
        [attribute("api", shared(), 5), attribute("api", id_key(), 1)],
        parameter(),
        |_| {
            Err(logic_exception(
                "The rejected controller must not be called.",
            ))
        },
    );

    let e = handle(&create_kernel(None), rejected).unwrap_err();

    assert!(instance_of(
        &*e,
        "Symfony\\Component\\HttpKernel\\Exception\\TooManyRequestsHttpException"
    ));
}
