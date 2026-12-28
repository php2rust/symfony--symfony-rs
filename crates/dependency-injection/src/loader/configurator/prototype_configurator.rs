//! Port of PrototypeConfigurator.php: `$services->load('App\\', '../src')`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/PrototypeConfigurator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::ServicesConfigurator;
use super::service_configurator::Base;
use super::traits::Configurator;
use crate::compiler::deep_clone::deep_clone;
use crate::definition::Definition;
use crate::exception::Result;
use crate::loader::PhpFileLoader;

/// `PrototypeConfigurator`: its classes are registered when it is
/// dropped (`__destruct()`).
pub struct PrototypeConfigurator {
    base: Base,
    loader: Option<Arc<PhpFileLoader>>,
    resource: String,
    excludes: Option<Vec<String>>,
    allow_parent: bool,
    path: Option<String>,
}

impl PrototypeConfigurator {
    pub const FACTORY: &'static str = "load";

    pub(crate) fn new(
        parent: ServicesConfigurator,
        loader: Arc<PhpFileLoader>,
        defaults: &Definition,
        namespace: &str,
        resource: &str,
        allow_parent: bool,
        path: Option<String>,
    ) -> Self {
        let definition = Definition::default();
        definition.set_public(defaults.is_public());
        definition.set_autowired(defaults.is_autowired());
        definition.set_autoconfigured(defaults.is_autoconfigured());
        // deep clone, to avoid multiple process of the same instance in
        // the passes; the bindings are BoundArguments, which deep_clone()
        // copies.
        let bindings = match deep_clone(&Value::Array(defaults.bindings())) {
            Ok(Value::Array(a)) => a,
            _ => defaults.bindings(),
        };
        definition.set_bindings(&bindings);
        definition.set_changes(Vec::new());

        Self {
            base: Base::new(
                parent,
                definition,
                Some(namespace.to_string()),
                defaults.tags(),
            ),
            loader: Some(loader),
            resource: resource.to_string(),
            excludes: None,
            allow_parent,
            path,
        }
    }

    /// `exclude($excludes)`: glob patterns of the paths to skip.
    #[expect(
        clippy::return_self_not_must_use,
        reason = "the prototype registers its classes when dropped, at the end of the statement as in PHP"
    )]
    pub fn exclude<I, S>(mut self, excludes: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.excludes = Some(excludes.into_iter().map(Into::into).collect());
        self
    }
}

impl Configurator for PrototypeConfigurator {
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

    /// `__destruct()`: `registerClasses()`, once.
    fn destruct(&mut self) -> Result<()> {
        self.base.destruct();
        if let Some(loader) = self.loader.take() {
            let excludes = match &self.excludes {
                Some(e) => Value::Array(PhpArray::list(e.iter().map(|s| Value::from(s.as_str())))),
                None => Value::Null,
            };
            loader.file_loader().register_classes(
                &self.base.definition,
                self.base.id.as_deref().unwrap_or_default(),
                &self.resource,
                &excludes,
                self.path.as_deref(),
            )?;
        }
        Ok(())
    }
}

impl Drop for PrototypeConfigurator {
    fn drop(&mut self) {
        if let Err(e) = self.destruct() {
            self.base.parent.0.loader.keep_destruct_error(e);
        }
    }
}

abstract_trait!(PrototypeConfigurator);
argument_trait!(PrototypeConfigurator);
autoconfigure_trait!(PrototypeConfigurator);
autowire_trait!(PrototypeConfigurator);
bind_trait!(PrototypeConfigurator);
call_trait!(PrototypeConfigurator);
configurator_trait!(PrototypeConfigurator);
constructor_trait!(PrototypeConfigurator);
deprecate_trait!(PrototypeConfigurator);
factory_trait!(PrototypeConfigurator);
lazy_trait!(PrototypeConfigurator);
parent_trait!(PrototypeConfigurator);
property_trait!(PrototypeConfigurator);
public_trait!(PrototypeConfigurator);
share_trait!(PrototypeConfigurator);
tag_trait!(PrototypeConfigurator);
service_configurator_methods!(PrototypeConfigurator);
