//! Port of ServiceConfigurator.php and AbstractServiceConfigurator.php:
//! `$services->set('id', Class::class)`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/ServiceConfigurator.php Loader/Configurator/AbstractServiceConfigurator.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::traits::Configurator;
use super::{FromCallableConfigurator, ServicesConfigurator, invalid, process_value};
use crate::definition::Definition;
use crate::exception::Result;
use crate::loader::{SharedContainer, lock};

/// `AbstractServiceConfigurator`'s state.
pub(crate) struct Base {
    pub(crate) parent: ServicesConfigurator,
    pub(crate) definition: Definition,
    pub(crate) id: Option<String>,
    default_tags: PhpArray,
}

impl Base {
    pub(crate) fn new(
        parent: ServicesConfigurator,
        definition: Definition,
        id: Option<String>,
        default_tags: PhpArray,
    ) -> Self {
        Self {
            parent,
            definition,
            id,
            default_tags,
        }
    }

    /// `AbstractServiceConfigurator::__destruct()`: default tags should
    /// be added last.
    pub(crate) fn destruct(&mut self) {
        let tags = std::mem::take(&mut self.default_tags);
        for (name, attributes) in tags.iter() {
            let name = String::from_utf8_lossy(&symfony_config::php::key_bytes(name)).into_owned();
            let Value::Array(attributes) = attributes else {
                continue;
            };
            for (_, attribute) in attributes.iter() {
                let attribute = match attribute {
                    Value::Array(a) => a.clone(),
                    _ => PhpArray::new(),
                };
                self.definition.add_tag(&name, attribute);
            }
        }
    }
}

/// `ServiceConfigurator`.
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
pub struct ServiceConfigurator {
    base: Base,
    container: SharedContainer,
    instanceof: PhpArray,
    allow_parent: bool,
    path: Option<String>,
    destructed: bool,
}

impl ServiceConfigurator {
    pub const FACTORY: &'static str = "services";

    pub(crate) fn new(
        container: SharedContainer,
        instanceof: PhpArray,
        allow_parent: bool,
        base: Base,
        path: Option<String>,
    ) -> Self {
        Self {
            base,
            container,
            instanceof,
            allow_parent,
            path,
            destructed: false,
        }
    }

    /// The definition being configured (`$this->definition`).
    pub fn current_definition(&self) -> Definition {
        self.base.definition.clone()
    }

    /// `fromCallable($callable)`: the service is a closure made from the
    /// callable.
    #[expect(clippy::wrong_self_convention, reason = "upstream's fromCallable()")]
    pub fn from_callable(self, callable: impl Into<Value>) -> Result<FromCallableConfigurator> {
        let callable = callable.into();
        let definition = self.base.definition.clone();
        if definition.is_child() {
            return Err(invalid(
                "The configuration key \"parent\" is unsupported when using \"fromCallable()\".",
            ));
        }

        let file = definition.file();
        for (key, set) in [
            ("synthetic", definition.is_synthetic()),
            ("factory", definition.factory().is_truthy()),
            (
                "file",
                file.as_deref().is_some_and(|f| !f.is_empty() && f != "0"),
            ),
            ("arguments", !definition.arguments().is_empty()),
            ("properties", !definition.properties().is_empty()),
            ("configurator", definition.configurator().is_truthy()),
            ("calls", !definition.method_calls().is_empty()),
        ] {
            if set {
                return Err(invalid(format!(
                    "The configuration key \"{key}\" is unsupported when using \"fromCallable()\"."
                )));
            }
        }

        definition.set_factory(Value::Array(PhpArray::list([
            Value::from("Closure"),
            Value::from("fromCallable"),
        ])));

        if let Some((service, method)) = super::traits::service_method_notation(&callable) {
            return Err(invalid(format!(
                "Invalid callable \"{service}:{method}\": the \"service:method\" notation is not available when using PHP-based DI configuration. Use \"[service('{service}'), '{method}']\" instead."
            )));
        }

        let callable = process_value(super::traits::expression_string(callable), true)?;
        definition.set_arguments(PhpArray::list([callable]));

        // if ('Closure' !== ($this->definition->getClass() ?? 'Closure'))
        if definition.class().is_some_and(|c| c != "Closure") {
            definition.set_lazy(true);
        } else {
            definition.set_class(Some("Closure"));
        }

        Ok(FromCallableConfigurator::new(self, definition))
    }
}

impl Configurator for ServiceConfigurator {
    fn definition(&self, _method: &str) -> Result<Definition> {
        Ok(self.base.definition.clone())
    }

    fn replace_definition(&mut self, definition: Definition) {
        self.base.definition = definition;
    }

    fn id(&self) -> Option<String> {
        self.base.id.clone()
    }

    fn path(&self) -> Option<String> {
        self.path.clone()
    }

    fn allow_parent(&self) -> bool {
        self.allow_parent
    }

    fn services(&self) -> Option<ServicesConfigurator> {
        Some(self.base.parent.clone())
    }

    /// `__destruct()`: registers the service, once.
    fn destruct(&mut self) -> Result<()> {
        if self.destructed {
            return Ok(());
        }
        self.destructed = true;
        self.base.destruct();
        let id = self.base.id.clone().unwrap_or_default();
        let mut container = lock(&self.container);
        container.remove_bindings(&id);
        self.base
            .definition
            .set_instanceof_conditionals(self.instanceof.clone());
        container.set_definition(&id, self.base.definition.clone())?;
        Ok(())
    }
}

impl Drop for ServiceConfigurator {
    fn drop(&mut self) {
        if let Err(e) = self.destruct() {
            self.base.parent.0.loader.keep_destruct_error(e);
        }
    }
}

abstract_trait!(ServiceConfigurator);
argument_trait!(ServiceConfigurator);
autoconfigure_trait!(ServiceConfigurator);
autowire_trait!(ServiceConfigurator);
bind_trait!(ServiceConfigurator);
call_trait!(ServiceConfigurator);
class_trait!(ServiceConfigurator);
configurator_trait!(ServiceConfigurator);
constructor_trait!(ServiceConfigurator);
decorate_trait!(decorate, decorate_tag, pub, ServiceConfigurator);
deprecate_trait!(ServiceConfigurator);
factory_trait!(ServiceConfigurator);
file_trait!(ServiceConfigurator);
lazy_trait!(ServiceConfigurator);
parent_trait!(ServiceConfigurator);
property_trait!(ServiceConfigurator);
public_trait!(ServiceConfigurator);
share_trait!(ServiceConfigurator);
synthetic_trait!(ServiceConfigurator);
tag_trait!(ServiceConfigurator);
service_configurator_methods!(ServiceConfigurator);
