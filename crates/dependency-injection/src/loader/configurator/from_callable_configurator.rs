//! Port of FromCallableConfigurator.php: what `fromCallable()` gives.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/FromCallableConfigurator.php

use super::traits::Configurator;
use super::{ServiceConfigurator, ServicesConfigurator};
use crate::definition::Definition;
use crate::exception::Result;

/// `FromCallableConfigurator`: its `__destruct()` is the service
/// configurator's, which it holds.
pub struct FromCallableConfigurator {
    service: ServiceConfigurator,
    definition: Definition,
}

impl FromCallableConfigurator {
    pub const FACTORY: &'static str = "services";

    pub(crate) fn new(service: ServiceConfigurator, definition: Definition) -> Self {
        Self {
            service,
            definition,
        }
    }
}

impl Configurator for FromCallableConfigurator {
    fn definition(&self, _method: &str) -> Result<Definition> {
        Ok(self.definition.clone())
    }

    fn replace_definition(&mut self, definition: Definition) {
        self.definition = definition;
    }

    fn id(&self) -> Option<String> {
        self.service.id()
    }

    fn services(&self) -> Option<ServicesConfigurator> {
        self.service.services()
    }

    fn destruct(&mut self) -> Result<()> {
        self.service.destruct()
    }
}

abstract_trait!(FromCallableConfigurator);
autoconfigure_trait!(FromCallableConfigurator);
autowire_trait!(FromCallableConfigurator);
bind_trait!(FromCallableConfigurator);
decorate_trait!(decorate, decorate_tag, pub, FromCallableConfigurator);
deprecate_trait!(FromCallableConfigurator);
lazy_trait!(FromCallableConfigurator);
public_trait!(FromCallableConfigurator);
share_trait!(FromCallableConfigurator);
tag_trait!(FromCallableConfigurator);
service_configurator_methods!(FromCallableConfigurator);
