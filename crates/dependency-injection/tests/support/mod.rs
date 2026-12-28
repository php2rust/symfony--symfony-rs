//! Shared test helpers.
//!
//! `compile()` is `ContainerBuilder::compile()` with every default pass.
//!
//! Upstream: none
#![allow(dead_code)]

use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_dependency_injection::container_builder::EnvVarResolver;
use php2rs_rustfony_dependency_injection::env_var_processor_interface::EnvVarProcessorInterface;
use php2rs_rustfony_dependency_injection::parameter_bag::ParameterBag;
use php2rs_rustfony_dependency_injection::{
    ContainerBuilder, ContainerInterface, EnvVarProcessor, Error, InvalidBehavior, Result,
};
use symfony_dotenv::Globals;

/// `$container->compile($resolveEnvPlaceholders)` with the ported passes.
pub fn compile(container: &mut ContainerBuilder, resolve_env_placeholders: bool) -> Result<()> {
    container.compile(resolve_env_placeholders)
}

/// The builder's parameters, as the container `EnvVarProcessor` reads
/// `env(NAME)` defaults and `resolve:` parameters from.
struct Parameters(Mutex<ParameterBag>);

impl ContainerInterface for Parameters {
    fn set(&self, _id: &str, _service: Option<Value>) -> Result<()> {
        Ok(())
    }

    fn get(&self, id: &str, _invalid_behavior: InvalidBehavior) -> Result<Option<Value>> {
        Err(Error::service_not_found(id, None, Vec::new(), None))
    }

    fn has(&self, _id: &str) -> bool {
        false
    }

    fn initialized(&self, _id: &str) -> bool {
        false
    }

    fn get_parameter(&self, name: &str) -> Result<Value> {
        self.0.lock().unwrap().get(name)
    }

    fn has_parameter(&self, name: &str) -> bool {
        self.0.lock().unwrap().has(name)
    }

    fn set_parameter(&self, name: &str, value: Value) -> Result<()> {
        self.0.lock().unwrap().set(name, value)
    }
}

/// `Container::getEnv()`'s default `EnvVarProcessor`, reading
/// `getenv()` from its own `Globals` (`putenv()` writes there) in place
/// of the process environment.
#[derive(Default)]
pub struct EnvProcessor {
    globals: Arc<Mutex<Globals>>,
}

impl EnvProcessor {
    pub fn new() -> Self {
        Self {
            globals: Arc::new(Mutex::new(Globals::new())),
        }
    }

    /// `putenv($setting)`.
    pub fn putenv(&self, setting: &str) {
        self.globals.lock().unwrap().putenv(setting.as_bytes());
    }

    /// `$_ENV[$name] = $value`.
    pub fn set_env(&self, name: &str, value: &str) {
        self.globals
            .lock()
            .unwrap()
            .env
            .insert(name, Value::from(value));
    }

    /// `$_SERVER[$name] = $value`.
    pub fn set_server(&self, name: &str, value: &str) {
        self.globals
            .lock()
            .unwrap()
            .server
            .insert(name, Value::from(value));
    }
}

impl EnvVarResolver for EnvProcessor {
    fn get_env(
        &self,
        prefix: &str,
        name: &str,
        parameters: &ParameterBag,
        get_env: &mut dyn FnMut(&str) -> Result<Value>,
    ) -> Result<Value> {
        let container = Arc::new(Parameters(Mutex::new(parameters.clone())));
        let processor =
            EnvVarProcessor::new(container.clone(), None).with_globals(self.globals.clone());
        let get_env = RefCell::new(get_env);
        // `Container::getEnv()`: a name without a prefix is a `string:` one.
        let prefix = if prefix.is_empty() { "string" } else { prefix };
        let result = processor.get_env(prefix, name, &|n| (get_env.borrow_mut())(n));
        // The placeholders the copy made are the builder's bag's own.
        parameters.merge_env_placeholders(&container.0.lock().unwrap());
        result
    }
}
