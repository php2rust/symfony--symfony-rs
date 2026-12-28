//! Port of Symfony\Bundle\SecurityBundle\Tests\Functional\IsGrantedTest.php.
//!
//! Each test's steps are also compared with PHP's
//! (`data/functional/IsGrantedTest.json`). The classes that the test file
//! declares are here: `IsGrantedPost` in the class table,
//! `IsGrantedPostController` as the program the kernel's controller
//! resolver finds, `IsGrantedPostVoter` and
//! `IsGrantedDecoratingValueResolver` as services.
//!
//! Upstream: symfony/security-bundle Tests/Functional/IsGrantedTest.php

use std::fmt;
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyStore, Visibility,
};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_security_bundle::services::object::ServiceObject;
use rstest::rstest;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as Classes};
use symfony_dependency_injection::exception::Error as DiError;
use symfony_dependency_injection::service_object::initialize_lazy_object;
use symfony_event_dispatcher::dependency_injection::{CallableObject, callable_of};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription,
};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::argument_resolver::ValueResolverInterface;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_arguments_event_object;
use symfony_http_kernel::controller_metadata::ArgumentMetadata;
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::map_payload_attribute::MapRequestPayload;
use symfony_http_kernel::program::{self, Program};
use symfony_http_kernel::request_payload_value_resolver::RequestPayloadValueResolver;
use symfony_http_kernel::services::SubscribingValueResolver;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authorization::voter::voter::{self, Voter};
use symfony_security_core::authorization::voter::{Vote, VoterInterface};
use symfony_security_core::exception::Error as SecurityError;
use symfony_security_http::attribute::IsGranted;
use symfony_type_info::class_table::{self, ClassKind, ClassSource};

use super::app::with_test_case;
use super::form_login_bundle::response;
use super::scenario::{Outcome, Step, assert_recorded, run};
use super::steps::{status_of, with};

const CLASS: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\IsGrantedTest";

/// `IsGrantedPost::class`.
const POST: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\IsGrantedPost";

/// `IsGrantedPostController::class`.
const POST_CONTROLLER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\IsGrantedPostController";

/// `IsGrantedPostVoter::class`.
const POST_VOTER: &str = "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\IsGrantedPostVoter";

/// `IsGrantedDecoratingValueResolver::class`.
const DECORATING_VALUE_RESOLVER: &str =
    "Symfony\\Bundle\\SecurityBundle\\Tests\\Functional\\IsGrantedDecoratingValueResolver";

/// `class IsGrantedPost { public function __construct(public string
/// $title) {} }`.
struct IsGrantedPost {
    info: Arc<ClassInfo>,
    store: PropertyStore,
}

impl fmt::Debug for IsGrantedPost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("IsGrantedPost")
            .field(&self.store.to_array())
            .finish()
    }
}

impl PhpObject for IsGrantedPost {
    fn class(&self) -> &str {
        POST
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn methods(&self) -> Vec<String> {
        vec!["__construct".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("__construct") {
            return None;
        }
        self.store
            .set("title", arguments.first().cloned().unwrap_or_default());
        Some(Ok(Value::Null))
    }
}

/// `$post->title`.
fn title(post: &Value) -> Value {
    post.as_object()
        .and_then(|o| o.property_store())
        .and_then(|store| store.get("title"))
        .unwrap_or_default()
}

/// Declares `IsGrantedPost`.
fn declare_post() {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        let mut property = PropertyInfo::new("title")
            .visibility(Visibility::Public)
            .typed("string");
        POST.clone_into(&mut property.class);
        let info = ClassInfo::new(POST).property(property).method(
            MethodInfo::new("__construct").parameter(ParameterInfo::new("title").typed("string")),
        );
        let source = ClassSource {
            promoted_properties: vec!["title".to_owned()],
            ..ClassSource::default()
        };
        class_table::declare_with_source(info.clone(), ClassKind::Class, source);
        let info = Arc::new(info);
        symfony_serializer::php::register_class(
            POST,
            Arc::new(move || {
                Arc::new(IsGrantedPost {
                    info: Arc::clone(&info),
                    store: PropertyStore::new(&info),
                }) as Object
            }),
        );
    });
}

/// The method `name` of `IsGrantedPostController`.
fn method(
    name: &str,
    parameters: Vec<Parameter>,
    attributes: Vec<Value>,
    function: fn(&[Value]) -> Result<ControllerResult, Throwable>,
) -> Method {
    let full_name = format!("{POST_CONTROLLER}::{name}");
    let message = format!("Non-static method {full_name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&full_name)
    .with_parameters(parameters)
    .with_attributes(attributes);
    Method::new(name, unbound).with_this(move |_, arguments| function(arguments))
}

/// `new Response($post->title)`.
fn show(arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    response(&arguments.first().map_or_default(title), 200)
}

/// The program `IsGrantedPostController` is.
fn program() -> Program {
    let post = || {
        vec![
            Parameter::new("post")
                .typed(POST)
                .with_attributes([MapRequestPayload::default().object()]),
        ]
    };
    // `#[IsGranted('POST_CREATE', 'post', statusCode: 403)]`
    let create = || {
        IsGranted::new("POST_CREATE")
            .with_subject("post")
            .with_status_code(403)
            .object()
    };
    // `#[IsGranted('POST_CLOSED', statusCode: 403)]`
    let closed = || IsGranted::new("POST_CLOSED").with_status_code(403).object();
    let controller = Class::new(POST_CONTROLLER)
        .with_method(method("create", post(), vec![create()], show))
        .with_method(method("closed", post(), vec![closed(), create()], show))
        .with_method(method(
            "list",
            Vec::new(),
            vec![IsGranted::new("PUBLIC_ACCESS").object()],
            |_| response(&Value::from("posts"), 200),
        ))
        .with_method(method(
            "closedAfterMapping",
            post(),
            vec![create(), closed()],
            show,
        ));
    let mut classes = ClassRegistry::new();
    if let Err(error) = classes.declare_class(controller) {
        panic!("IsGrantedPostController: {error:?}");
    }
    Program::new(classes, Registry::default())
}

/// `class IsGrantedPostVoter extends Voter`.
struct IsGrantedPostVoter;

impl Voter for IsGrantedPostVoter {
    fn supports(&self, attribute: &Value, subject: &Value) -> Result<bool, SecurityError> {
        Ok(*attribute == Value::from("POST_CREATE") && subject.debug_type() == POST)
    }

    fn vote_on_attribute(
        &self,
        _attribute: &Value,
        subject: &Value,
        _token: &TokenRef,
        _vote: Option<&mut Vote>,
    ) -> Result<bool, SecurityError> {
        Ok(title(subject) == Value::from("allowed"))
    }
}

impl VoterInterface for IsGrantedPostVoter {
    fn vote(
        &self,
        token: &TokenRef,
        subject: &Value,
        attributes: &[Value],
        vote: Option<&mut Vote>,
    ) -> Result<i32, SecurityError> {
        voter::vote(self, token, subject, attributes, vote)
    }

    fn name(&self) -> String {
        POST_VOTER.to_owned()
    }
}

/// `class IsGrantedDecoratingValueResolver implements
/// ValueResolverInterface, EventSubscriberInterface`.
struct IsGrantedDecoratingValueResolver(RequestPayloadValueResolver);

impl ValueResolverInterface for IsGrantedDecoratingValueResolver {
    fn class(&self) -> &str {
        DECORATING_VALUE_RESOLVER
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        self.0.resolve(request, argument)
    }
}

impl Callable for IsGrantedDecoratingValueResolver {
    fn class(&self) -> &'static str {
        DECORATING_VALUE_RESOLVER
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        event_name: &str,
        dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        self.0.call(method, event, event_name, dispatcher)
    }
}

impl EventSubscriber for IsGrantedDecoratingValueResolver {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        RequestPayloadValueResolver::get_subscribed_events()
    }
}

/// Declares the constructors of the test file's services.
pub fn register_services(registry: &mut Classes) {
    registry.add_implementation(ClassMetadata::class(POST_VOTER).with_constructor(|_| {
        Ok(ServiceObject::<dyn VoterInterface>::value(
            POST_VOTER,
            &["Symfony\\Component\\Security\\Core\\Authorization\\Voter\\VoterInterface"],
            Arc::new(IsGrantedPostVoter),
        ))
    }));
    // `new IsGrantedDecoratingValueResolver($inner)`.
    registry.add_implementation(
        ClassMetadata::class(DECORATING_VALUE_RESOLVER).with_constructor(|arguments| {
            let inner = arguments
                .values()
                .next()
                .map(initialize_lazy_object)
                .transpose()?
                .as_ref()
                .and_then(callable_of)
                .and_then(|c| c.downcast_ref::<RequestPayloadValueResolver>().cloned())
                .ok_or_else(|| DiError::logic("$inner must be a RequestPayloadValueResolver."))?;
            let resolver = Arc::new(IsGrantedDecoratingValueResolver(inner.clone()));
            let subscriber = SubscribingValueResolver::new(resolver);
            Ok(CallableObject::subscriber(Arc::new(subscriber))
                .with_methods(&["onKernelControllerArguments"], move |_, arguments| {
                    Some(controller_arguments_event_object::listen(
                        &format!("{DECORATING_VALUE_RESOLVER}::onKernelControllerArguments"),
                        arguments,
                        |event| inner.on_kernel_controller_arguments(event),
                    ))
                })
                .into_value())
        }),
    );
}

/// `['CONTENT_TYPE' => 'application/json']`.
fn json() -> PhpArray {
    php_array!["CONTENT_TYPE" => "application/json"]
}

/// A JSON POST request: its status only.
fn post_status(path: &'static str, content: &'static str) -> Step {
    with(move |client| {
        status_of(&super::scenario::request(
            client,
            "POST",
            path,
            symfony_browser_kit::abstract_browser::RequestOptions {
                server: json(),
                content: Some(content.into()),
                ..Default::default()
            },
        ))
    })
}

/// Runs the scenario `name` of the `IsGranted` test case.
fn scenario(name: &str, root_config: &str, steps: Vec<Step>) -> Vec<Outcome> {
    declare_post();
    program::declare(program());
    with_test_case(CLASS, name, |case| {
        let outcomes = run(case, "IsGranted", root_config, steps);
        assert_recorded(CLASS, name, &outcomes);
        outcomes
    })
    .unwrap_or_default()
}

#[rstest]
#[case::config("testVoterReceivesThePayloadMappedFromTheRequest #0", "config.yml")]
#[case::decorated(
    "testVoterReceivesThePayloadMappedFromTheRequest #1",
    "config_decorated.yml"
)]
fn testVoterReceivesThePayloadMappedFromTheRequest(#[case] name: &str, #[case] root_config: &str) {
    let outcomes = scenario(
        name,
        root_config,
        vec![
            Step::Content("POST", "/post", json(), r#"{"title": "allowed"}"#),
            post_status("/post", r#"{"title": "denied"}"#),
        ],
    );
    let [allowed, denied] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(200, allowed.status());
    assert_eq!("allowed", allowed.content());
    assert_eq!(&Outcome::Int(403), denied);
}

#[test]
fn testChecksWorkWithoutTheSerializer() {
    let outcomes = scenario(
        "testChecksWorkWithoutTheSerializer",
        "config_no_serializer.yml",
        vec![Step::Request(
            "GET",
            "/posts",
            PhpArray::new(),
            PhpArray::new(),
        )],
    );
    let Some(response) = outcomes.first() else {
        return;
    };
    assert_eq!(200, response.status());
    assert_eq!("posts", response.content());
}

#[test]
fn testChecksRunInTheOrderTheyAreDeclared() {
    let outcomes = scenario(
        "testChecksRunInTheOrderTheyAreDeclared",
        "config.yml",
        vec![
            post_status("/post/closed", r#"{"title": "#),
            post_status("/post/closed-after-mapping", r#"{"title": "#),
        ],
    );
    let [closed, closed_after_mapping] = outcomes.as_slice() else {
        assert!(outcomes.is_empty(), "{outcomes:?}");
        return;
    };
    assert_eq!(&Outcome::Int(403), closed);
    assert_eq!(&Outcome::Int(400), closed_after_mapping);
}
