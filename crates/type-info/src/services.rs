//! The run-time services of `FrameworkBundle`'s `type_info.php` for a
//! container's class registry (feature `dependency-injection`): the type
//! context factory and the type resolvers as PHP values
//! ([`TypeInfoObject`]), and their constructors.
//!
//! `TypeResolver` gets its resolvers from a service locator: it reads the
//! keys `FrameworkBundle` gives it (`string`, `ReflectionType`,
//! `ReflectionParameter`, `ReflectionProperty`,
//! `ReflectionFunctionAbstract`) at its first `resolve()`, as a container
//! cannot resolve a locator while it creates a service.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::service_locator::ServiceLocator;

use crate::reflection::Subject;
use crate::ty::by_name::to_thrown;
use crate::type_context::TypeContext;
use crate::type_context_factory::TypeContextFactory;
use crate::type_resolver::{
    PhpDocAwareReflectionTypeResolver, REFLECTION_FUNCTION_ABSTRACT, REFLECTION_PARAMETER,
    REFLECTION_PROPERTY, REFLECTION_TYPE, ReflectionParameterTypeResolver,
    ReflectionPropertyTypeResolver, ReflectionReturnTypeResolver, ReflectionTypeResolver, STRING,
    StringTypeResolver, TypeResolver, TypeResolverInterface,
};
use crate::{Exception, Type, TypeValue};

/// `TypeContextFactory::class`.
pub const TYPE_CONTEXT_FACTORY: &str =
    "Symfony\\Component\\TypeInfo\\TypeContext\\TypeContextFactory";
/// `TypeResolver::class`.
pub const TYPE_RESOLVER: &str = "Symfony\\Component\\TypeInfo\\TypeResolver\\TypeResolver";
/// `TypeResolverInterface::class`.
pub const TYPE_RESOLVER_INTERFACE: &str =
    "Symfony\\Component\\TypeInfo\\TypeResolver\\TypeResolverInterface";
/// `ReflectionTypeResolver::class`.
pub const REFLECTION_TYPE_RESOLVER: &str =
    "Symfony\\Component\\TypeInfo\\TypeResolver\\ReflectionTypeResolver";
/// `ReflectionParameterTypeResolver::class`.
pub const REFLECTION_PARAMETER_TYPE_RESOLVER: &str =
    "Symfony\\Component\\TypeInfo\\TypeResolver\\ReflectionParameterTypeResolver";
/// `ReflectionPropertyTypeResolver::class`.
pub const REFLECTION_PROPERTY_TYPE_RESOLVER: &str =
    "Symfony\\Component\\TypeInfo\\TypeResolver\\ReflectionPropertyTypeResolver";
/// `ReflectionReturnTypeResolver::class`.
pub const REFLECTION_RETURN_TYPE_RESOLVER: &str =
    "Symfony\\Component\\TypeInfo\\TypeResolver\\ReflectionReturnTypeResolver";
/// `StringTypeResolver::class`.
pub const STRING_TYPE_RESOLVER: &str =
    "Symfony\\Component\\TypeInfo\\TypeResolver\\StringTypeResolver";
/// `PhpDocAwareReflectionTypeResolver::class`.
pub const PHP_DOC_AWARE_REFLECTION_TYPE_RESOLVER: &str =
    "Symfony\\Component\\TypeInfo\\TypeResolver\\PhpDocAwareReflectionTypeResolver";

/// What a [`TypeInfoObject`] holds.
#[derive(Clone)]
pub enum Service {
    /// A `TypeContextFactory`.
    TypeContextFactory(Arc<TypeContextFactory>),
    /// A `ReflectionTypeResolver`.
    ReflectionType(Arc<ReflectionTypeResolver>),
    /// A `StringTypeResolver`.
    String(Arc<StringTypeResolver>),
    /// Any other type resolver.
    Resolver(Arc<dyn TypeResolverInterface>),
}

/// A type-info service as a PHP value: its class and the Rust service.
#[derive(Clone)]
pub struct TypeInfoObject {
    class: &'static str,
    service: Service,
}

impl fmt::Debug for TypeInfoObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TypeInfoObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl TypeInfoObject {
    /// The service `service` of the class `class` as a value.
    pub fn value(class: &'static str, service: Service) -> Value {
        Value::new_object(Self { class, service })
    }

    /// The service a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Service> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(object.service.clone())
    }
}

impl PhpObject for TypeInfoObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class)
            || (!matches!(self.service, Service::TypeContextFactory(_))
                && class.eq_ignore_ascii_case(TYPE_RESOLVER_INTERFACE))
    }

    fn methods(&self) -> Vec<String> {
        let method = match self.service {
            Service::TypeContextFactory(_) => "createFromClassName",
            _ => "resolve",
        };
        vec![method.to_owned()]
    }

    /// `createFromClassName()` of the factory, and `resolve()` of a
    /// resolver for a text.
    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let text = |index: usize| {
            let text = arguments.get(index).filter(|given| !given.is_null())?;
            let text = text.to_php_string()?;
            Some(text.to_string_lossy().into_owned())
        };
        if let Service::TypeContextFactory(factory) = &self.service {
            if !name.eq_ignore_ascii_case("createFromClassName") {
                return None;
            }
            let class = text(0).unwrap_or_default();
            let context = factory.create_from_class_name(&class, text(1).as_deref());
            return Some(
                context
                    .map(|context| Value::new_object(TypeContextObject(context)))
                    .map_err(|error| to_thrown(&error)),
            );
        }
        if !name.eq_ignore_ascii_case("resolve") {
            return None;
        }
        let resolver: Arc<dyn TypeResolverInterface> = match &self.service {
            Service::TypeContextFactory(_) => return None,
            Service::ReflectionType(resolver) => Arc::<ReflectionTypeResolver>::clone(resolver),
            Service::String(resolver) => Arc::<StringTypeResolver>::clone(resolver),
            Service::Resolver(resolver) => Arc::clone(resolver),
        };
        let given = arguments.first().unwrap_or(&Value::Null);
        let subject = text(0);
        let subject = subject
            .as_deref()
            .map_or(Subject::Value(given), Subject::String);
        let context = arguments.get(1).and_then(Value::as_object);
        let context = context.and_then(|context| context.downcast_ref::<TypeContextObject>());
        Some(
            resolver
                .resolve(&subject, context.map(|context| &*context.0))
                .map(|ty| TypeValue(ty).value())
                .map_err(|error| to_thrown(&error)),
        )
    }
}

/// A `TypeContext` as a PHP object, to give to a resolver.
#[derive(Debug)]
struct TypeContextObject(Arc<TypeContext>);

impl PhpObject for TypeContextObject {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\TypeInfo\\TypeContext\\TypeContext"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The type resolver a value holds: any type-info resolver service.
#[must_use]
pub fn resolver_of(value: &Value) -> Option<Arc<dyn TypeResolverInterface>> {
    match TypeInfoObject::of(value)? {
        Service::TypeContextFactory(_) => None,
        Service::ReflectionType(resolver) => Some(resolver),
        Service::String(resolver) => Some(resolver),
        Service::Resolver(resolver) => Some(resolver),
    }
}

fn argument(arguments: &PhpArray, i: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(i))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// `TypeError` of a constructor argument.
fn type_error(class: &str, position: i64, name: &str, type_name: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{position} (${name}) must be of type {type_name}, {} given",
            given.debug_type()
        ),
    )
}

/// The `TypeContextFactory` argument `i` (`$typeContextFactory`).
fn context_factory(arguments: &PhpArray, class: &str, i: i64) -> Result<Arc<TypeContextFactory>> {
    let value = argument(arguments, i, "typeContextFactory");
    match TypeInfoObject::of(&value) {
        Some(Service::TypeContextFactory(factory)) => Ok(factory),
        _ => Err(type_error(
            class,
            i + 1,
            "typeContextFactory",
            TYPE_CONTEXT_FACTORY,
            &value,
        )),
    }
}

/// The `ReflectionTypeResolver` argument 0 (`$reflectionTypeResolver`).
fn reflection_type(arguments: &PhpArray, class: &str) -> Result<Arc<ReflectionTypeResolver>> {
    let value = argument(arguments, 0, "reflectionTypeResolver");
    match TypeInfoObject::of(&value) {
        Some(Service::ReflectionType(resolver)) => Ok(resolver),
        _ => Err(type_error(
            class,
            1,
            "reflectionTypeResolver",
            REFLECTION_TYPE_RESOLVER,
            &value,
        )),
    }
}

/// A resolver argument (`TypeResolverInterface`).
fn resolver(
    arguments: &PhpArray,
    class: &str,
    i: i64,
    name: &str,
) -> Result<Arc<dyn TypeResolverInterface>> {
    let value = argument(arguments, i, name);
    resolver_of(&value)
        .ok_or_else(|| type_error(class, i + 1, name, TYPE_RESOLVER_INTERFACE, &value))
}

/// An `array<string, string>` of type aliases.
fn aliases(value: &Value) -> Vec<(String, String)> {
    let Value::Array(array) = value else {
        return Vec::new();
    };
    array
        .iter()
        .map(|(key, value)| {
            (
                String::from_utf8_lossy(&key.bytes()).into_owned(),
                value
                    .to_php_string()
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
            )
        })
        .collect()
}

/// `new TypeContextFactory($stringTypeResolver, $extraTypeAliases)`.
fn new_type_context_factory(arguments: &PhpArray) -> Result<Value> {
    let string = argument(arguments, 0, "stringTypeResolver");
    let extra = aliases(&argument(arguments, 1, "extraTypeAliases"));
    let factory = match TypeInfoObject::of(&string) {
        Some(Service::String(resolver)) => {
            TypeContextFactory::with_string_type_resolver(resolver, extra)
        }
        _ if matches!(string, Value::Null) => TypeContextFactory::new(),
        _ => {
            return Err(type_error(
                TYPE_CONTEXT_FACTORY,
                1,
                "stringTypeResolver",
                &format!("?{STRING_TYPE_RESOLVER}"),
                &string,
            ));
        }
    };
    Ok(TypeInfoObject::value(
        TYPE_CONTEXT_FACTORY,
        Service::TypeContextFactory(Arc::new(factory)),
    ))
}

/// `TypeResolver` over a service locator: the resolvers of the locator's
/// keys, read at the first `resolve()` (a container cannot resolve a
/// locator while it creates a service).
struct LocatorTypeResolver {
    /// The `ServiceLocator` value.
    locator: Value,
    resolver: OnceLock<std::result::Result<TypeResolver, Thrown>>,
}

impl LocatorTypeResolver {
    /// The resolvers of the locator's keys.
    fn resolvers(&self) -> Result<TypeResolver> {
        let Some(locator) = self
            .locator
            .as_object()
            .and_then(|object| object.downcast_ref::<ServiceLocator>())
        else {
            return Err(type_error(
                TYPE_RESOLVER,
                1,
                "resolvers",
                "Psr\\Container\\ContainerInterface",
                &self.locator,
            ));
        };
        let mut resolvers = Vec::new();
        for key in [
            STRING,
            REFLECTION_TYPE,
            REFLECTION_PARAMETER,
            REFLECTION_PROPERTY,
            REFLECTION_FUNCTION_ABSTRACT,
        ] {
            if locator.has(key) {
                let value = locator.get(key)?;
                let resolver = resolver_of(&value).ok_or_else(|| {
                    type_error(
                        TYPE_RESOLVER,
                        1,
                        "resolvers",
                        TYPE_RESOLVER_INTERFACE,
                        &value,
                    )
                })?;
                resolvers.push((key.to_owned(), resolver));
            }
        }
        Ok(TypeResolver::new(resolvers))
    }
}

impl TypeResolverInterface for LocatorTypeResolver {
    fn resolve(
        &self,
        subject: &Subject<'_>,
        type_context: Option<&TypeContext>,
    ) -> std::result::Result<Type, Exception> {
        let resolver = self.resolver.get_or_init(|| {
            self.resolvers()
                .map_err(|e| Thrown::new(e.class(), e.message(), e.code()))
        });
        match resolver {
            Ok(resolver) => resolver.resolve(subject, type_context),
            // What the locator threw.
            Err(thrown) => Err(Exception::Thrown(thrown.clone())),
        }
    }
}

/// `new TypeResolver($resolvers)`.
fn new_type_resolver(arguments: &PhpArray) -> Result<Value> {
    let locator = argument(arguments, 0, "resolvers");
    if locator
        .as_object()
        .is_none_or(|object| object.downcast_ref::<ServiceLocator>().is_none())
    {
        return Err(type_error(
            TYPE_RESOLVER,
            1,
            "resolvers",
            "Psr\\Container\\ContainerInterface",
            &locator,
        ));
    }
    Ok(TypeInfoObject::value(
        TYPE_RESOLVER,
        Service::Resolver(Arc::new(LocatorTypeResolver {
            locator,
            resolver: OnceLock::new(),
        })),
    ))
}

/// `new ReflectionTypeResolver($typeContextFactory)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a class registry constructor returns a Result"
)]
fn new_reflection_type_resolver(_: &PhpArray) -> Result<Value> {
    Ok(TypeInfoObject::value(
        REFLECTION_TYPE_RESOLVER,
        Service::ReflectionType(Arc::new(ReflectionTypeResolver)),
    ))
}

/// `new ReflectionParameterTypeResolver($reflectionTypeResolver,
/// $typeContextFactory)`.
fn new_reflection_parameter_type_resolver(arguments: &PhpArray) -> Result<Value> {
    let class = REFLECTION_PARAMETER_TYPE_RESOLVER;
    let resolver = ReflectionParameterTypeResolver::new(
        reflection_type(arguments, class)?,
        context_factory(arguments, class, 1)?,
    );
    Ok(TypeInfoObject::value(
        class,
        Service::Resolver(Arc::new(resolver)),
    ))
}

/// `new ReflectionPropertyTypeResolver($reflectionTypeResolver,
/// $typeContextFactory)`.
fn new_reflection_property_type_resolver(arguments: &PhpArray) -> Result<Value> {
    let class = REFLECTION_PROPERTY_TYPE_RESOLVER;
    let resolver = ReflectionPropertyTypeResolver::new(
        reflection_type(arguments, class)?,
        context_factory(arguments, class, 1)?,
    );
    Ok(TypeInfoObject::value(
        class,
        Service::Resolver(Arc::new(resolver)),
    ))
}

/// `new ReflectionReturnTypeResolver($reflectionTypeResolver,
/// $typeContextFactory)`.
fn new_reflection_return_type_resolver(arguments: &PhpArray) -> Result<Value> {
    let class = REFLECTION_RETURN_TYPE_RESOLVER;
    let resolver = ReflectionReturnTypeResolver::new(
        reflection_type(arguments, class)?,
        context_factory(arguments, class, 1)?,
    );
    Ok(TypeInfoObject::value(
        class,
        Service::Resolver(Arc::new(resolver)),
    ))
}

/// `new StringTypeResolver($lexer, $parser, $extraTypeAliases)`: the
/// lexer and the parser are always the default ones.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a class registry constructor returns a Result"
)]
fn new_string_type_resolver(arguments: &PhpArray) -> Result<Value> {
    let extra = aliases(&argument(arguments, 2, "extraTypeAliases"));
    Ok(TypeInfoObject::value(
        STRING_TYPE_RESOLVER,
        Service::String(Arc::new(StringTypeResolver::new(extra))),
    ))
}

/// `new PhpDocAwareReflectionTypeResolver($reflectionTypeResolver,
/// $stringTypeResolver, $typeContextFactory)`.
fn new_php_doc_aware_reflection_type_resolver(arguments: &PhpArray) -> Result<Value> {
    let class = PHP_DOC_AWARE_REFLECTION_TYPE_RESOLVER;
    let resolver = PhpDocAwareReflectionTypeResolver::new(
        resolver(arguments, class, 0, "reflectionTypeResolver")?,
        resolver(arguments, class, 1, "stringTypeResolver")?,
        context_factory(arguments, class, 2)?,
    );
    Ok(TypeInfoObject::value(
        class,
        Service::Resolver(Arc::new(resolver)),
    ))
}

/// Adds the constructor of `class` to `registry`.
fn add(registry: &mut ClassRegistry, class: &str, constructor: fn(&PhpArray) -> Result<Value>) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Adds the constructors of the type-info services to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, TYPE_CONTEXT_FACTORY, new_type_context_factory);
    add(registry, TYPE_RESOLVER, new_type_resolver);
    add(
        registry,
        REFLECTION_TYPE_RESOLVER,
        new_reflection_type_resolver,
    );
    add(
        registry,
        REFLECTION_PARAMETER_TYPE_RESOLVER,
        new_reflection_parameter_type_resolver,
    );
    add(
        registry,
        REFLECTION_PROPERTY_TYPE_RESOLVER,
        new_reflection_property_type_resolver,
    );
    add(
        registry,
        REFLECTION_RETURN_TYPE_RESOLVER,
        new_reflection_return_type_resolver,
    );
    add(registry, STRING_TYPE_RESOLVER, new_string_type_resolver);
    add(
        registry,
        PHP_DOC_AWARE_REFLECTION_TYPE_RESOLVER,
        new_php_doc_aware_reflection_type_resolver,
    );
}
