//! Port of ServicesConfigurator.php: `$container->services()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/ServicesConfigurator.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::service_configurator::Base;
use super::{
    AliasConfigurator, DefaultsConfigurator, InlineServiceConfigurator, InstanceofConfigurator,
    PrototypeConfigurator, ReferenceConfigurator, ServiceConfigurator, StackConfigurator, invalid,
    process_value,
};
use crate::alias::Alias;
use crate::compiler::deep_clone::deep_clone;
use crate::container_builder::ContainerBuilder;
use crate::definition::Definition;
use crate::exception::{Error, ErrorKind, Result};
use crate::loader::{PhpFileLoader, SharedContainer, lock};
use crate::object::downcast;

pub(crate) struct Inner {
    pub(crate) container: SharedContainer,
    pub(crate) loader: Arc<PhpFileLoader>,
    defaults: Mutex<Definition>,
    path: Option<String>,
    anonymous_hash: String,
    anonymous_count: Arc<Mutex<i64>>,
}

/// `__destruct()`: `registerAliasesForSinglyImplementedInterfaces()`,
/// once no configurator holds the services configurator.
impl Drop for Inner {
    fn drop(&mut self) {
        if let Err(e) = self
            .loader
            .file_loader()
            .register_aliases_for_singly_implemented_interfaces()
        {
            self.loader.keep_destruct_error(e);
        }
    }
}

/// `ServicesConfigurator`.
#[derive(Clone)]
pub struct ServicesConfigurator(pub(crate) Arc<Inner>);

impl ServicesConfigurator {
    pub const FACTORY: &'static str = "services";

    /// `new ServicesConfigurator($container, $loader, $instanceof, $path,
    /// $anonymousCount)`: the loader's `$instanceof` is emptied.
    pub(crate) fn new(
        container: SharedContainer,
        loader: Arc<PhpFileLoader>,
        path: Option<&str>,
        anonymous_count: Arc<Mutex<i64>>,
    ) -> Result<Self> {
        let anonymous_hash = {
            let container = lock(&container);
            let project_dir = if container.has_parameter("kernel.project_dir") {
                match container.get_parameter("kernel.project_dir")? {
                    Value::String(s) => Some(String::from_utf8_lossy(s.as_bytes()).into_owned()),
                    _ => None,
                }
            } else {
                None
            };
            // hashing the path relative to the project keeps the ids
            // independent from where the project is
            let hashed = match path {
                Some(path) if !path.is_empty() && path != "0" => Value::from(
                    match project_dir.as_deref().and_then(|d| path.strip_prefix(d)) {
                        Some(relative) => relative,
                        None => path,
                    },
                ),
                _ => Value::Int(mt_rand()),
            };
            ContainerBuilder::hash(&hashed)
        };
        loader.file_loader().state().instanceof = PhpArray::new();

        Ok(Self(Arc::new(Inner {
            container,
            loader,
            defaults: Mutex::new(Definition::default()),
            path: path.map(str::to_string),
            anonymous_hash,
            anonymous_count,
        })))
    }

    fn defaults_definition(&self) -> MutexGuard<'_, Definition> {
        self.0
            .defaults
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn path(&self) -> Option<String> {
        self.0.path.clone()
    }

    /// `defaults()`: new defaults for the services that follow.
    pub fn defaults(&self) -> DefaultsConfigurator {
        let definition = Definition::default();
        *self.defaults_definition() = definition.clone();
        DefaultsConfigurator::new(self.clone(), definition, self.path())
    }

    /// `instanceof($fqcn)`.
    pub fn instanceof(&self, fqcn: &str) -> InstanceofConfigurator {
        let definition = Definition::child("");
        self.0
            .loader
            .file_loader()
            .state()
            .instanceof
            .insert(fqcn, definition.to_value());
        InstanceofConfigurator::new(self.clone(), definition, fqcn, self.path())
    }

    /// `set($id, $class)`: a service; `None` as id is an anonymous one.
    pub fn set(&self, id: Option<&str>, class: Option<&str>) -> Result<ServiceConfigurator> {
        let defaults = self.defaults_definition().clone();
        let definition = Definition::default();

        let id = match id {
            None => {
                let Some(class) = class.filter(|c| !c.is_empty() && *c != "0") else {
                    return Err(Error::new(
                        ErrorKind::Other("LogicException".into()),
                        "Anonymous services must have a class name.",
                    ));
                };
                let count = {
                    let mut count = self
                        .0
                        .anonymous_count
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    *count += 1;
                    *count
                };
                // preg_replace('/^.*\\\\/', '', $class)
                let short = class.rsplit_once('\\').map_or(class, |(_, s)| s);
                format!(".{count}_{short}~{}", self.0.anonymous_hash)
            }
            Some(id) => {
                definition.set_public(defaults.is_public());
                id.to_string()
            }
        };

        definition.set_autowired(defaults.is_autowired());
        definition.set_autoconfigured(defaults.is_autoconfigured());
        // deep clone, to avoid multiple process of the same instance in the passes
        let bindings = match deep_clone(&Value::Array(defaults.bindings()))? {
            Value::Array(a) => a,
            _ => PhpArray::new(),
        };
        definition.set_bindings(&bindings);
        definition.set_changes(Vec::new());

        let instanceof = self.0.loader.file_loader().state().instanceof.clone();
        let configurator = ServiceConfigurator::new(
            self.0.container.clone(),
            instanceof,
            true,
            Base::new(self.clone(), definition, Some(id), defaults.tags()),
            self.path(),
        );

        match class {
            Some(class) => configurator.class(Some(class)),
            None => Ok(configurator),
        }
    }

    /// `remove($id)`: removes a service or an alias.
    #[expect(
        clippy::return_self_not_must_use,
        reason = "removing is the point; the result only continues the chain"
    )]
    pub fn remove(&self, id: &str) -> Self {
        let mut container = lock(&self.0.container);
        container.remove_definition(id);
        container.remove_alias(id);
        self.clone()
    }

    /// `alias($id, $referencedId)`.
    pub fn alias(&self, id: &str, referenced_id: &str) -> Result<AliasConfigurator> {
        let reference = process_value(Value::from(referenced_id), true)?;
        let reference = reference.to_php_string().map_or_else(String::new, |s| {
            String::from_utf8_lossy(s.as_bytes()).into_owned()
        });
        let alias = Alias::new(reference, false);
        alias.set_public(self.defaults_definition().is_public());
        lock(&self.0.container).set_alias(id, alias.clone())?;

        Ok(AliasConfigurator::new(self.clone(), alias))
    }

    /// `load($namespace, $resource)`: registers the classes under
    /// `$resource` (a glob pattern) once the prototype is configured.
    pub fn load(&self, namespace: &str, resource: &str) -> PrototypeConfigurator {
        let defaults = self.defaults_definition().clone();
        PrototypeConfigurator::new(
            self.clone(),
            self.0.loader.clone(),
            &defaults,
            namespace,
            resource,
            true,
            self.path(),
        )
    }

    /// `get($id)`: the service as registered, to change it.
    pub fn get(&self, id: &str) -> Result<ServiceConfigurator> {
        let definition = lock(&self.0.container).get_definition(id)?;
        Ok(ServiceConfigurator::new(
            self.0.container.clone(),
            definition.instanceof_conditionals(),
            true,
            Base::new(
                self.clone(),
                definition,
                Some(id.to_string()),
                PhpArray::new(),
            ),
            None,
        ))
    }

    /// `stack($id, $services)`: a stack of decorators, each an
    /// `inline_service()` or a `service()`.
    pub fn stack(&self, id: &str, services: &PhpArray) -> Result<StackConfigurator> {
        let defaults = self.defaults_definition().clone();
        let mut list = PhpArray::new();
        for (i, service) in services.iter() {
            if let Some(inline) = InlineServiceConfigurator::from_value(service) {
                let Some(definition) = inline.definition_handle() else {
                    return Err(super::definition_taken("setInstanceofConditionals"));
                };
                let instanceof = self.0.loader.file_loader().state().instanceof.clone();
                definition.set_instanceof_conditionals(instanceof);
                let changes = definition.changes();
                let is_changed = |key: &str| changes.iter().any(|c| c == key);
                definition.set_autowired(if is_changed("autowired") {
                    definition.is_autowired()
                } else {
                    defaults.is_autowired()
                });
                definition.set_autoconfigured(if is_changed("autoconfigured") {
                    definition.is_autoconfigured()
                } else {
                    defaults.is_autoconfigured()
                });
                // array_merge($this->defaults->getBindings(), $definition->getBindings())
                let mut bindings = defaults.bindings();
                for (k, v) in definition.bindings().iter() {
                    bindings.insert(k.clone(), v.clone());
                }
                definition.set_bindings(&bindings);
                definition.set_changes(changes);
                list.insert(i.clone(), definition.to_value());
            } else if downcast::<ReferenceConfigurator>(service).is_some() {
                list.insert(i.clone(), service.clone());
            } else {
                // The configurators that are values are handled above.
                let given = service.debug_type();
                let index =
                    String::from_utf8_lossy(&symfony_config::php::key_bytes(i)).into_owned();
                return Err(invalid(format!(
                    "\"Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\ServicesConfigurator::stack()\" expects a list of definitions as returned by \"{}()\" or \"{}()\", \"{given}\" given at index \"{index}\" for service \"{id}\".",
                    InlineServiceConfigurator::FACTORY,
                    ReferenceConfigurator::FACTORY,
                )));
            }
        }

        let definition = {
            let service = self.set(Some(id), None)?.parent("")?.args(list)?;
            let service = service.tag("container.stack", PhpArray::new())?;
            service.current_definition()
        };

        Ok(StackConfigurator::new(self.clone(), definition))
    }
}

/// `mt_rand()`: any non-negative int; only the anonymous ids of a
/// configurator without a path use it.
fn mt_rand() -> i64 {
    use std::hash::{BuildHasher, RandomState};
    let n = RandomState::new().hash_one(std::time::SystemTime::now());
    i64::try_from(n >> 33).unwrap_or(0)
}
