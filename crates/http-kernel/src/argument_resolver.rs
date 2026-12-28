//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver.php,
//! with ValueResolverInterface.php and Attribute/ValueResolver.php:
//! responsible for resolving the arguments passed to an action.
//!
//! Each argument is offered to the value resolvers in order; the first
//! that yields a value wins, and a `NearMissValueResolverException` is
//! kept as a reason for the final error. `#[ValueResolver]` attributes
//! pin one named resolver (with the request attribute and default
//! resolvers after it) or disable one, when the resolver was given named
//! resolvers (PHP's service container; [`NamedResolvers`]). A resolver that
//! only selects the source of a value ([`ValueResolverInterface::is_source`])
//! can be pinned with others, and keeps the whole chain.
//!
//! A value resolver's iterable is a `Vec`: PHP's resolvers return arrays
//! (generators are read to the end before the count is checked, as
//! `foreach` does). `get_debug_type($resolver)` and `$resolver::class` are
//! [`ValueResolverInterface::class`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver.php Controller/SourceValueResolverInterface.php Controller/ValueResolverInterface.php Attribute/ValueResolver.php

use std::collections::HashSet;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_http_foundation::request_stack::RequestHandle;

use crate::controller::{ArgumentResolverInterface, Controller, Parameter};
use crate::controller_metadata::{
    ArgumentMetadata, ArgumentMetadataFactory, ArgumentMetadataFactoryInterface,
};
use crate::exception::{PhpClass, PhpException, Throwable, instance_of, message_of};
use crate::value_resolver::{
    DefaultValueResolver, RequestAttributeValueResolver, RequestValueResolver,
    SessionValueResolver, VariadicValueResolver,
};

/// `Symfony\Component\HttpKernel\Attribute\ValueResolver`.
pub const VALUE_RESOLVER_CLASS: &str = "Symfony\\Component\\HttpKernel\\Attribute\\ValueResolver";

const NEAR_MISS: &str = "Symfony\\Component\\HttpKernel\\Exception\\NearMissValueResolverException";

/// `ValueResolverInterface`: responsible for resolving the value of an
/// argument based on its metadata.
pub trait ValueResolverInterface: Send + Sync {
    /// The resolver's class (`$resolver::class`, `get_debug_type()`).
    fn class(&self) -> &str;

    /// `resolve($request, $argument)`: the values to pass, none when the
    /// resolver does not apply.
    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable>;

    /// `resolve($request, $argument)` read the way `foreach` reads a PHP
    /// generator: one value at a time, the resolver's code running
    /// between them. A resolver whose PHP `resolve()` returns an array
    /// gives its values at once (the default); one whose `resolve()` is a
    /// generator yields them as it goes (as
    /// [`crate::traceable_value_resolver::TraceableValueResolver`] does).
    fn resolve_lazily<'a>(
        &'a self,
        request: &'a RequestHandle,
        argument: &'a ArgumentMetadata,
    ) -> Box<dyn Iterator<Item = Result<Value, Throwable>> + 'a> {
        match self.resolve(request, argument) {
            Ok(values) => Box::new(values.into_iter().map(Ok)),
            Err(thrown) => Box::new(std::iter::once(Err(thrown))),
        }
    }

    /// `instanceof SourceValueResolverInterface`: whether the resolver
    /// selects where a value comes from, leaving its type to another one.
    /// When it cannot build the argument's type itself, it stages the raw
    /// value in the request attributes and abstains; the resolvers after it
    /// see the value as if it had come from the route. Pinning it keeps the
    /// whole resolver chain behind it.
    fn is_source(&self) -> bool {
        false
    }

    /// The name of a resolver that stands for one made on first use (the
    /// string key of its iterable): what `$name` is where the resolver
    /// list gives none.
    fn key_name(&self) -> Option<String> {
        None
    }
}

/// `#[ValueResolver($resolver, $disabled)]`: defines which value resolver
/// should be used for a given parameter. `class` is the attribute's own
/// class, `ValueResolver` or a subclass of it (`MapEntity`, ...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueResolver {
    pub class: String,
    /// The class name of the resolver to use.
    pub resolver: String,
    /// Whether this value resolver is disabled.
    pub disabled: bool,
}

impl ValueResolver {
    /// `new ValueResolver($resolver, $disabled)`.
    pub fn new(resolver: impl Into<String>, disabled: bool) -> Self {
        Self {
            class: VALUE_RESOLVER_CLASS.to_owned(),
            resolver: resolver.into(),
            disabled,
        }
    }

    /// As an attribute object.
    pub fn object(self) -> Value {
        Value::Object(Arc::new(self))
    }
}

impl php2rs_compatibility_tools::value::PhpObject for ValueResolver {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("resolver", Value::string(self.resolver.as_str()));
        properties.insert("disabled", Value::Bool(self.disabled));
        properties
    }
}

/// A resolver of the list, with its key: `None` for an int key (the
/// resolver is then disabled by its class), else the name it is disabled
/// by.
pub type Resolvers = Vec<(Option<String>, Arc<dyn ValueResolverInterface>)>;

/// What gives a named resolver when it is asked for: a container's
/// service closure.
pub type ResolverFactory =
    Arc<dyn Fn() -> Result<Arc<dyn ValueResolverInterface>, Throwable> + Send + Sync>;

/// A named resolver, or what gives it.
#[derive(Clone)]
enum NamedResolver {
    Resolver(Arc<dyn ValueResolverInterface>),
    Lazy(ResolverFactory),
}

/// The named resolvers: PHP's `ContainerInterface $namedResolvers`.
#[derive(Clone, Default)]
pub struct NamedResolvers {
    resolvers: Vec<(String, NamedResolver)>,
    /// Whether the container is a `ServiceProviderInterface` (a
    /// `ServiceLocator`), whose names the error lists.
    service_provider: bool,
}

impl NamedResolvers {
    /// A service locator of these resolvers.
    pub fn locator(
        resolvers: impl IntoIterator<Item = (String, Arc<dyn ValueResolverInterface>)>,
    ) -> Self {
        Self {
            resolvers: resolvers
                .into_iter()
                .map(|(n, r)| (n, NamedResolver::Resolver(r)))
                .collect(),
            service_provider: true,
        }
    }

    /// A service locator whose resolvers are made when first asked for,
    /// as a container's `ServiceLocator` of service closures.
    pub fn lazy_locator(factories: impl IntoIterator<Item = (String, ResolverFactory)>) -> Self {
        Self {
            resolvers: factories
                .into_iter()
                .map(|(n, f)| (n, NamedResolver::Lazy(f)))
                .collect(),
            service_provider: true,
        }
    }

    /// A container that does not list its services.
    pub fn container(
        resolvers: impl IntoIterator<Item = (String, Arc<dyn ValueResolverInterface>)>,
    ) -> Self {
        Self {
            resolvers: resolvers
                .into_iter()
                .map(|(n, r)| (n, NamedResolver::Resolver(r)))
                .collect(),
            service_provider: false,
        }
    }

    /// `$this->namedResolvers->has($name) ? ->get($name)`: `None` when it
    /// has none; what making it threw.
    fn get(&self, name: &str) -> Result<Option<Arc<dyn ValueResolverInterface>>, Throwable> {
        match self.resolvers.iter().find(|(n, _)| n == name) {
            None => Ok(None),
            Some((_, NamedResolver::Resolver(r))) => Ok(Some(r.clone())),
            Some((_, NamedResolver::Lazy(f))) => f().map(Some),
        }
    }

    fn names(&self) -> Vec<String> {
        if self.service_provider {
            self.resolvers.iter().map(|(n, _)| n.clone()).collect()
        } else {
            Vec::new()
        }
    }
}

/// `ArgumentResolver`.
#[derive(Clone)]
pub struct ArgumentResolver {
    argument_metadata_factory: Arc<dyn ArgumentMetadataFactoryInterface>,
    argument_value_resolvers: Resolvers,
    named_resolvers: Option<NamedResolvers>,
}

impl Default for ArgumentResolver {
    /// `new ArgumentResolver()`.
    fn default() -> Self {
        Self::new(None, Vec::new(), None)
    }
}

impl ArgumentResolver {
    /// `new ArgumentResolver($argumentMetadataFactory,
    /// $argumentValueResolvers, $namedResolvers)`: the default factory and
    /// the default resolvers when none are given.
    pub fn new(
        argument_metadata_factory: Option<Arc<dyn ArgumentMetadataFactoryInterface>>,
        argument_value_resolvers: Resolvers,
        named_resolvers: Option<NamedResolvers>,
    ) -> Self {
        Self {
            argument_metadata_factory: argument_metadata_factory
                .unwrap_or_else(|| Arc::new(ArgumentMetadataFactory)),
            argument_value_resolvers: if argument_value_resolvers.is_empty() {
                Self::get_default_argument_value_resolvers()
                    .into_iter()
                    .map(|r| (None, r))
                    .collect()
            } else {
                argument_value_resolvers
            },
            named_resolvers,
        }
    }

    /// The value resolvers, with their keys.
    pub fn resolvers(&self) -> &Resolvers {
        &self.argument_value_resolvers
    }

    /// `getArguments($request, $controller, $reflector)`.
    pub fn get_arguments(
        &self,
        request: &RequestHandle,
        controller: &Controller,
        reflector: Option<&[Parameter]>,
    ) -> Result<Vec<Value>, Throwable> {
        let mut arguments = Vec::new();

        for metadata in self
            .argument_metadata_factory
            .create_argument_metadata(controller, reflector)
        {
            let (argument_value_resolvers, disabled_resolvers) = self.resolvers_for(&metadata)?;

            let mut value_resolver_exceptions: Vec<Throwable> = Vec::new();
            let mut resolved = false;
            for (name, resolver) in &argument_value_resolvers {
                let key = name
                    .clone()
                    .or_else(|| resolver.key_name())
                    .unwrap_or_else(|| resolver.class().to_owned());
                if disabled_resolvers.contains(&key) {
                    continue;
                }

                let count = match resolver.resolve(request, &metadata) {
                    Ok(values) => {
                        let count = values.len();
                        arguments.extend(values);
                        count
                    }
                    Err(e) if instance_of(e.as_ref(), NEAR_MISS) => {
                        value_resolver_exceptions.push(e);
                        0
                    }
                    Err(e) => return Err(e),
                };

                if 1 < count && !metadata.is_variadic() {
                    return Err(PhpException::new(
                        PhpClass::InvalidArgumentException,
                        format!(
                            "\"{}::resolve()\" must yield at most one value for non-variadic arguments.",
                            resolver.class()
                        ),
                    )
                    .throwable());
                }

                if count > 0 {
                    // continue to the next controller argument
                    resolved = true;
                    break;
                }
            }
            if resolved {
                continue;
            }

            return Err(unresolved(&metadata, &value_resolver_exceptions));
        }

        Ok(arguments)
    }

    /// The resolvers for one argument, and the names it disables: a
    /// `#[ValueResolver]` pins a named resolver.
    fn resolvers_for(
        &self,
        metadata: &ArgumentMetadata,
    ) -> Result<(Resolvers, HashSet<String>), Throwable> {
        let mut argument_value_resolvers = self.argument_value_resolvers.clone();
        let mut disabled_resolvers = HashSet::new();

        if let Some(named) = &self.named_resolvers {
            let attributes = metadata
                .get_attributes_of_type(VALUE_RESOLVER_CLASS, ArgumentMetadata::IS_INSTANCEOF);
            let mut resolver_names: Vec<String> = Vec::new();
            for attribute in &attributes {
                let Some(attribute) = value_resolver(attribute) else {
                    continue;
                };
                if attribute.disabled {
                    disabled_resolvers.insert(attribute.resolver);
                } else {
                    resolver_names.push(attribute.resolver);
                }
            }

            if !resolver_names.is_empty() {
                // Several resolvers can be pinned when exactly one of them
                // selects the source of the value: that one runs first, the
                // others convert what it stages.
                let mut sources = Vec::new();
                let mut others = Vec::new();
                for name in &resolver_names {
                    match named.get(name)? {
                        Some(resolver) if resolver.is_source() => sources.push((name, resolver)),
                        resolver => others.push((name, resolver)),
                    }
                }

                if 1 < resolver_names.len() && sources.len() != 1 {
                    return Err(PhpException::new(
                        PhpClass::LogicException,
                        format!(
                            "You can only pin one resolver per argument, but argument \"${}\" of \"{}()\" has more.",
                            metadata.get_name(),
                            metadata.get_controller_name()
                        ),
                    )
                    .throwable());
                }

                // `array_diff($resolverNames, $sourceNames)`
                others.retain(|(name, _)| !sources.iter().any(|(source, _)| source == name));
                let mut pinned: Resolvers = sources
                    .iter()
                    .map(|(_, resolver)| (None, Arc::clone(resolver)))
                    .collect();
                for (name, resolver) in others {
                    let Some(resolver) = resolver else {
                        return Err(resolver_not_found(name, &named.names()));
                    };
                    pinned.push((None, resolver));
                }

                // A source resolver only selects where the value comes from:
                // keep the whole chain behind it so that the resolver able to
                // build the argument type still runs.
                if sources.is_empty() {
                    pinned.truncate(1);
                    pinned.push((None, Arc::new(RequestAttributeValueResolver)));
                    pinned.push((None, Arc::new(DefaultValueResolver)));
                } else {
                    pinned.extend(argument_value_resolvers);
                }
                argument_value_resolvers = pinned;
            }
        }

        Ok((argument_value_resolvers, disabled_resolvers))
    }

    /// `getDefaultArgumentValueResolvers()`.
    pub fn get_default_argument_value_resolvers() -> Vec<Arc<dyn ValueResolverInterface>> {
        vec![
            Arc::new(RequestAttributeValueResolver),
            Arc::new(RequestValueResolver),
            Arc::new(SessionValueResolver),
            Arc::new(DefaultValueResolver),
            Arc::new(VariadicValueResolver),
        ]
    }
}

impl ArgumentResolverInterface for ArgumentResolver {
    fn get_arguments(
        &self,
        request: &RequestHandle,
        controller: &Controller,
        reflector: &[Parameter],
    ) -> Result<Vec<Value>, Throwable> {
        Self::get_arguments(self, request, controller, Some(reflector))
    }
}

/// The `\RuntimeException` for an argument no resolver could resolve,
/// with the near misses as reasons.
fn unresolved(metadata: &ArgumentMetadata, value_resolver_exceptions: &[Throwable]) -> Throwable {
    let mut reasons: Vec<String> = value_resolver_exceptions
        .iter()
        .map(|e| message_of(e.as_ref()).to_string_lossy().into_owned())
        .collect();
    if reasons.is_empty() {
        reasons.push("Either the argument is nullable and no null value has been provided, no default value has been provided or there is a non-optional argument after this one.".to_owned());
    }

    let mut reason_counter = 1;
    if reasons.len() > 1 {
        for reason in &mut reasons {
            *reason = format!("{reason_counter}) {reason}");
            reason_counter += 1;
        }
    }

    PhpException::new(
        PhpClass::RuntimeException,
        format!(
            "Controller \"{}\" requires the \"${}\" argument that could not be resolved. {}{}",
            metadata.get_controller_name(),
            metadata.get_name(),
            if reason_counter > 1 {
                "Possible reasons: "
            } else {
                ""
            },
            reasons.join(" ")
        ),
    )
    .throwable()
}

/// The `ValueResolver` attribute a value is.
///
/// A subclass of another package (`MapEntity`, ...) is an object that is
/// an instance of `ValueResolver`, with its `resolver` and `disabled`
/// properties.
fn value_resolver(attribute: &Value) -> Option<ValueResolver> {
    let Value::Object(o) = attribute else {
        return None;
    };
    if let Some(resolver) = o.downcast_ref::<ValueResolver>() {
        return Some(resolver.clone());
    }
    if !o.instance_of(VALUE_RESOLVER_CLASS) {
        return None;
    }
    let properties = o.properties();
    Some(ValueResolver {
        class: o.class().to_owned(),
        resolver: properties
            .get(&php2rs_compatibility_tools::value::Key::from("resolver"))
            .and_then(Value::to_php_string)
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
        disabled: properties
            .get(&php2rs_compatibility_tools::value::Key::from("disabled"))
            .is_some_and(Value::is_truthy),
    })
}

/// `new ResolverNotFoundException($name, $alternatives)`.
fn resolver_not_found(name: &str, alternatives: &[String]) -> Throwable {
    let mut msg = format!("You have requested a non-existent resolver \"{name}\".");
    if !alternatives.is_empty() {
        if alternatives.len() == 1 {
            msg.push_str(" Did you mean this: \"");
        } else {
            msg.push_str(" Did you mean one of these: \"");
        }
        msg.push_str(&alternatives.join("\", \""));
        msg.push_str("\"?");
    }
    PhpException::new(PhpClass::ResolverNotFoundException, msg).throwable()
}
