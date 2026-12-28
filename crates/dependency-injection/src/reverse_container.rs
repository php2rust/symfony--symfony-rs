//! Port of Symfony\Component\DependencyInjection\ReverseContainer.php.
//!
//! The closure upstream binds into the container's scope to search its
//! `$services` and `$privates` is
//! [`ContainerProtected::find_service_id`]. The service container is a
//! [`Container`], or a `service_container` value: a dumped container or a
//! shared `ContainerBuilder`, held as a service holds its container
//! ([`ServiceContainer`]). The reversible locator is any PSR-11 container, or a
//! `ServiceLocator` value; an error it returns that is not this crate's
//! [`Error`] keeps its message as an `ErrorKind::Other("Throwable")`.
//!
//! Upstream: symfony/dependency-injection ReverseContainer.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

use crate::container::{Container, SERVICE_CONTAINER};
use crate::container_builder::ServiceContainer;
use crate::container_interface::{ContainerProtected, InvalidBehavior};
use crate::exception::{Error, ErrorKind, Result};
use crate::service_locator::ServiceLocator;

/// The PHP class name.
pub const REVERSE_CONTAINER_CLASS: &str =
    "Symfony\\Component\\DependencyInjection\\ReverseContainer";

/// `$serviceContainer`.
#[derive(Clone)]
enum HeldContainer {
    Container(Arc<dyn ContainerProtected>),
    Service(Option<ServiceContainer>),
}

impl HeldContainer {
    fn get(&self) -> Result<Arc<dyn ContainerProtected>> {
        match self {
            Self::Container(container) => Ok(container.clone()),
            Self::Service(container) => container
                .as_ref()
                .and_then(ServiceContainer::upgrade)
                .ok_or_else(|| {
                    Error::new(
                        ErrorKind::Other("Error".to_owned()),
                        "The service container of the ReverseContainer is gone.",
                    )
                }),
        }
    }
}

/// `$reversibleLocator`.
#[derive(Clone)]
enum Locator {
    Psr(Arc<dyn psr_container::ContainerInterface>),
    Value(Value),
}

impl Locator {
    fn has(&self, id: &str) -> bool {
        match self {
            Self::Psr(locator) => locator.has(id.as_bytes()),
            Self::Value(value) => {
                crate::object::downcast::<ServiceLocator>(value).is_some_and(|l| l.has(id))
            }
        }
    }

    fn get(&self, id: &str) -> Result<Value> {
        match self {
            Self::Psr(locator) => locator.get(id.as_bytes()).map_err(|e| from_throwable(&e)),
            Self::Value(value) => match crate::object::downcast::<ServiceLocator>(value) {
                Some(locator) => locator.get(id),
                None => Err(Error::service_not_found(id, None, Vec::new(), None)),
            },
        }
    }
}

/// `ReverseContainer`: the id of a service object. A clone looks in the
/// same container.
#[derive(Clone)]
pub struct ReverseContainer {
    service_container: HeldContainer,
    reversible_locator: Locator,
    tag_name: String,
}

impl std::fmt::Debug for ReverseContainer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReverseContainer")
            .field("tag_name", &self.tag_name)
            .finish_non_exhaustive()
    }
}

fn from_throwable(e: &psr_container::Throwable) -> Error {
    let error: &(dyn std::error::Error + 'static) = &**e;
    match error.downcast_ref::<Error>() {
        Some(error) => error.clone(),
        None => Error::new(ErrorKind::Other("Throwable".to_owned()), e.to_string()),
    }
}

impl ReverseContainer {
    /// `new ReverseContainer($serviceContainer, $reversibleLocator,
    /// $tagName)`; the tag defaults to `container.reversible`.
    pub fn new(
        service_container: Arc<Container>,
        reversible_locator: Arc<dyn psr_container::ContainerInterface>,
        tag_name: Option<&str>,
    ) -> Self {
        Self {
            service_container: HeldContainer::Container(service_container),
            reversible_locator: Locator::Psr(reversible_locator),
            tag_name: tag_name.unwrap_or("container.reversible").to_owned(),
        }
    }

    /// `new ReverseContainer($serviceContainer, $reversibleLocator,
    /// $tagName)` with PHP values: the `service_container` object and a
    /// `ServiceLocator` object.
    pub fn from_values(
        service_container: &Value,
        reversible_locator: Value,
        tag_name: Option<&str>,
    ) -> Self {
        Self {
            service_container: HeldContainer::Service(ServiceContainer::from_value(
                service_container,
            )),
            reversible_locator: Locator::Value(reversible_locator),
            tag_name: tag_name.unwrap_or("container.reversible").to_owned(),
        }
    }

    /// `getId($service)`: the id of the object when it exists as a
    /// service. To be reversible, services need to be either public or be
    /// tagged with "container.reversible".
    pub fn get_id(&self, service: &Value) -> Option<String> {
        let container = self.service_container.get().ok()?;
        if container.to_value().identical(service) {
            return Some(SERVICE_CONTAINER.to_owned());
        }
        let id = container.find_service_id(service)?;
        if container.has(&id) || self.reversible_locator.has(&id) {
            return Some(id);
        }
        None
    }

    /// `getService($id)`.
    pub fn get_service(&self, id: &str) -> Result<Value> {
        if self.reversible_locator.has(id) {
            return self.reversible_locator.get(id);
        }
        let container = self.service_container.get()?;
        if container
            .get_removed_ids()
            .iter()
            .any(|removed| removed == id)
        {
            return Err(Error::service_not_found(
                id,
                None,
                Vec::new(),
                Some(format!(
                    "The \"{id}\" service is private and cannot be accessed by reference. You should either make it public, or tag it as \"{}\".",
                    self.tag_name
                )),
            ));
        }
        Ok(container
            .get(id, InvalidBehavior::Exception)?
            .unwrap_or(Value::Null))
    }
}

impl PhpObject for ReverseContainer {
    fn class(&self) -> &str {
        REVERSE_CONTAINER_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["getId".to_owned(), "getService".to_owned()]
    }

    /// `getId($service)` and `getService($id)`.
    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        let argument = arguments.first().cloned().unwrap_or_default();
        if name.eq_ignore_ascii_case("getId") {
            return Some(Ok(self.get_id(&argument).map_or(Value::Null, Value::from)));
        }
        if name.eq_ignore_ascii_case("getService") {
            let id = argument
                .to_php_string()
                .map_or_default(|s| s.to_string_lossy().into_owned());
            return Some(self.get_service(&id).map_err(|e| {
                php2rs_compatibility_tools::value::value::Thrown::new(
                    e.class(),
                    e.message(),
                    e.code(),
                )
            }));
        }
        None
    }
}

/// The constructor of `ReverseContainer` for a container's class
/// registry: `new ReverseContainer($serviceContainer,
/// $reversibleLocator, $tagName = 'container.reversible')`, the container
/// a `service_container` value and the locator a `ServiceLocator`. The
/// metadata the registry already has is kept.
pub fn register_classes(registry: &mut crate::class_metadata::ClassRegistry) {
    let class = registry.class(REVERSE_CONTAINER_CLASS).map_or_else(
        || crate::class_metadata::ClassMetadata::class(REVERSE_CONTAINER_CLASS),
        |c| (*c).clone(),
    );
    registry.add_class(class.with_constructor(|arguments| {
        let argument = |position: i64, name: &str| {
            arguments
                .get(&php2rs_compatibility_tools::value::Key::Int(position))
                .or_else(|| arguments.get(&php2rs_compatibility_tools::value::Key::from(name)))
                .cloned()
        };
        let tag_name = argument(2, "tagName")
            .and_then(|t| t.to_php_string())
            .map(|s| s.to_string_lossy().into_owned());
        Ok(Value::new_object(ReverseContainer::from_values(
            &argument(0, "serviceContainer").unwrap_or_default(),
            argument(1, "reversibleLocator").unwrap_or_default(),
            tag_name.as_deref(),
        )))
    }));
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::container::ContainerClass;
    use crate::service_locator::{LocatorEntry, ServiceLocator};
    use crate::service_object::ServiceObject;

    fn std_class() -> Value {
        ServiceObject::new("stdClass").into_value()
    }

    #[test]
    fn get_id_and_get_service() {
        let container = Container::from_class(
            None,
            ContainerClass {
                removed_ids: vec!["private".to_owned()],
                ..ContainerClass::default()
            },
        );
        let public = std_class();
        container.set("public", Some(public.clone())).unwrap();
        let tagged = container.store_private("tagged", std_class());
        let hidden = container.store_private("hidden", std_class());

        let locator = {
            let tagged = tagged.clone();
            ServiceLocator::new(vec![(
                "tagged".to_owned(),
                LocatorEntry::new(move |_| Ok(tagged.clone())),
            )])
        };
        let reverse = ReverseContainer::new(container.clone(), Arc::new(locator), None);

        assert_eq!(
            Some("service_container"),
            reverse.get_id(&container.to_value()).as_deref()
        );
        assert_eq!(Some("public"), reverse.get_id(&public).as_deref());
        assert_eq!(Some("tagged"), reverse.get_id(&tagged).as_deref());
        assert_eq!(None, reverse.get_id(&hidden));
        assert_eq!(None, reverse.get_id(&std_class()));

        assert!(reverse.get_service("tagged").unwrap().identical(&tagged));
        assert!(reverse.get_service("public").unwrap().identical(&public));
        let e = reverse.get_service("private").unwrap_err();
        assert!(e.is(&ErrorKind::ServiceNotFound));
        assert_eq!(
            "The \"private\" service is private and cannot be accessed by reference. You should either make it public, or tag it as \"container.reversible\".",
            e.message()
        );
    }
}
