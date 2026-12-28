//! Port of Symfony\Bundle\FrameworkBundle\Test\TestContainer.php: the
//! container tests get from `KernelTestCase::getContainer()`, which gives
//! access to both public and private services.
//!
//! The container is a PHP object value (the `test.service_container`
//! service): its methods are called by name, or through
//! [`TestContainer`]'s own. It reaches the kernel's container through the
//! kernel's `getContainer()`, and that container's `$privates` and
//! `$factories` through
//! [`ContainerProtected`](symfony_dependency_injection::container_interface::ContainerProtected),
//! as upstream's subclass of `Container` reaches them in another
//! instance.
//!
//! `clone $service` of a kept service is its
//! [`PhpObject::deep_clone`](php2rs_compatibility_tools::value::value::PhpObject): the services the
//! components tag have one that copies their recorded state only.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Test/TestContainer.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::deep_clone::deep_clone;
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::container_builder::container_of;
use symfony_dependency_injection::container_interface::{ContainerProtected, InvalidBehavior};
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::service_object::call_method;
use symfony_dependency_injection::{Error, Result};

/// `Symfony\Bundle\FrameworkBundle\Test\TestContainer`.
pub const TEST_CONTAINER: &str = "Symfony\\Bundle\\FrameworkBundle\\Test\\TestContainer";

/// The classes and interfaces a `TestContainer` is an instance of.
const PARENTS: [&str; 6] = [
    TEST_CONTAINER,
    "Symfony\\Component\\DependencyInjection\\Container",
    "Symfony\\Component\\DependencyInjection\\ContainerInterface",
    "Psr\\Container\\ContainerInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
    "Symfony\\Component\\DependencyInjection\\TaggedContainerInterface",
];

/// `class TestContainer extends Container`.
#[derive(Debug)]
pub struct TestContainer {
    /// `$kernel`.
    kernel: Value,
    /// `$privateServicesLocatorId`.
    private_services_locator_id: String,
    /// `$renamedIds`.
    renamed_ids: PhpArray,
    /// `$nonSharedServices`.
    non_shared_services: PhpArray,
    /// `$keptServices`.
    kept_services: Value,
    /// `$stateMethods`.
    state_methods: PhpArray,
    /// `$privateServiceIds`.
    private_service_ids: PhpArray,
    /// `$keptState`.
    kept_state: Mutex<PhpArray>,
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

impl TestContainer {
    /// `new TestContainer($kernel, $privateServicesLocatorId, $renamedIds,
    /// $nonSharedServices, $keptServices, $stateMethods,
    /// $privateServiceIds)`.
    pub fn new(
        kernel: Value,
        private_services_locator_id: &str,
        renamed_ids: PhpArray,
        non_shared_services: PhpArray,
        kept_services: Value,
        state_methods: PhpArray,
        private_service_ids: PhpArray,
    ) -> Self {
        Self {
            kernel,
            private_services_locator_id: private_services_locator_id.to_owned(),
            renamed_ids,
            non_shared_services,
            kept_services,
            state_methods,
            private_service_ids,
            kept_state: Mutex::default(),
        }
    }

    /// The container a `TestContainer` value is, if it is one.
    pub fn from_value(value: &Value) -> Option<&Self> {
        match value {
            Value::Object(object) => object.downcast_ref::<Self>(),
            _ => None,
        }
    }

    /// `getPublicContainer()`: the kernel's container (the kernel's
    /// `getContainer()` throws on a kernel that is not booted).
    fn get_public_container(&self) -> Result<Arc<dyn ContainerProtected>> {
        let container = call_method(&self.kernel, "getContainer", &[])?;
        container_of(&container).ok_or_else(|| {
            Error::logic(
                "Cannot access the container on a non-booted kernel. Did you forget to boot it?",
            )
        })
    }

    /// `getPrivateContainer()`: the private services locator.
    fn get_private_container(&self) -> Result<Value> {
        Ok(self
            .get_public_container()?
            .get(
                &self.private_services_locator_id,
                InvalidBehavior::Exception,
            )?
            .unwrap_or_default())
    }

    /// `$this->getPrivateContainer()->has($id)`.
    fn private_has(&self, id: &str) -> Result<bool> {
        let private = self.get_private_container()?;
        Ok(call_method(&private, "has", &[Value::from(id)])?.is_truthy())
    }

    /// `compile()`.
    pub fn compile(&self) -> Result<()> {
        self.get_public_container()?.compile()
    }

    /// `isCompiled()`.
    pub fn is_compiled(&self) -> Result<bool> {
        Ok(self.get_public_container()?.is_compiled())
    }

    /// `getParameter($name)`.
    pub fn get_parameter(&self, name: &str) -> Result<Value> {
        self.get_public_container()?.get_parameter(name)
    }

    /// `hasParameter($name)`.
    pub fn has_parameter(&self, name: &str) -> Result<bool> {
        Ok(self.get_public_container()?.has_parameter(name))
    }

    /// `setParameter($name, $value)`.
    pub fn set_parameter(&self, name: &str, value: Value) -> Result<()> {
        self.get_public_container()?.set_parameter(name, value)
    }

    /// `set($id, $service)`.
    pub fn set(&self, id: &str, service: Value) -> Result<()> {
        let container = self.get_public_container()?;
        let renamed_id = self
            .renamed_ids
            .get(&Key::from(id))
            .map_or_else(|| id.to_owned(), text);

        if self
            .non_shared_services
            .get(&Key::from(renamed_id.as_str()))
            .is_some()
        {
            if Closure::from_value(&service).is_none() {
                return Err(Error::invalid_argument(format!(
                    "The \"{id}\" service is non-shared and must be replaced by a closure that should act as a factory."
                )));
            }
            container.set_factory(&renamed_id, service);

            return Ok(());
        }

        if !self.private_has(&renamed_id)? {
            container.set(
                &renamed_id,
                Some(service).filter(|s| !matches!(s, Value::Null)),
            )
        } else if container.has_private(&renamed_id) {
            Err(Error::invalid_argument(format!(
                "The \"{id}\" service is already initialized, you cannot replace it."
            )))
        } else {
            container.set_private(&renamed_id, Some(service));
            Ok(())
        }
    }

    /// `has($id)`.
    pub fn has(&self, id: &str) -> Result<bool> {
        Ok(self.get_public_container()?.has(id) || self.private_has(id)?)
    }

    /// `get($id, $invalidBehavior)`.
    pub fn get(&self, id: &str, invalid_behavior: InvalidBehavior) -> Result<Option<Value>> {
        if self.private_has(id)? {
            let private = self.get_private_container()?;
            let service = call_method(&private, "get", &[Value::from(id)])?;
            return Ok(Some(service).filter(|s| !matches!(s, Value::Null)));
        }
        self.get_public_container()?.get(id, invalid_behavior)
    }

    /// `initialized($id)`.
    pub fn initialized(&self, id: &str) -> Result<bool> {
        let container = self.get_public_container()?;

        let Some(target) = self.private_service_ids.get(&Key::from(id)) else {
            return Ok(container.initialized(id));
        };
        let id = text(target);

        Ok(id != "service_container" && (container.initialized(&id) || container.has_private(&id)))
    }

    /// `reset()`: the call is ignored.
    #[expect(clippy::unused_self, reason = "upstream's method ignores the call")]
    pub fn reset(&self) {}

    /// `getServiceIds()`.
    pub fn get_service_ids(&self) -> Result<Vec<String>> {
        Ok(self.get_public_container()?.get_service_ids())
    }

    /// `getRemovedIds()`.
    pub fn get_removed_ids(&self) -> Result<Vec<String>> {
        Ok(self.get_public_container()?.get_removed_ids())
    }

    fn kept_state(&self) -> MutexGuard<'_, PhpArray> {
        self.kept_state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `foreach ($this->keptServices as $id => $service)`.
    fn kept_services(&self) -> Result<Vec<(Key, Value)>> {
        if let Some(services) = downcast::<RewindableGenerator>(&self.kept_services) {
            return services
                .get_iterator()
                .map(|service| {
                    let (id, service) = service?;
                    Ok((
                        Key::from_value(&id).unwrap_or_else(|| Key::from("")),
                        service,
                    ))
                })
                .collect();
        }
        Ok(self
            .kept_services
            .as_array()
            .into_iter()
            .flat_map(PhpArray::iter)
            .map(|(id, service)| (id.clone(), service.clone()))
            .collect())
    }

    /// `keepState()`: keeps a copy of the services tagged
    /// `kernel.test_state` with `keep`, before the kernel resets them;
    /// the copies kept so far, by service id.
    ///
    /// # Errors
    ///
    /// A service cannot be made or cloned.
    pub fn keep_state(&self) -> Result<PhpArray> {
        for (id, service) in self.kept_services()? {
            let copy = deep_clone(&service).map_err(|_| {
                crate::php_error(format!(
                    "Trying to clone an uncloneable object of class {}",
                    service.debug_type()
                ))
            })?;
            let mut state = self.kept_state();
            let mut copies = state
                .get(&id)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            // a list, so there is always a next index
            let _ = copies.push(copy);
            state.insert(id, Value::Array(copies));
        }

        Ok(self.kept_state().clone())
    }

    /// `keepStateBeforeReset($shutdown)`: `keepState()` when the services
    /// resetter runs, unless the container is being shut down.
    ///
    /// # Errors
    ///
    /// As [`Self::keep_state`].
    pub fn keep_state_before_reset(&self, shutdown: bool) -> Result<()> {
        if !shutdown {
            self.keep_state()?;
        }
        Ok(())
    }

    /// `setKeptState($state)`: the copies kept by the container that the
    /// kernel used before it rebooted.
    pub fn set_kept_state(&self, state: PhpArray) {
        *self.kept_state() = state;
    }

    /// `getKeptState($id)`: the copies of a service kept before the kernel
    /// reset it, the oldest first.
    pub fn get_kept_state(&self, id: &str) -> Vec<Value> {
        self.kept_state()
            .get(&Key::from(id))
            .and_then(Value::as_array)
            .map_or_default(|copies| copies.iter().map(|(_, copy)| copy.clone()).collect())
    }

    /// `resetState()`: calls the methods given by the `kernel.test_state`
    /// tag, so that the next test starts from a clean state.
    ///
    /// # Errors
    ///
    /// What making a service or its method throws.
    pub fn reset_state(&self) -> Result<()> {
        for (id, methods) in self.state_methods.iter() {
            let id = text(&id.to_value());
            if !self.has(&id)? {
                continue;
            }

            let service = self
                .get(&id, InvalidBehavior::Exception)?
                .unwrap_or_default();

            for (_, method) in methods.as_array().into_iter().flat_map(PhpArray::iter) {
                call_method(&service, &text(method), &[])?;
            }
        }
        Ok(())
    }

    fn call(&self, name: &str, arguments: &[Value]) -> Result<Value> {
        let argument = |i: usize| arguments.get(i).cloned().unwrap_or_default();
        let id = text(&argument(0));
        Ok(match name.to_ascii_lowercase().as_str() {
            "compile" => {
                self.compile()?;
                Value::Null
            }
            "iscompiled" => Value::Bool(self.is_compiled()?),
            "getparameter" => self.get_parameter(&id)?,
            "hasparameter" => Value::Bool(self.has_parameter(&id)?),
            "setparameter" => {
                self.set_parameter(&id, argument(1))?;
                Value::Null
            }
            "set" => {
                self.set(&id, argument(1))?;
                Value::Null
            }
            "has" => Value::Bool(self.has(&id)?),
            "get" => {
                let behavior = match arguments.get(1) {
                    Some(Value::Int(i)) => {
                        InvalidBehavior::from_int(*i).unwrap_or(InvalidBehavior::Exception)
                    }
                    _ => InvalidBehavior::Exception,
                };
                self.get(&id, behavior)?.unwrap_or_default()
            }
            "initialized" => Value::Bool(self.initialized(&id)?),
            "reset" => {
                self.reset();
                Value::Null
            }
            "getserviceids" => Value::Array(PhpArray::list(
                self.get_service_ids()?.into_iter().map(Value::from),
            )),
            "getremovedids" => {
                let mut ids = PhpArray::new();
                for id in self.get_removed_ids()? {
                    ids.insert(Key::from(id.as_str()), Value::Bool(true));
                }
                Value::Array(ids)
            }
            "keepstate" => Value::Array(self.keep_state()?),
            "keepstatebeforereset" => {
                self.keep_state_before_reset(argument(0).is_truthy())?;
                Value::Null
            }
            "setkeptstate" => {
                self.set_kept_state(argument(0).as_array().cloned().unwrap_or_default());
                Value::Null
            }
            "getkeptstate" => Value::Array(PhpArray::list(self.get_kept_state(&id))),
            "resetstate" => {
                self.reset_state()?;
                Value::Null
            }
            _ => {
                return Err(crate::php_error(format!(
                    "Call to undefined method {TEST_CONTAINER}::{name}()"
                )));
            }
        })
    }
}

impl PhpObject for TestContainer {
    fn class(&self) -> &str {
        TEST_CONTAINER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        PARENTS.iter().any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        [
            "compile",
            "isCompiled",
            "getParameter",
            "hasParameter",
            "setParameter",
            "set",
            "has",
            "get",
            "initialized",
            "reset",
            "getServiceIds",
            "getRemovedIds",
            "keepState",
            "keepStateBeforeReset",
            "setKeptState",
            "getKeptState",
            "resetState",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        Some(
            self.call(name, arguments)
                .map_err(|e| Thrown::new(e.class(), e.message(), e.code())),
        )
    }
}

/// Registers `TestContainer`'s constructor in `registry` (over its
/// recorded metadata, if any).
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(TEST_CONTAINER)
        .map_or_else(
            || {
                ClassMetadata::class(TEST_CONTAINER)
                    .with_parent("Symfony\\Component\\DependencyInjection\\Container")
            },
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let argument = |i: i64, name: &str| {
                arguments
                    .get(&Key::Int(i))
                    .or_else(|| arguments.get(&Key::from(name)))
                    .cloned()
            };
            let array = |i: i64, name: &str| match argument(i, name) {
                Some(Value::Array(array)) => array,
                _ => PhpArray::new(),
            };
            Ok(Value::new_object(TestContainer::new(
                argument(0, "kernel").unwrap_or_default(),
                &argument(1, "privateServicesLocatorId").map_or_else(String::new, |v| text(&v)),
                array(2, "renamedIds"),
                array(3, "nonSharedServices"),
                argument(4, "keptServices").unwrap_or_default(),
                array(5, "stateMethods"),
                array(6, "privateServiceIds"),
            )))
        });
    registry.add_class(class);
}
