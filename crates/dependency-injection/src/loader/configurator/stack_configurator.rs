//! Port of StackConfigurator.php: what `$services->stack()` gives.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/StackConfigurator.php

use php2rs_compatibility_tools::value::PhpArray;

use super::service_configurator::Base;
use super::traits::Configurator;
use super::{ServicesConfigurator, invalid};
use crate::container_interface::InvalidBehavior;
use crate::definition::Definition;
use crate::exception::Result;

/// `StackConfigurator`.
pub struct StackConfigurator {
    base: Base,
}

impl StackConfigurator {
    pub const FACTORY: &'static str = "stack";

    pub(crate) fn new(parent: ServicesConfigurator, definition: Definition) -> Self {
        Self {
            base: Base::new(parent, definition, None, PhpArray::new()),
        }
    }

    /// `decorate($id, $renamedId, $priority, $invalidBehavior)`.
    pub fn decorate(
        self,
        id: Option<&str>,
        renamed_id: Option<&str>,
        priority: i64,
        invalid_behavior: InvalidBehavior,
    ) -> Result<Self> {
        if self.base.definition.has_tag("container.tag_decorator") {
            return Err(invalid(
                "A stack cannot have both \"decorate\" and \"decorateTag\".",
            ));
        }
        self.do_decorate(id, renamed_id, priority, invalid_behavior)
    }

    /// `decorateTag($tag, $priority, $invalidBehavior)`.
    pub fn decorate_tag(
        self,
        tag: &str,
        priority: i64,
        invalid_behavior: InvalidBehavior,
    ) -> Result<Self> {
        if self.base.definition.decorated_service().is_some() {
            return Err(invalid(
                "A stack cannot have both \"decorate\" and \"decorateTag\".",
            ));
        }
        self.do_decorate_tag(tag, priority, invalid_behavior)
    }
}

impl Configurator for StackConfigurator {
    fn definition(&self, _method: &str) -> Result<Definition> {
        Ok(self.base.definition.clone())
    }

    fn replace_definition(&mut self, definition: Definition) {
        self.base.definition = definition;
    }

    fn id(&self) -> Option<String> {
        self.base.id.clone()
    }

    fn services(&self) -> Option<ServicesConfigurator> {
        Some(self.base.parent.clone())
    }

    fn destruct(&mut self) -> Result<()> {
        self.base.destruct();
        Ok(())
    }
}

decorate_trait!(do_decorate, do_decorate_tag, , StackConfigurator);
deprecate_trait!(StackConfigurator);
public_trait!(StackConfigurator);
service_configurator_methods!(StackConfigurator);
