//! Port of Symfony\Component\Runtime\GenericRuntime.php: the runtime that
//! resolves `array $context`, `array $argv`, `array $request` and
//! `RuntimeInterface` arguments, runs closures, and hands other types to
//! the runtime registered for them.
//!
//! `$_SERVER` and `$_ENV` are the `symfony-dotenv` [`Globals`] the runtime
//! is given (what the kernel reads too); `array $request` is
//! `symfony-http-foundation`'s globals (`$_GET`, `$_POST`, `$_FILES`; no
//! `$_SESSION` array). The `runtimes` option maps a type to a runtime
//! object; PHP's `Symfony\Runtime\<Type>Runtime` classes are the
//! `Symfony\Runtime\...` runtimes of upstream's `Internal/` directory,
//! which all register a [`SymfonyRuntime`]. `umask(0)` in debug mode is
//! not done (it changes the whole process).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/runtime GenericRuntime.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dotenv::Globals;
use symfony_http_foundation::php::with_globals;

use crate::closure_runner::ClosureRunner;
use crate::error_handler::{BasicErrorHandler, SymfonyErrorHandler};
use crate::resolver::{ClosureResolver, DebugClosureResolver};
use crate::runtime_interface::{
    AppCallable, Application, Argument, Parameter, ResolverInterface, RunnerClosure,
    RunnerInterface, RuntimeInterface, Throwable, filter_bool, is_thrown, throwable,
};
use crate::symfony_runtime::{self, SymfonyRuntime};

/// `GenericRuntime::class`.
pub const CLASS: &str = "Symfony\\Component\\Runtime\\GenericRuntime";

/// `RuntimeInterface::class`.
pub const RUNTIME_INTERFACE: &str = "Symfony\\Component\\Runtime\\RuntimeInterface";

/// The `error_handler` option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorHandlerOption {
    /// `BasicErrorHandler::class`.
    Basic,
    /// `SymfonyErrorHandler::class`.
    Symfony,
    /// `false`.
    Disabled,
}

/// The `project_dir_var` option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectDirVar {
    /// The variable's name.
    Name(String),
    /// `false`: the project directory is not exported.
    Disabled,
}

/// An entry of the `runtimes` option.
#[derive(Clone)]
pub enum RuntimeRef {
    /// The runtime that holds the option (`$this === $runtime`).
    This,
    /// Another runtime.
    Runtime(Arc<dyn Runtime>),
    /// `false`: no runtime for the type.
    Missing,
}

impl fmt::Debug for RuntimeRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::This => f.write_str("This"),
            Self::Runtime(runtime) => write!(f, "Runtime({})", runtime.class()),
            Self::Missing => f.write_str("Missing"),
        }
    }
}

/// The runtime options (`GenericRuntime`'s and `SymfonyRuntime`'s).
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub debug: Option<bool>,
    pub env: Option<String>,
    pub disable_dotenv: Option<bool>,
    pub project_dir: Option<String>,
    pub prod_envs: Option<Vec<String>>,
    pub dotenv_path: Option<String>,
    pub test_envs: Option<Vec<String>>,
    pub use_putenv: Option<bool>,
    pub runtimes: Option<Vec<(String, RuntimeRef)>>,
    pub error_handler: Option<ErrorHandlerOption>,
    pub env_var_name: Option<String>,
    pub debug_var_name: Option<String>,
    /// `string|false`.
    pub project_dir_var: Option<ProjectDirVar>,
    pub dotenv_overload: Option<bool>,
    pub dotenv_extra_paths: Option<Vec<String>>,
    pub worker_loop_max: Option<Value>,
}

/// What a runtime does for another one: the protected `getArgument()`
/// and `getRunner()`, by a runtime registered for a type.
pub trait Runtime: Send + Sync {
    /// `get_debug_type($this)`.
    fn class(&self) -> &str;

    /// `getArgument($parameter, $type)`.
    fn get_argument(
        &self,
        parameter: &Parameter,
        r#type: Option<&str>,
        function: &AppCallable,
    ) -> Result<Argument, Throwable>;

    /// `getRunner($application)`.
    fn get_runner(
        &self,
        application: Option<Application>,
    ) -> Result<Box<dyn RunnerInterface>, Throwable>;
}

/// `GenericRuntime`.
pub struct GenericRuntime {
    options: Mutex<Options>,
    globals: Arc<Mutex<Globals>>,
}

impl GenericRuntime {
    /// `new GenericRuntime($options)`, with `$_SERVER` and `$_ENV` in
    /// `globals`.
    pub fn new(mut options: Options, globals: Arc<Mutex<Globals>>) -> Self {
        options
            .env_var_name
            .get_or_insert_with(|| "APP_ENV".to_owned());
        let debug_key = options
            .debug_var_name
            .get_or_insert_with(|| "APP_DEBUG".to_owned())
            .clone();

        let debug = {
            let mut g = lock(&globals);
            let debug = match options.debug {
                Some(debug) => debug,
                None => match get(&g.server, &debug_key).or_else(|| get(&g.env, &debug_key)) {
                    None => true,
                    Some(Value::Bool(debug)) => debug,
                    Some(value) => filter_bool(Some(&value)),
                },
            };
            let flag = Value::from(if debug { "1" } else { "0" });
            g.server.insert(debug_key.as_str(), flag.clone());
            g.env.insert(debug_key.as_str(), flag);
            debug
        };

        match options.error_handler.unwrap_or(ErrorHandlerOption::Basic) {
            ErrorHandlerOption::Basic => BasicErrorHandler::register(debug),
            ErrorHandlerOption::Symfony => SymfonyErrorHandler::register(debug),
            ErrorHandlerOption::Disabled => {}
        }
        options.error_handler = Some(ErrorHandlerOption::Disabled);

        Self {
            options: Mutex::new(options),
            globals,
        }
    }

    /// The `$options` property.
    pub fn options(&self) -> Options {
        self.options
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn set_options(&self, options: Options) {
        *self.options.lock().unwrap_or_else(PoisonError::into_inner) = options;
    }

    /// `$_SERVER` and `$_ENV`.
    pub fn globals(&self) -> &Arc<Mutex<Globals>> {
        &self.globals
    }

    /// `$_SERVER[$this->options['debug_var_name']]`, as a condition.
    pub(crate) fn debug(&self) -> bool {
        let key = self.options().debug_var_name.unwrap_or_default();
        get(&lock(&self.globals).server, &key).is_some_and(|v| v.is_truthy())
    }

    /// `getArgument($parameter, $type)` for `this`, the runtime it is the
    /// parent of.
    pub fn get_argument_for(
        &self,
        this: &dyn Runtime,
        parameter: &Parameter,
        r#type: Option<&str>,
        function: &AppCallable,
    ) -> Result<Argument, Throwable> {
        if r#type == Some("array") {
            match parameter.name.as_str() {
                "context" => {
                    let g = lock(&self.globals);
                    let mut context = g.server.clone();
                    if !g.env.is_empty()
                        && get(&g.server, "PATH").is_none()
                        && get(&g.server, "Path").is_none()
                    {
                        for (key, value) in g.env.iter() {
                            if context.get(key).is_none() {
                                context.insert(key.clone(), value.clone());
                            }
                        }
                    }
                    return Ok(Argument::Array(context));
                }
                "argv" => {
                    let argv = get(&lock(&self.globals).server, "argv");
                    let argv = match argv {
                        Some(Value::Array(argv)) => argv,
                        _ => PhpArray::new(),
                    };
                    return Ok(Argument::Array(argv));
                }
                "request" => {
                    let mut request = PhpArray::new();
                    with_globals(|g| {
                        request.insert("query", Value::Array(g.get.clone()));
                        request.insert("body", Value::Array(g.post.clone()));
                        request.insert("files", Value::Array(g.files.clone()));
                    });
                    request.insert("session", Value::Array(PhpArray::new()));
                    return Ok(Argument::Array(request));
                }
                _ => {}
            }
        }

        if r#type == Some(RUNTIME_INTERFACE) {
            return Ok(Argument::Runtime);
        }

        let runtime = match r#type {
            Some(r#type) => self.get_runtime(r#type)?,
            None => None,
        };
        if let Some(runtime) = runtime {
            return runtime.get_argument(parameter, r#type, function);
        }

        Err(match r#type {
            None => throwable(
                "InvalidArgumentException",
                format!(
                    "Cannot resolve untyped argument \"${}\" in \"{}\" on line \"{}\": \"{}\" supports only typed arguments, or \"array $context\", \"array $argv\" and \"array $request\".",
                    parameter.name,
                    function.file,
                    function.line,
                    this.class()
                ),
            ),
            Some(r#type) => throwable(
                "InvalidArgumentException",
                format!(
                    "Cannot resolve argument \"{type} ${}\" in \"{}\" on line \"{}\": \"{}\" supports only arguments \"array $context\", \"array $argv\" and \"array $request\", or a runtime named \"Symfony\\Runtime\\{type}Runtime\".",
                    parameter.name,
                    function.file,
                    function.line,
                    this.class()
                ),
            ),
        })
    }

    /// `getRunner($application)` for `this`, the runtime it is the parent
    /// of.
    pub fn get_runner_for(
        &self,
        this: &dyn Runtime,
        application: Option<Application>,
    ) -> Result<Box<dyn RunnerInterface>, Throwable> {
        let application = application
            .unwrap_or_else(|| Application::Closure(RunnerClosure::new(|| Ok(Value::Int(0)))));

        let closure = match application {
            Application::Runner(runner) => return Ok(runner),
            Application::Closure(closure) => closure,
            other => {
                let (class, types) = match &other {
                    Application::Kernel(_) => (
                        symfony_runtime::HTTP_KERNEL_INTERFACE.to_owned(),
                        vec![symfony_runtime::HTTP_KERNEL_INTERFACE.to_owned()],
                    ),
                    Application::Response(_) => (
                        symfony_runtime::RESPONSE.to_owned(),
                        vec![symfony_runtime::RESPONSE.to_owned()],
                    ),
                    Application::Object { class, types, .. } => {
                        let mut all = vec![class.clone()];
                        all.extend(types.iter().cloned());
                        (class.clone(), all)
                    }
                    Application::Runner(_) | Application::Closure(_) => {
                        unreachable!("handled above")
                    }
                };
                for r#type in &types {
                    if let Some(runtime) = self.get_runtime(r#type)? {
                        return runtime.get_runner(Some(other));
                    }
                }
                return Err(throwable(
                    "LogicException",
                    format!(
                        "\"{}\" doesn't know how to handle apps of type \"{class}\".",
                        this.class()
                    ),
                ));
            }
        };

        if self.debug() && closure.required_parameters > 0 {
            return Err(throwable(
                "ArgumentCountError",
                format!(
                    "Zero argument should be required by the runner callable, but at least one is in \"{}\" on line \"{}.",
                    closure.file, closure.line
                ),
            ));
        }

        Ok(Box::new(ClosureRunner::new(closure)))
    }

    /// `getRuntime($type)`.
    fn get_runtime(&self, r#type: &str) -> Result<Option<Arc<dyn Runtime>>, Throwable> {
        let found = {
            let options = self.options.lock().unwrap_or_else(PoisonError::into_inner);
            options
                .runtimes
                .as_ref()
                .and_then(|runtimes| runtimes.iter().find(|(t, _)| t == r#type))
                .map(|(_, runtime)| runtime.clone())
        };
        match found {
            Some(RuntimeRef::Runtime(runtime)) => Ok(Some(runtime)),
            Some(RuntimeRef::This | RuntimeRef::Missing) => Ok(None),
            None if symfony_runtime::INTERNAL_RUNTIMES.contains(&r#type) => {
                Ok(Some(SymfonyRuntime::register(self)?))
            }
            None => {
                self.options
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .runtimes
                    .get_or_insert_with(Vec::new)
                    .push((r#type.to_owned(), RuntimeRef::Missing));
                Ok(None)
            }
        }
    }
}

impl Runtime for GenericRuntime {
    fn class(&self) -> &str {
        CLASS
    }

    fn get_argument(
        &self,
        parameter: &Parameter,
        r#type: Option<&str>,
        function: &AppCallable,
    ) -> Result<Argument, Throwable> {
        self.get_argument_for(self, parameter, r#type, function)
    }

    fn get_runner(
        &self,
        application: Option<Application>,
    ) -> Result<Box<dyn RunnerInterface>, Throwable> {
        self.get_runner_for(self, application)
    }
}

impl RuntimeInterface for GenericRuntime {
    fn get_resolver(self: Arc<Self>, callable: AppCallable) -> Box<dyn ResolverInterface> {
        let debug = self.debug();
        resolver(self, debug, callable)
    }

    fn get_runner(
        &self,
        application: Option<Application>,
    ) -> Result<Box<dyn RunnerInterface>, Throwable> {
        Runtime::get_runner(self, application)
    }
}

/// `getResolver($callable)`: the arguments are resolved by `runtime` when
/// `resolve()` is called; a missing optional argument ends the list.
pub(crate) fn resolver(
    runtime: Arc<dyn Runtime>,
    debug: bool,
    callable: AppCallable,
) -> Box<dyn ResolverInterface> {
    let function = callable.clone();
    let arguments = move || {
        let mut arguments = Vec::new();
        for parameter in &function.parameters {
            match runtime.get_argument(parameter, parameter.r#type.as_deref(), &function) {
                Ok(argument) => arguments.push(argument),
                Err(e) if is_thrown(&e, "InvalidArgumentException") => {
                    if !parameter.optional {
                        return Err(e);
                    }
                    break;
                }
                Err(e) => return Err(e),
            }
        }
        Ok(arguments)
    };
    if debug {
        Box::new(DebugClosureResolver::new(callable, arguments))
    } else {
        Box::new(ClosureResolver::new(callable, arguments))
    }
}

/// The globals, locked.
pub(crate) fn lock(globals: &Mutex<Globals>) -> MutexGuard<'_, Globals> {
    globals.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `$array[$key] ?? null`.
pub(crate) fn get(array: &PhpArray, key: &str) -> Option<Value> {
    array.get(&Key::from(key)).filter(|v| !v.is_null()).cloned()
}
