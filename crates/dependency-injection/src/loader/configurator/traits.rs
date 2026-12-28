//! Port of Loader/Configurator/Traits/*: each PHP trait is a macro that
//! adds its methods to the configurators that `use` it, over the
//! [`Configurator`] each of them implements.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/Traits/AbstractTrait.php Loader/Configurator/Traits/ArgumentTrait.php Loader/Configurator/Traits/AutoconfigureTrait.php
//! Upstream: symfony/dependency-injection Loader/Configurator/Traits/AutowireTrait.php Loader/Configurator/Traits/BindTrait.php Loader/Configurator/Traits/CallTrait.php
//! Upstream: symfony/dependency-injection Loader/Configurator/Traits/ClassTrait.php Loader/Configurator/Traits/ConfiguratorTrait.php Loader/Configurator/Traits/ConstructorTrait.php
//! Upstream: symfony/dependency-injection Loader/Configurator/Traits/DecorateTrait.php Loader/Configurator/Traits/DeprecateTrait.php Loader/Configurator/Traits/FactoryTrait.php
//! Upstream: symfony/dependency-injection Loader/Configurator/Traits/FileTrait.php Loader/Configurator/Traits/FromCallableTrait.php Loader/Configurator/Traits/LazyTrait.php
//! Upstream: symfony/dependency-injection Loader/Configurator/Traits/ParentTrait.php Loader/Configurator/Traits/PropertyTrait.php Loader/Configurator/Traits/PublicTrait.php
//! Upstream: symfony/dependency-injection Loader/Configurator/Traits/ShareTrait.php Loader/Configurator/Traits/SyntheticTrait.php Loader/Configurator/Traits/TagTrait.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use super::{ServicesConfigurator, invalid, is_a, process_value};
use crate::argument::BoundArgument;
use crate::definition::Definition;
use crate::dumper::EXPRESSION;
use crate::exception::Result;

/// What the trait methods need of a configurator: PHP's
/// `$this->definition`, `$this->id`, `$this->path`,
/// `$this->allowParent`, the class (for `bind()`'s binding type) and
/// `AbstractServiceConfigurator`'s `$this->parent` and `__destruct()`.
pub(crate) trait Configurator: Sized {
    /// `BoundArgument::*_BINDING` of `bind()`.
    const BINDING: i64 = crate::argument::SERVICE_BINDING;

    /// `$this->definition`; an error when `processValue()` took it.
    fn definition(&self, method: &str) -> Result<Definition>;

    /// `$this->definition = $definition` (`ParentTrait`'s cast).
    fn replace_definition(&mut self, definition: Definition);

    /// `$this->id`.
    fn id(&self) -> Option<String>;

    /// `$this->path ?? null`.
    fn path(&self) -> Option<String> {
        None
    }

    /// `$this->allowParent`.
    fn allow_parent(&self) -> bool {
        true
    }

    /// `$this->parent`.
    fn services(&self) -> Option<ServicesConfigurator> {
        None
    }

    /// `$this->__destruct()`.
    fn destruct(&mut self) -> Result<()> {
        Ok(())
    }
}

/// `lazy(bool|string $lazy = true)`: a flag, or the interface of the
/// proxy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lazy {
    Bool(bool),
    Interface(String),
}

impl From<bool> for Lazy {
    fn from(lazy: bool) -> Self {
        Self::Bool(lazy)
    }
}

impl From<&str> for Lazy {
    fn from(interface: &str) -> Self {
        Self::Interface(interface.to_string())
    }
}

/// `TagTrait::validateAttributes()` and `DefaultsConfigurator`'s: the
/// dotted name of the first attribute that is not a scalar or an array
/// of them.
pub(crate) fn invalid_attribute(attributes: &PhpArray, path: &[String]) -> Option<String> {
    for (name, value) in attributes.iter() {
        let mut path = path.to_vec();
        path.push(String::from_utf8_lossy(&symfony_config::php::key_bytes(name)).into_owned());
        match value {
            Value::Array(a) => {
                if let Some(found) = invalid_attribute(a, &path) {
                    return Some(found);
                }
            }
            Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {}
            _ => return Some(path.join(".")),
        }
    }
    None
}

/// `1 === substr_count($callable, ':')`, with the parts.
pub(crate) fn service_method_notation(value: &Value) -> Option<(String, String)> {
    let Value::String(s) = value else {
        return None;
    };
    let s = String::from_utf8_lossy(s.as_bytes()).into_owned();
    if s.matches(':').count() != 1 {
        return None;
    }
    let (a, b) = s.split_once(':')?;
    Some((a.to_string(), b.to_string()))
}

/// `if ($factory instanceof Expression) { $factory = '@='.$factory; }`.
pub(crate) fn expression_string(value: Value) -> Value {
    if is_a(&value, EXPRESSION) {
        let text = value
            .as_object()
            .and_then(|o| o.to_php_string())
            .unwrap_or_default();
        let mut s = PhpString::from("@=").as_bytes().to_vec();
        s.extend_from_slice(text.as_bytes());
        return Value::String(PhpString::from(s));
    }
    value
}

/// `BindTrait::bind()`.
pub(crate) fn bind<C: Configurator>(c: &C, name_or_fqcn: &str, value: Value) -> Result<()> {
    let value = process_value(value, true)?;
    let definition = c.definition("getBindings")?;
    let mut bindings = definition.bindings();
    bindings.insert(
        name_or_fqcn,
        BoundArgument::new(value, true, C::BINDING, c.path()).to_value(),
    );
    definition.set_bindings(&bindings);
    Ok(())
}

/// `TagTrait::tag()` and `resourceTag()`.
pub(crate) fn tag<C: Configurator>(
    c: &C,
    name: &str,
    attributes: PhpArray,
    resource: bool,
) -> Result<()> {
    let id = c.id().unwrap_or_default();
    if name.is_empty() {
        return Err(invalid(if resource {
            format!("The resource tag name for service \"{id}\" must be a non-empty string.")
        } else {
            format!("The tag name for service \"{id}\" must be a non-empty string.")
        }));
    }
    if let Some(attribute) = invalid_attribute(&attributes, &[]) {
        return Err(invalid(format!(
            "A tag attribute must be of a scalar-type or an array of scalar-types for service \"{id}\", tag \"{name}\", attribute \"{attribute}\"."
        )));
    }
    let definition = c.definition(if resource { "addResourceTag" } else { "addTag" })?;
    if resource {
        definition.add_resource_tag(name, attributes);
    } else {
        definition.add_tag(name, attributes);
    }
    Ok(())
}

/// `ParentTrait::parent()`.
pub(crate) fn parent<C: Configurator>(c: &mut C, parent: &str) -> Result<()> {
    if !c.allow_parent() {
        return Err(invalid(format!(
            "A parent cannot be defined when either \"_instanceof\" or \"_defaults\" are also defined for service prototype \"{}\".",
            c.id().unwrap_or_default()
        )));
    }
    let definition = c.definition("setParent")?;
    if definition.is_child() {
        definition.set_parent(parent);
    } else {
        // cast Definition to ChildDefinition
        let child = definition.clone_object();
        child.set_parent(parent);
        c.replace_definition(child);
    }
    Ok(())
}

/// `FactoryTrait::factory()`.
pub(crate) fn factory<C: Configurator>(c: &C, factory: Value) -> Result<()> {
    if let Some((service, method)) = service_method_notation(&factory) {
        let factory = format!("{service}:{method}");
        return Err(invalid(format!(
            "Invalid factory \"{factory}\": the \"service:method\" notation is not available when using PHP-based DI configuration. Use \"[service('{service}'), '{method}']\" instead."
        )));
    }
    let factory = process_value(expression_string(factory), true)?;
    c.definition("setFactory")?.set_factory(factory);
    Ok(())
}

/// `AbstractTrait`.
macro_rules! abstract_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `abstract($abstract)`.
            pub fn r#abstract(self, r#abstract: bool) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                self.definition("setAbstract")?.set_abstract(r#abstract);
                Ok(self)
            }
        }
    )*};
}

/// `ArgumentTrait`.
macro_rules! argument_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `args($arguments)`.
            pub fn args(self, arguments: ::php2rs_compatibility_tools::value::PhpArray) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                let arguments = match $crate::loader::configurator::process_value(
                    ::php2rs_compatibility_tools::value::Value::Array(arguments),
                    true,
                )? {
                    ::php2rs_compatibility_tools::value::Value::Array(a) => a,
                    _ => ::php2rs_compatibility_tools::value::PhpArray::new(),
                };
                self.definition("setArguments")?.set_arguments(arguments);
                Ok(self)
            }

            /// `arg($key, $value)`.
            pub fn arg(
                self,
                key: impl Into<$crate::definition::Index>,
                value: impl Into<::php2rs_compatibility_tools::value::Value>,
            ) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                let value = $crate::loader::configurator::process_value(value.into(), true)?;
                self.definition("setArgument")?.set_argument(key, value);
                Ok(self)
            }
        }
    )*};
}

/// `AutoconfigureTrait`.
macro_rules! autoconfigure_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `autoconfigure($autoconfigured)`.
            pub fn autoconfigure(self, autoconfigured: bool) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                self.definition("setAutoconfigured")?.set_autoconfigured(autoconfigured);
                Ok(self)
            }
        }
    )*};
}

/// `AutowireTrait`.
macro_rules! autowire_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `autowire($autowired)`.
            pub fn autowire(self, autowired: bool) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                self.definition("setAutowired")?.set_autowired(autowired);
                Ok(self)
            }
        }
    )*};
}

/// `BindTrait`.
macro_rules! bind_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `bind($nameOrFqcn, $valueOrRef)`.
            pub fn bind(
                self,
                name_or_fqcn: &str,
                value_or_ref: impl Into<::php2rs_compatibility_tools::value::Value>,
            ) -> $crate::exception::Result<Self> {
                $crate::loader::configurator::traits::bind(&self, name_or_fqcn, value_or_ref.into())?;
                Ok(self)
            }
        }
    )*};
}

/// `CallTrait`.
macro_rules! call_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `call($method, $arguments, $returnsClone)`.
            pub fn call(
                self,
                method: &str,
                arguments: ::php2rs_compatibility_tools::value::PhpArray,
                returns_clone: bool,
            ) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                let arguments = match $crate::loader::configurator::process_value(
                    ::php2rs_compatibility_tools::value::Value::Array(arguments),
                    true,
                )? {
                    ::php2rs_compatibility_tools::value::Value::Array(a) => a,
                    _ => ::php2rs_compatibility_tools::value::PhpArray::new(),
                };
                self.definition("addMethodCall")?
                    .add_method_call(method, arguments, returns_clone)?;
                Ok(self)
            }
        }
    )*};
}

/// `ClassTrait`.
macro_rules! class_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `class($class)`.
            pub fn class(self, class: Option<&str>) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                self.definition("setClass")?.set_class(class);
                Ok(self)
            }
        }
    )*};
}

/// `ConfiguratorTrait`.
macro_rules! configurator_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `configurator($configurator)`: a function name, a callable
            /// array, a named closure or a `service()`.
            pub fn configurator(
                self,
                configurator: impl Into<::php2rs_compatibility_tools::value::Value>,
            ) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                let configurator =
                    $crate::loader::configurator::process_value(configurator.into(), true)?;
                self.definition("setConfigurator")?.set_configurator(configurator);
                Ok(self)
            }
        }
    )*};
}

/// `ConstructorTrait`.
macro_rules! constructor_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `constructor($constructor)`: `setFactory([null, $constructor])`.
            pub fn constructor(self, constructor: &str) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                self.definition("setFactory")?.set_factory(::php2rs_compatibility_tools::value::Value::Array(
                    ::php2rs_compatibility_tools::value::PhpArray::list([
                        ::php2rs_compatibility_tools::value::Value::Null,
                        ::php2rs_compatibility_tools::value::Value::from(constructor),
                    ]),
                ));
                Ok(self)
            }
        }
    )*};
}

/// `DecorateTrait` (`$decorate` and `$decorateTag` name the methods, so
/// that `StackConfigurator` can wrap them).
macro_rules! decorate_trait {
    ($decorate:ident, $decorate_tag:ident, $vis:vis, $($t:ty),*) => {$(
        impl $t {
            /// `decorate($id, $renamedId, $priority, $invalidBehavior)`.
            $vis fn $decorate(
                self,
                id: Option<&str>,
                renamed_id: Option<&str>,
                priority: i64,
                invalid_behavior: $crate::container_interface::InvalidBehavior,
            ) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                self.definition("setDecoratedService")?
                    .set_decorated_service(id, renamed_id, priority, invalid_behavior)?;
                Ok(self)
            }

            /// `decorateTag($tag, $priority, $invalidBehavior)`.
            $vis fn $decorate_tag(
                self,
                tag: &str,
                priority: i64,
                invalid_behavior: $crate::container_interface::InvalidBehavior,
            ) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                let mut attributes = ::php2rs_compatibility_tools::value::PhpArray::new();
                attributes.insert("decorates_tag", ::php2rs_compatibility_tools::value::Value::from(tag));
                attributes.insert("priority", ::php2rs_compatibility_tools::value::Value::Int(priority));
                if invalid_behavior != $crate::container_interface::InvalidBehavior::Exception {
                    attributes.insert("on_invalid", ::php2rs_compatibility_tools::value::Value::Int(invalid_behavior.as_int()));
                }
                self.definition("addResourceTag")?
                    .add_resource_tag("container.tag_decorator", attributes);
                Ok(self)
            }
        }
    )*};
}

/// `DeprecateTrait`.
macro_rules! deprecate_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `deprecate($package, $version, $message)`.
            pub fn deprecate(
                self,
                package: &str,
                version: &str,
                message: &str,
            ) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                self.definition("setDeprecated")?
                    .set_deprecated(package, version, message)?;
                Ok(self)
            }
        }
    )*};
}

/// `FactoryTrait`.
macro_rules! factory_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `factory($factory)`: a function name, a callable array, a
            /// named closure, a `service()` or an `expr()`.
            pub fn factory(
                self,
                factory: impl Into<::php2rs_compatibility_tools::value::Value>,
            ) -> $crate::exception::Result<Self> {
                $crate::loader::configurator::traits::factory(&self, factory.into())?;
                Ok(self)
            }
        }
    )*};
}

/// `FileTrait`.
macro_rules! file_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `file($file)`.
            pub fn file(self, file: &str) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                self.definition("setFile")?.set_file(Some(file));
                Ok(self)
            }
        }
    )*};
}

/// `LazyTrait`.
macro_rules! lazy_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `lazy($lazy)`: `true`, `false`, or the proxy's interface.
            pub fn lazy(
                self,
                lazy: impl Into<$crate::loader::configurator::Lazy>,
            ) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                let definition = self.definition("setLazy")?;
                match lazy.into() {
                    $crate::loader::configurator::Lazy::Bool(lazy) => {
                        definition.set_lazy(lazy);
                    }
                    $crate::loader::configurator::Lazy::Interface(interface) => {
                        // (bool) $lazy: "" and "0" are false.
                        definition.set_lazy(!interface.is_empty() && interface != "0");
                        let mut attributes = ::php2rs_compatibility_tools::value::PhpArray::new();
                        attributes.insert("interface", ::php2rs_compatibility_tools::value::Value::from(interface.as_str()));
                        definition.add_tag("proxy", attributes);
                    }
                }
                Ok(self)
            }
        }
    )*};
}

/// `ParentTrait`.
macro_rules! parent_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `parent($parent)`: makes the definition a child definition.
            pub fn parent(mut self, parent: &str) -> $crate::exception::Result<Self> {
                $crate::loader::configurator::traits::parent(&mut self, parent)?;
                Ok(self)
            }
        }
    )*};
}

/// `PropertyTrait`.
macro_rules! property_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `property($name, $value)`.
            pub fn property(
                self,
                name: &str,
                value: impl Into<::php2rs_compatibility_tools::value::Value>,
            ) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                let value = $crate::loader::configurator::process_value(value.into(), true)?;
                self.definition("setProperty")?.set_property(name, value);
                Ok(self)
            }
        }
    )*};
}

/// `PublicTrait`.
macro_rules! public_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `public()`.
            pub fn public(self) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                self.definition("setPublic")?.set_public(true);
                Ok(self)
            }

            /// `private()`.
            pub fn private(self) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                self.definition("setPublic")?.set_public(false);
                Ok(self)
            }
        }
    )*};
}

/// `ShareTrait`.
macro_rules! share_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `share($shared)`.
            pub fn share(self, shared: bool) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                self.definition("setShared")?.set_shared(shared);
                Ok(self)
            }
        }
    )*};
}

/// `SyntheticTrait`.
macro_rules! synthetic_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `synthetic($synthetic)`.
            pub fn synthetic(self, synthetic: bool) -> $crate::exception::Result<Self> {
                use $crate::loader::configurator::traits::Configurator as _;
                self.definition("setSynthetic")?.set_synthetic(synthetic);
                Ok(self)
            }
        }
    )*};
}

/// `TagTrait`.
macro_rules! tag_trait {
    ($($t:ty),*) => {$(
        impl $t {
            /// `tag($name, $attributes)`.
            pub fn tag(
                self,
                name: &str,
                attributes: ::php2rs_compatibility_tools::value::PhpArray,
            ) -> $crate::exception::Result<Self> {
                $crate::loader::configurator::traits::tag(&self, name, attributes, false)?;
                Ok(self)
            }

            /// `resourceTag($name, $attributes)`.
            pub fn resource_tag(
                self,
                name: &str,
                attributes: ::php2rs_compatibility_tools::value::PhpArray,
            ) -> $crate::exception::Result<Self> {
                $crate::loader::configurator::traits::tag(&self, name, attributes, true)?;
                Ok(self)
            }
        }
    )*};
}

/// `AbstractServiceConfigurator`'s methods that end the configurator
/// (`__destruct()`) and go on with its `ServicesConfigurator`. They take
/// the configurator by reference, so that a variable holding one (`$s =
/// $services->defaults()`) can go on, as in PHP.
macro_rules! service_configurator_methods {
    ($($t:ty),*) => {$(
        impl $t {
            fn end(&mut self) -> $crate::exception::Result<$crate::loader::configurator::ServicesConfigurator> {
                use $crate::loader::configurator::traits::Configurator as _;
                let parent = self.services();
                self.destruct()?;
                parent.ok_or_else(|| $crate::loader::configurator::definition_taken("set"))
            }

            /// `set($id, $class)`: ends this service and starts another.
            pub fn set(
                &mut self,
                id: Option<&str>,
                class: Option<&str>,
            ) -> $crate::exception::Result<$crate::loader::configurator::ServiceConfigurator> {
                self.end()?.set(id, class)
            }

            /// `alias($id, $referencedId)`.
            pub fn alias(
                &mut self,
                id: &str,
                referenced_id: &str,
            ) -> $crate::exception::Result<$crate::loader::configurator::AliasConfigurator> {
                self.end()?.alias(id, referenced_id)
            }

            /// `load($namespace, $resource)`.
            pub fn load(
                &mut self,
                namespace: &str,
                resource: &str,
            ) -> $crate::exception::Result<$crate::loader::configurator::PrototypeConfigurator> {
                Ok(self.end()?.load(namespace, resource))
            }

            /// `get($id)`.
            pub fn get(
                &mut self,
                id: &str,
            ) -> $crate::exception::Result<$crate::loader::configurator::ServiceConfigurator> {
                self.end()?.get(id)
            }

            /// `remove($id)`.
            pub fn remove(
                &mut self,
                id: &str,
            ) -> $crate::exception::Result<$crate::loader::configurator::ServicesConfigurator> {
                Ok(self.end()?.remove(id))
            }

            /// `stack($id, $services)`.
            pub fn stack(
                &mut self,
                id: &str,
                services: &::php2rs_compatibility_tools::value::PhpArray,
            ) -> $crate::exception::Result<$crate::loader::configurator::StackConfigurator> {
                self.end()?.stack(id, services)
            }
        }
    )*};
}
