//! Port of DefaultsConfigurator.php: `$services->defaults()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/DefaultsConfigurator.php

use php2rs_compatibility_tools::value::PhpArray;

use super::service_configurator::Base;
use super::traits::{Configurator, invalid_attribute};
use super::{InstanceofConfigurator, ServicesConfigurator, invalid};
use crate::argument::DEFAULTS_BINDING;
use crate::definition::Definition;
use crate::exception::Result;

/// `DefaultsConfigurator`.
pub struct DefaultsConfigurator {
    base: Base,
    path: Option<String>,
}

impl DefaultsConfigurator {
    pub const FACTORY: &'static str = "defaults";

    pub(crate) fn new(
        parent: ServicesConfigurator,
        definition: Definition,
        path: Option<String>,
    ) -> Self {
        Self {
            base: Base::new(parent, definition, None, PhpArray::new()),
            path,
        }
    }

    /// `tag($name, $attributes)`: a tag of every service that follows.
    pub fn tag(self, name: &str, attributes: PhpArray) -> Result<Self> {
        if name.is_empty() {
            return Err(invalid(
                "The tag name in \"_defaults\" must be a non-empty string.",
            ));
        }
        validate_attributes(name, &attributes)?;
        self.base.definition.add_tag(name, attributes);
        Ok(self)
    }

    /// `resourceTag($name, $attributes)`.
    pub fn resource_tag(self, name: &str, attributes: PhpArray) -> Result<Self> {
        if name.is_empty() {
            return Err(invalid(
                "The resource tag name in \"_defaults\" must be a non-empty string.",
            ));
        }
        validate_attributes(name, &attributes)?;
        self.base.definition.add_resource_tag(name, attributes);
        Ok(self)
    }

    /// `instanceof($fqcn)`.
    pub fn instanceof(&self, fqcn: &str) -> InstanceofConfigurator {
        self.base.parent.instanceof(fqcn)
    }
}

fn validate_attributes(tag: &str, attributes: &PhpArray) -> Result<()> {
    match invalid_attribute(attributes, &[]) {
        Some(name) => Err(invalid(format!(
            "Tag \"{tag}\", attribute \"{name}\" in \"_defaults\" must be of a scalar-type or an array of scalar-type."
        ))),
        None => Ok(()),
    }
}

impl Configurator for DefaultsConfigurator {
    const BINDING: i64 = DEFAULTS_BINDING;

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

    fn services(&self) -> Option<ServicesConfigurator> {
        Some(self.base.parent.clone())
    }

    fn destruct(&mut self) -> Result<()> {
        self.base.destruct();
        Ok(())
    }
}

autoconfigure_trait!(DefaultsConfigurator);
autowire_trait!(DefaultsConfigurator);
bind_trait!(DefaultsConfigurator);
public_trait!(DefaultsConfigurator);
service_configurator_methods!(DefaultsConfigurator);
