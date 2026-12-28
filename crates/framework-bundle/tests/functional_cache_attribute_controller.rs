//! The classes `FrameworkBundle`'s functional `CacheAttributeListenerTest`
//! declares: `TestEntityValueResolver` (a container constructor), `Post`
//! (a PHP object with `getId()` and `getEtag()`) and
//! `WithAttributesController` and `WithCacheAttributeFirstController`
//! (their container constructors, and their `__invoke()` as the program a kernel's controller resolver finds,
//! `symfony_http_kernel::program`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/CacheAttributeListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as DiRegistry};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::argument_resolver::ValueResolverInterface;
use symfony_http_kernel::cache_attribute::Cache;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_metadata::ArgumentMetadata;
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;
use symfony_http_kernel::services::ValueResolverObject;
use symfony_security_http::attribute::is_granted::IsGranted;

/// `TestEntityValueResolver::class`.
pub const TEST_ENTITY_VALUE_RESOLVER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\TestEntityValueResolver";

/// `Post::class`.
pub const POST: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Post";

/// `WithAttributesController::class`.
pub const WITH_ATTRIBUTES_CONTROLLER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\WithAttributesController";

/// `WithCacheAttributeFirstController::class`.
pub const WITH_CACHE_ATTRIBUTE_FIRST_CONTROLLER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\WithCacheAttributeFirstController";

/// `class Post`.
#[derive(Debug)]
struct Post;

impl PhpObject for Post {
    fn class(&self) -> &'static str {
        POST
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["getId".to_owned(), "getEtag".to_owned()]
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            // `getId(): int`.
            "getid" => Some(Ok(Value::Int(1))),
            // `getEtag(): string`.
            "getetag" => Some(Ok(Value::from("12345"))),
            _ => None,
        }
    }
}

/// `class TestEntityValueResolver implements ValueResolverInterface`.
struct TestEntityValueResolver;

impl ValueResolverInterface for TestEntityValueResolver {
    fn class(&self) -> &'static str {
        TEST_ENTITY_VALUE_RESOLVER
    }

    /// `Post::class === $argument->getType() ? [new Post()] : []`.
    fn resolve(
        &self,
        _: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        Ok(if argument.get_type() == Some(POST) {
            vec![Value::new_object(Post)]
        } else {
            Vec::new()
        })
    }
}

/// Declares the container constructors of `TestEntityValueResolver` and
/// of the controllers.
pub fn register_services(registry: &mut DiRegistry) {
    registry.add_implementation(
        ClassMetadata::class(TEST_ENTITY_VALUE_RESOLVER)
            .with_constructor(|_| Ok(ValueResolverObject::value(TestEntityValueResolver))),
    );
    registry.add_implementation(
        ClassMetadata::class(WITH_ATTRIBUTES_CONTROLLER)
            .with_constructor(|_| Ok(ServiceObject::new(WITH_ATTRIBUTES_CONTROLLER).into_value())),
    );
    registry.add_implementation(
        ClassMetadata::class(WITH_CACHE_ATTRIBUTE_FIRST_CONTROLLER).with_constructor(|_| {
            Ok(ServiceObject::new(WITH_CACHE_ATTRIBUTE_FIRST_CONTROLLER).into_value())
        }),
    );
}

/// `__invoke(Post $post): Response`: `new Response('Hi there!')`.
fn invoke(_: &Value, _: &[Value]) -> Result<ControllerResult, Throwable> {
    let response = Response::new(Some("Hi there!"), 200, ResponseHeaderBag::empty())
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// A controller class whose `__invoke()` has `attributes`, in order.
fn controller(class: &str, attributes: [Value; 2]) -> Class {
    let name = format!("{class}::__invoke");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name)
    .with_parameters([Parameter::new("post").typed(POST)])
    .with_attributes(attributes);
    Class::new(class).with_method(Method::new("__invoke", unbound).with_this(invoke))
}

/// The program of `WithAttributesController`, whose `__invoke()` has
/// `#[IsGranted('ROLE_USER')]` and `#[Cache(etag: 'post.getEtag()')]`,
/// and `WithCacheAttributeFirstController`, which has them the other way
/// round. The attribute objects belong to this program, so a test that
/// declares it gets its own (PHP makes them for each request).
pub fn with_attributes_controller_program() -> Program {
    let is_granted = || IsGranted::new("ROLE_USER").object();
    let cache = || {
        Cache {
            etag: Some("post.getEtag()".into()),
            ..Cache::default()
        }
        .value()
    };
    let mut classes = ClassRegistry::new();
    for class in [
        controller(WITH_ATTRIBUTES_CONTROLLER, [is_granted(), cache()]),
        controller(
            WITH_CACHE_ATTRIBUTE_FIRST_CONTROLLER,
            [cache(), is_granted()],
        ),
    ] {
        if let Err(error) = classes.declare_class(class) {
            panic!("the controllers: {error:?}");
        }
    }
    Program::new(classes, Registry::default())
}
