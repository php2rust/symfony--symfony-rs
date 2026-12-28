//! Port of Symfony\Component\Runtime\SymfonyRuntime.php: the runtime of
//! Symfony applications. It reads `--env` and `--no-debug` from the
//! command line, loads the `.env` files, resolves `Request`,
//! `InputInterface` and `RawInputInterface` arguments, and runs kernels
//! (with `HttpKernelRunner`, or `FrankenPhpWorkerRunner` in a `FrankenPHP`
//! worker) and responses.
//!
//! As in [`crate::generic_runtime`], `$_SERVER` and `$_ENV` are the
//! `symfony-dotenv` [`Globals`] given; `PHP_SAPI` is
//! `symfony-http-foundation`'s `Output::sapi`; `register_argc_argv` is
//! off on web SAPIs (php.ini-production). An anonymous subclass that
//! overrides `resolveType()` is a [`SymfonyRuntimeSubclass`]. Console
//! applications and commands (`Application`, `Command`, `OutputInterface`)
//! and `set_time_limit()` are not ported; `getRunner()` does not make a
//! [`ConsoleApplicationRunner`](crate::console_application_runner::ConsoleApplicationRunner) yet.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/runtime SymfonyRuntime.php Internal/MissingDotenv.php Internal/HttpFoundation/RequestRuntime.php Internal/HttpFoundation/ResponseRuntime.php Internal/HttpKernel/HttpKernelInterfaceRuntime.php Internal/Console/ApplicationRuntime.php Internal/Console/Command/CommandRuntime.php Internal/Console/Input/InputInterfaceRuntime.php Internal/Console/Output/OutputInterfaceRuntime.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use symfony_console::input::input::Input;
use symfony_dotenv::{Dotenv, Globals};
use symfony_http_foundation::php::with_output;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::frankenphp_worker_runner::{FrankenPhpWorkerRunner, WorkerApplication};
use crate::generic_runtime::{
    ErrorHandlerOption, GenericRuntime, Options, ProjectDirVar, Runtime, RuntimeRef, get, lock,
    resolver,
};
use crate::http_kernel_runner::HttpKernelRunner;
use crate::response_runner::ResponseRunner;
use crate::runtime_interface::{
    AppCallable, Application, Argument, Parameter, ResolverInterface, RunnerInterface,
    RuntimeInterface, Throwable, filter_bool, filter_int, get_debug_type, throwable,
};

/// `SymfonyRuntime::class`.
pub const CLASS: &str = "Symfony\\Component\\Runtime\\SymfonyRuntime";
/// `HttpKernelInterface::class`.
pub const HTTP_KERNEL_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\HttpKernelInterface";
/// `Request::class`.
pub const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";
/// `Response::class`.
pub const RESPONSE: &str = "Symfony\\Component\\HttpFoundation\\Response";
/// `Application::class` (Console).
pub const APPLICATION: &str = "Symfony\\Component\\Console\\Application";
/// `Command::class`.
pub const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";
/// `InputInterface::class`.
pub const INPUT_INTERFACE: &str = "Symfony\\Component\\Console\\Input\\InputInterface";
/// `RawInputInterface::class`.
pub const RAW_INPUT_INTERFACE: &str = "Symfony\\Component\\Console\\Input\\RawInputInterface";
/// `OutputInterface::class`.
pub const OUTPUT_INTERFACE: &str = "Symfony\\Component\\Console\\Output\\OutputInterface";

/// The types with a `Symfony\Runtime\<Type>Runtime` class (upstream's
/// `Internal/` runtimes, which register a `SymfonyRuntime`).
pub const INTERNAL_RUNTIMES: [&str; 7] = [
    APPLICATION,
    COMMAND,
    INPUT_INTERFACE,
    OUTPUT_INTERFACE,
    REQUEST,
    RESPONSE,
    HTTP_KERNEL_INTERFACE,
];

/// The types `register()` maps to the new runtime.
const REGISTERED_TYPES: [&str; 8] = [
    HTTP_KERNEL_INTERFACE,
    REQUEST,
    RESPONSE,
    APPLICATION,
    COMMAND,
    INPUT_INTERFACE,
    RAW_INPUT_INTERFACE,
    OUTPUT_INTERFACE,
];

/// An anonymous `class extends SymfonyRuntime` that overrides the
/// protected `resolveType()`.
pub trait SymfonyRuntimeSubclass: Send + Sync {
    /// `get_debug_type($this)`.
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Runtime\\SymfonyRuntime@anonymous"
    }

    /// `resolveType($type)`: an instance for the type, or `None` to
    /// delegate to the default resolver.
    fn resolve_type(
        &self,
        runtime: &SymfonyRuntime,
        r#type: &str,
    ) -> Result<Option<Argument>, Throwable> {
        runtime.resolve_type(r#type)
    }
}

/// `SymfonyRuntime`.
pub struct SymfonyRuntime {
    parent: GenericRuntime,
    input: Mutex<Option<Handle<Input>>>,
    request: Mutex<Option<RequestHandle>>,
    subclass: Option<Box<dyn SymfonyRuntimeSubclass>>,
}

impl SymfonyRuntime {
    /// `new SymfonyRuntime($options)`, with `$_SERVER` and `$_ENV` in
    /// `globals`.
    pub fn new(options: Options, globals: Arc<Mutex<Globals>>) -> Result<Self, Throwable> {
        Self::construct(options, globals, None)
    }

    /// `new class extends SymfonyRuntime {...}`.
    pub fn with_subclass(
        options: Options,
        globals: Arc<Mutex<Globals>>,
        subclass: Box<dyn SymfonyRuntimeSubclass>,
    ) -> Result<Self, Throwable> {
        Self::construct(options, globals, Some(subclass))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "upstream's constructor, step by step"
    )]
    fn construct(
        mut options: Options,
        globals: Arc<Mutex<Globals>>,
        subclass: Option<Box<dyn SymfonyRuntimeSubclass>>,
    ) -> Result<Self, Throwable> {
        let env_key = options
            .env_var_name
            .get_or_insert_with(|| "APP_ENV".to_owned())
            .clone();
        let debug_key = options
            .debug_var_name
            .get_or_insert_with(|| "APP_DEBUG".to_owned())
            .clone();
        let cli = is_cli_sapi();
        let mut input = None;

        {
            let mut g = lock(&globals);
            if get(&g.server, "argv").is_some() && get(&g.server, "QUERY_STRING").is_some() && !cli
            {
                // register_argc_argv=On is too risky in web servers
                g.server.insert("argv", Value::Array(PhpArray::new()));
                g.server.insert("argc", Value::Int(0));
            }

            if let Some(env) = &options.env {
                g.server.insert(env_key.as_str(), Value::from(env.as_str()));
            } else if get(&g.server, "argv").is_some()
                && (cli || get(&g.server, "QUERY_STRING").is_none())
            {
                input = Some(read_input(&options, &mut g)?);
            }

            let project_dir_var = match options.project_dir_var.clone() {
                None => Some("APP_PROJECT_DIR".to_owned()),
                Some(ProjectDirVar::Name(name)) => Some(name),
                Some(ProjectDirVar::Disabled) => None,
            };
            if let (Some(project_dir), Some(var)) = (&options.project_dir, &project_dir_var) {
                g.server
                    .insert(var.as_str(), Value::from(project_dir.as_str()));
                g.env
                    .insert(var.as_str(), Value::from(project_dir.as_str()));
                if options.use_putenv.unwrap_or(false) {
                    g.putenv(format!("{var}={project_dir}").as_bytes());
                }
            }

            let prod_envs = options
                .prod_envs
                .clone()
                .unwrap_or_else(|| vec!["prod".to_owned()]);
            if !options.disable_dotenv.unwrap_or(false)
                && let Some(project_dir) = options.project_dir.clone()
            {
                let override_existing_vars = options.dotenv_overload.unwrap_or(false);
                let prod: Vec<&str> = prod_envs.iter().map(String::as_str).collect();
                let mut dotenv = Dotenv::with_keys(&env_key, &debug_key)
                    .set_prod_envs(&prod)
                    .use_putenv(options.use_putenv.unwrap_or(false));
                let test_envs = options
                    .test_envs
                    .clone()
                    .unwrap_or_else(|| vec!["test".to_owned()]);
                let test: Vec<&str> = test_envs.iter().map(String::as_str).collect();
                let path = format!(
                    "{project_dir}/{}",
                    options.dotenv_path.as_deref().unwrap_or(".env")
                );
                dotenv
                    .boot_env(&mut g, &path, "dev", &test, override_existing_vars)
                    .map_err(|e| Arc::new(e) as Throwable)?;

                if let Some(extra) = options
                    .dotenv_extra_paths
                    .as_mut()
                    .filter(|p| !p.is_empty())
                {
                    *extra = extra
                        .iter()
                        .map(|path| format!("{project_dir}/{path}"))
                        .collect();
                    let paths: Vec<&str> = extra.iter().map(String::as_str).collect();
                    if override_existing_vars {
                        dotenv.overload(&mut g, &paths)
                    } else {
                        dotenv.load(&mut g, &paths)
                    }
                    .map_err(|e| Arc::new(e) as Throwable)?;
                }

                if let Some(input) = &input
                    && override_existing_vars
                {
                    let env = get(&g.server, &env_key).unwrap_or_default();
                    let given =
                        input.with(|i| i.get_parameter_option(&["--env", "-e"], env.clone(), true));
                    if given != env {
                        return Err(throwable(
                            "LogicException",
                            format!(
                                "Cannot use \"--env\" or \"-e\" when the \"{}\" file defines \"{env_key}\" and the \"dotenv_overload\" runtime option is true.",
                                options.dotenv_path.as_deref().unwrap_or(".env")
                            ),
                        ));
                    }
                    if get(&g.server, &debug_key).is_some_and(|v| v.is_truthy())
                        && input.with(|i| i.has_parameter_option(&["--no-debug"], true))
                    {
                        set_flag(&mut g, &debug_key, "0");
                    }
                }

                if options.debug.is_none() {
                    options.debug = Some(
                        matches!(get(&g.server, &debug_key), Some(Value::String(s)) if s.as_bytes() == b"1"),
                    );
                }
                options.disable_dotenv = Some(true);
            } else {
                if get(&g.server, &env_key).is_none() {
                    let env = get(&g.env, &env_key).unwrap_or_else(|| Value::from("dev"));
                    g.server.insert(env_key.as_str(), env);
                }
                if get(&g.server, &debug_key).is_none() {
                    let debug = get(&g.env, &debug_key).unwrap_or_else(|| {
                        let env = get(&g.server, &env_key)
                            .and_then(|v| v.to_php_string())
                            .map_or_else(String::new, |s| {
                                String::from_utf8_lossy(s.as_bytes()).into_owned()
                            });
                        Value::Bool(!prod_envs.contains(&env))
                    });
                    g.server.insert(debug_key.as_str(), debug);
                }
            }

            options
                .error_handler
                .get_or_insert(ErrorHandlerOption::Symfony);

            let worker_loop_max = options
                .worker_loop_max
                .clone()
                .or_else(|| get(&g.server, "FRANKENPHP_LOOP_MAX"))
                .or_else(|| get(&g.env, "FRANKENPHP_LOOP_MAX"));
            let loop_max = match &worker_loop_max {
                None => 500,
                Some(value) => filter_int(value).ok_or_else(|| {
                    throwable(
                        "LogicException",
                        format!(
                            "The \"worker_loop_max\" runtime option must be an integer, \"{}\" given.",
                            get_debug_type(value)
                        ),
                    )
                })?,
            };
            options.worker_loop_max = Some(Value::Int(loop_max));
        }

        Ok(Self {
            parent: GenericRuntime::new(options, globals),
            input: Mutex::new(input),
            request: Mutex::new(None),
            subclass,
        })
    }

    /// The `$options` property.
    pub fn options(&self) -> Options {
        self.parent.options()
    }

    /// `resolveType($type)`: the `Request`, the input, or `None` to
    /// delegate to the default resolver.
    pub fn resolve_type(&self, r#type: &str) -> Result<Option<Argument>, Throwable> {
        Ok(match r#type {
            REQUEST => Some(Argument::Request(self.request()?)),
            INPUT_INTERFACE | RAW_INPUT_INTERFACE => Some(Argument::Input(self.get_input()?)),
            _ => None,
        })
    }

    /// `$this->resolveType($type)`, through the subclass.
    fn dispatch_resolve_type(&self, r#type: &str) -> Result<Option<Argument>, Throwable> {
        match &self.subclass {
            Some(subclass) => subclass.resolve_type(self, r#type),
            None => self.resolve_type(r#type),
        }
    }

    /// `$this->request ??= Request::createFromGlobals()`.
    fn request(&self) -> Result<RequestHandle, Throwable> {
        let mut request = self.request.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(request) = &*request {
            return Ok(request.clone());
        }
        let created =
            Handle::new(Request::create_from_globals().map_err(|e| Arc::new(e) as Throwable)?);
        *request = Some(created.clone());
        Ok(created)
    }

    /// `getInput()`.
    fn get_input(&self) -> Result<Handle<Input>, Throwable> {
        let mut input = self.input.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(input) = &*input {
            return Ok(input.clone());
        }
        let created = read_input(&self.options(), &mut lock(self.parent.globals()))?;
        *input = Some(created.clone());
        Ok(created)
    }

    /// `SymfonyRuntime::register($runtime)`: a new runtime with
    /// `runtime`'s options, registered for the Symfony types, which
    /// `runtime` then uses too.
    pub fn register(runtime: &GenericRuntime) -> Result<Arc<dyn Runtime>, Throwable> {
        let mut options = runtime.options();
        options.runtimes.get_or_insert_with(Vec::new);
        let this = Arc::new(Self::new(options, Arc::clone(runtime.globals()))?);
        let mut options = this.options();
        let runtimes = options.runtimes.get_or_insert_with(Vec::new);
        for r#type in REGISTERED_TYPES {
            if !runtimes.iter().any(|(t, _)| t == r#type) {
                runtimes.push((r#type.to_owned(), RuntimeRef::This));
            }
        }
        this.parent.set_options(options.clone());

        let shared: Arc<dyn Runtime> = this;
        for (_, runtime_ref) in options.runtimes.get_or_insert_with(Vec::new) {
            if matches!(runtime_ref, RuntimeRef::This) {
                *runtime_ref = RuntimeRef::Runtime(Arc::clone(&shared));
            }
        }
        runtime.set_options(options);
        Ok(shared)
    }

    /// `$_SERVER['FRANKENPHP_WORKER']`, as a boolean.
    fn frankenphp_worker(&self) -> bool {
        filter_bool(get(&lock(self.parent.globals()).server, "FRANKENPHP_WORKER").as_ref())
    }

    fn worker_loop_max(&self) -> i64 {
        match self.options().worker_loop_max {
            Some(Value::Int(max)) => max,
            _ => 500,
        }
    }
}

impl Runtime for SymfonyRuntime {
    fn class(&self) -> &str {
        self.subclass
            .as_ref()
            .map_or(CLASS, |subclass| subclass.class())
    }

    fn get_argument(
        &self,
        parameter: &Parameter,
        r#type: Option<&str>,
        function: &AppCallable,
    ) -> Result<Argument, Throwable> {
        if let Some(r#type) = r#type
            && let Some(argument) = self.dispatch_resolve_type(r#type)?
        {
            return Ok(argument);
        }
        self.parent
            .get_argument_for(self, parameter, r#type, function)
    }

    fn get_runner(
        &self,
        application: Option<Application>,
    ) -> Result<Box<dyn RunnerInterface>, Throwable> {
        match application {
            Some(Application::Kernel(kernel)) => {
                if self.frankenphp_worker() {
                    return Ok(Box::new(FrankenPhpWorkerRunner::new(
                        WorkerApplication::Kernel(kernel),
                        self.worker_loop_max(),
                    )));
                }
                let request = match self.dispatch_resolve_type(REQUEST)? {
                    Some(Argument::Request(request)) => request,
                    _ => self.request()?,
                };
                Ok(Box::new(HttpKernelRunner::new(
                    kernel,
                    request,
                    self.options().debug.unwrap_or(false),
                )))
            }
            Some(Application::Response(response)) => {
                if self.frankenphp_worker() {
                    return Ok(Box::new(FrankenPhpWorkerRunner::new(
                        WorkerApplication::Response(response),
                        self.worker_loop_max(),
                    )));
                }
                Ok(Box::new(ResponseRunner::new(response)))
            }
            other => self.parent.get_runner_for(self, other),
        }
    }
}

impl RuntimeInterface for SymfonyRuntime {
    fn get_resolver(self: Arc<Self>, callable: AppCallable) -> Box<dyn ResolverInterface> {
        let debug = self.parent.debug();
        resolver(self, debug, callable)
    }

    fn get_runner(
        &self,
        application: Option<Application>,
    ) -> Result<Box<dyn RunnerInterface>, Throwable> {
        Runtime::get_runner(self, application)
    }
}

/// `\in_array(\PHP_SAPI, ['cli', 'phpdbg', 'embed'], true)`.
fn is_cli_sapi() -> bool {
    with_output(|o| matches!(o.sapi.as_bytes(), b"cli" | b"phpdbg" | b"embed"))
}

/// `$_SERVER[$key] = $_ENV[$key] = $value`, and `putenv("$key=$value")`.
fn set_flag(g: &mut Globals, key: &str, value: &str) {
    g.putenv(format!("{key}={value}").as_bytes());
    g.server.insert(key, Value::from(value));
    g.env.insert(key, Value::from(value));
}

/// The body of `getInput()` once no input is held: `new ArgvInput()`
/// over `$_SERVER['argv']`, whose `--env` and `--no-debug` set the
/// environment unless the `env` option is given.
fn read_input(options: &Options, g: &mut Globals) -> Result<Handle<Input>, Throwable> {
    let argv: Vec<String> = match get(&g.server, "argv") {
        Some(Value::Array(argv)) => argv
            .iter()
            .filter_map(|(_, v)| v.to_php_string())
            .map(|s| String::from_utf8_lossy(s.as_bytes()).into_owned())
            .collect(),
        _ => Vec::new(),
    };
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let input = Input::argv(&argv, None).map_err(|e| Arc::new(e) as Throwable)?;

    if options.env.is_some() {
        return Ok(Handle::new(input));
    }

    let env_key = options.env_var_name.as_deref().unwrap_or("APP_ENV");
    let debug_key = options.debug_var_name.as_deref().unwrap_or("APP_DEBUG");
    let env = input.get_parameter_option(&["--env", "-e"], Value::Null, true);
    if let Some(env) = env.to_php_string().filter(|_| !env.is_null()) {
        set_flag(g, env_key, &String::from_utf8_lossy(env.as_bytes()));
    }
    if input.has_parameter_option(&["--no-debug"], true) {
        set_flag(g, debug_key, "0");
    }

    Ok(Handle::new(input))
}
