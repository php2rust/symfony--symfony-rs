//! Port of InstanceofConfigurator.php: `$services->instanceof(Fqcn::class)`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/InstanceofConfigurator.php

use php2rs_compatibility_tools::value::PhpArray;

use super::ServicesConfigurator;
use super::service_configurator::Base;
use super::traits::Configurator;
use crate::argument::INSTANCEOF_BINDING;
use crate::definition::Definition;
use crate::exception::Result;

/// `InstanceofConfigurator`.
pub struct InstanceofConfigurator {
    base: Base,
    path: Option<String>,
}

impl InstanceofConfigurator {
    pub const FACTORY: &'static str = "instanceof";

    pub(crate) fn new(
        parent: ServicesConfigurator,
        definition: Definition,
        id: &str,
        path: Option<String>,
    ) -> Self {
        Self {
            base: Base::new(parent, definition, Some(id.to_string()), PhpArray::new()),
            path,
        }
    }

    /// `instanceof($fqcn)`.
    #[must_use]
    pub fn instanceof(&self, fqcn: &str) -> Self {
        self.base.parent.instanceof(fqcn)
    }
}

impl Configurator for InstanceofConfigurator {
    const BINDING: i64 = INSTANCEOF_BINDING;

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

autowire_trait!(InstanceofConfigurator);
bind_trait!(InstanceofConfigurator);
call_trait!(InstanceofConfigurator);
configurator_trait!(InstanceofConfigurator);
constructor_trait!(InstanceofConfigurator);
lazy_trait!(InstanceofConfigurator);
property_trait!(InstanceofConfigurator);
public_trait!(InstanceofConfigurator);
share_trait!(InstanceofConfigurator);
tag_trait!(InstanceofConfigurator);
service_configurator_methods!(InstanceofConfigurator);
