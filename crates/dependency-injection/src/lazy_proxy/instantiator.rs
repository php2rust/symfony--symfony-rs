//! Port of Symfony\Component\DependencyInjection\LazyProxy\Instantiator:
//! `InstantiatorInterface.php`, `RealServiceInstantiator.php` and
//! `LazyServiceInstantiator.php`.
//!
//! `LazyServiceInstantiator` makes the proxy as a lazy
//! [`ServiceObject`]: an instance of the proxy class, its parent and
//! interfaces, that forwards each method call to the real instance,
//! created on the first call. Its real instantiator takes no ghost to
//! fill, so where PHP makes a lazy ghost, this makes such a proxy of the
//! class itself; `ContainerBuilder` makes the ghost, with the class's
//! [`LazyGhost`](crate::class_metadata::LazyGhost).
//!
//! Upstream: symfony/dependency-injection LazyProxy/Instantiator/LazyServiceInstantiator.php LazyProxy/Instantiator/InstantiatorInterface.php LazyProxy/Instantiator/RealServiceInstantiator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use super::{DumperInterface, LazyServiceDumper};
use crate::class_metadata::ClassRegistry;
use crate::container_interface::ContainerInterface;
use crate::definition::Definition;
use crate::exception::{Error, Result};
use crate::service_creator::ServiceCreator;
use crate::service_object::ServiceObject;

/// The `$realInstantiator` callable: creates the real service.
pub type RealInstantiator = Box<dyn FnMut() -> Result<Value> + Send>;

/// `InstantiatorInterface`: lazy-loading proxies for services.
pub trait InstantiatorInterface {
    /// `instantiateProxy($container, $definition, $id, $realInstantiator)`.
    fn instantiate_proxy(
        &self,
        container: &dyn ContainerInterface,
        definition: &Definition,
        id: &str,
        real_instantiator: RealInstantiator,
    ) -> Result<Value>;

    /// `$instantiator instanceof RealServiceInstantiator`: the
    /// `ContainerBuilder` makes no proxy with such an instantiator.
    fn creates_real_service(&self) -> bool {
        false
    }
}

/// `RealServiceInstantiator`: no proxy, the real service at once.
#[derive(Debug, Clone, Copy, Default)]
pub struct RealServiceInstantiator;

impl InstantiatorInterface for RealServiceInstantiator {
    fn instantiate_proxy(
        &self,
        _container: &dyn ContainerInterface,
        _definition: &Definition,
        _id: &str,
        mut real_instantiator: RealInstantiator,
    ) -> Result<Value> {
        real_instantiator()
    }

    fn creates_real_service(&self) -> bool {
        true
    }
}

/// `LazyServiceInstantiator`.
#[derive(Clone)]
pub struct LazyServiceInstantiator {
    classes: Arc<ClassRegistry>,
}

impl LazyServiceInstantiator {
    /// `new LazyServiceInstantiator()`, over the classes PHP would load.
    pub fn new(classes: Arc<ClassRegistry>) -> Self {
        Self { classes }
    }
}

impl InstantiatorInterface for LazyServiceInstantiator {
    fn instantiate_proxy(
        &self,
        _container: &dyn ContainerInterface,
        definition: &Definition,
        id: &str,
        real_instantiator: RealInstantiator,
    ) -> Result<Value> {
        let dumper = LazyServiceDumper::new(self.classes.clone(), "");
        let Some(kind) = dumper.is_proxy_candidate(definition, Some(id))? else {
            return Err(Error::invalid_argument(format!(
                "Cannot instantiate lazy proxy for service \"{id}\"."
            )));
        };
        let creator = ServiceCreator::new(self.classes.clone());
        let class = definition.class().unwrap_or_default();
        let proxy_class = dumper.get_proxy_class(definition, kind == super::ProxyKind::Ghost)?;
        if kind == super::ProxyKind::Ghost || class.trim_start_matches('\\') == proxy_class {
            return creator.lazy_proxy(id, &proxy_class, real_instantiator);
        }
        let Some(code) = dumper.get_proxy_code(definition, Some(id))? else {
            return creator.lazy_proxy(id, &proxy_class, real_instantiator);
        };
        Ok(
            ServiceObject::lazy(code.class, code.ancestors, code.methods, real_instantiator)
                .into_value(),
        )
    }
}
