//! `Twig\Environment` as a container service (the `twig` service).
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "twig's environment is Rc; the service is shared (Arc)"
)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::{fmt, ptr};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_deprecation_contracts::trigger_deprecation;
use twig::runtime::escaper::EscaperRuntime;
use twig::{Autoescape, Environment, EnvironmentOptions};

use super::filesystem_loader_object::compiled;
use super::loader::{array_templates, loader_of};
use super::template_wrapper_object::StringTemplate;
use super::{
    ArrayLoaderObject, ExtensionObject, LexerObject, RuntimeLoaderObject, TemplateWrapperObject,
};

/// `Twig\Environment`.
pub const CLASS: &str = "Twig\\Environment";

/// `Twig\Runtime\EscaperRuntime`.
const ESCAPER_RUNTIME: &str = "Twig\\Runtime\\EscaperRuntime";

/// What a configurator does to an environment (`EnvironmentConfigurator`
/// changes `CoreExtension`'s settings).
type Configure = dyn Fn(&Environment) + Send + Sync;

/// What the container gave the environment after its constructor, in
/// order.
enum Setup {
    Extension(Arc<ExtensionObject>),
    Global(String, Value),
    RuntimeLoader(Arc<RuntimeLoaderObject>),
    Lexer(Arc<LexerObject>),
    Configure(Box<Configure>),
    Undefined(Undefined, Value),
}

/// What a `registerUndefined*Callback()` callback gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Undefined {
    Filter,
    Function,
    Test,
    TokenParser,
}

/// Calls a PHP callback (`[$object, 'method']`, or an invokable object)
/// with the name Twig did not find: `false` for none. A callback that
/// gives a `TwigFilter`, `TwigFunction`, `TwigTest` or token parser
/// object (one PHP creates at run time) has no Rust counterpart.
fn undefined_callback(callable: &Value, name: &[u8]) -> Result<(), twig::Error> {
    let (target, method) = match callable {
        Value::Array(pair) if pair.len() == 2 => (
            pair.get(&Key::Int(0)).cloned().unwrap_or_default(),
            pair.get(&Key::Int(1))
                .and_then(Value::to_php_string)
                .map_or_else(String::new, |m| m.to_string_lossy().into_owned()),
        ),
        Value::Object(_) => (callable.clone(), "__invoke".to_owned()),
        other => {
            return Err(twig::Error::logic(format!(
                "The undefined callable callback \"{}\" has no Rust counterpart.",
                other.debug_type()
            )));
        }
    };
    let Value::Object(object) = &target else {
        return Err(twig::Error::logic(format!(
            "The undefined callable callback on \"{}\" has no Rust counterpart.",
            target.debug_type()
        )));
    };
    let result = object
        .call_method(&method, &[Value::from(PhpString::from(name.to_vec()))])
        .ok_or_else(|| {
            twig::Error::exception(
                "Error",
                format!("Call to undefined method {}::{method}()", object.class()),
            )
        })?
        .map_err(twig::Error::from)?;
    match result {
        Value::Bool(false) => Ok(()),
        other => Err(twig::Error::logic(format!(
            "The undefined callable callback gave \"{}\", which has no Rust counterpart.",
            other.debug_type()
        ))),
    }
}

/// An environment, and the service that built it.
type Built = (Rc<Environment>, Weak<EnvironmentObject>);

thread_local! {
    /// What each service built on this thread, by service id.
    static ENVIRONMENTS: RefCell<HashMap<usize, Built>> = RefCell::default();
}

/// How the environment meets lazy objects (a container's `lazy: true`
/// services), of whose kind this crate knows nothing.
#[derive(Debug, Clone, Copy)]
pub struct LazyObjects {
    /// Whether a value is a lazy object.
    pub is_lazy: fn(&Value) -> bool,
    /// The service a lazy object stands for, created at the first call.
    pub initialize: fn(&Value) -> Result<Value, Thrown>,
}

/// The `twig` service: the constructor's loader and options and what the
/// container called on it. A thread that uses it builds its own
/// [`Environment`] from them once ([`Self::with_environment`]).
pub struct EnvironmentObject {
    id: usize,
    loader: Mutex<Value>,
    options: PhpArray,
    cache: Mutex<Value>,
    setup: Mutex<Vec<Setup>>,
    /// Whether a thread built an environment: the extensions are then
    /// initialized, as far as `addExtension()` knows.
    built: AtomicBool,
    lazy: Option<LazyObjects>,
    this: Weak<Self>,
}

impl fmt::Debug for EnvironmentObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EnvironmentObject")
            .field("id", &self.id)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

/// An option's value.
fn option<'a>(options: &'a PhpArray, name: &str) -> Option<&'a Value> {
    options.get(&Key::from(name))
}

/// `$options['autoescape']`: `false`, `'name'`, or a strategy.
fn autoescape(value: Option<&Value>) -> Autoescape {
    match value {
        None => Autoescape::Strategy(b"html".to_vec()),
        Some(Value::Bool(false)) => Autoescape::Off,
        Some(value) => {
            let strategy = value.to_php_string().unwrap_or_default();
            if strategy.as_bytes() == b"name" {
                Autoescape::Name
            } else {
                Autoescape::Strategy(strategy.as_bytes().to_vec())
            }
        }
    }
}

impl EnvironmentObject {
    /// `new Environment($loader, $options)`.
    #[must_use]
    pub fn new(loader: Value, options: PhpArray) -> Arc<Self> {
        Self::with_lazy_objects(loader, options, None)
    }

    /// `new Environment($loader, $options)`, whose extensions may be lazy
    /// objects: such an extension is created when a thread builds an
    /// environment.
    #[must_use]
    pub fn with_lazy_objects(
        loader: Value,
        options: PhpArray,
        lazy: Option<LazyObjects>,
    ) -> Arc<Self> {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(1);
        let cache = option(&options, "cache")
            .cloned()
            .unwrap_or(Value::Bool(false));
        Arc::new_cyclic(|this| Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            loader: Mutex::new(loader),
            options,
            cache: Mutex::new(cache),
            setup: Mutex::new(Vec::new()),
            built: AtomicBool::new(false),
            lazy,
            this: this.clone(),
        })
    }

    /// The service a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        super::downcast(value)
    }

    /// The service that built `environment` on this thread: what PHP code
    /// gets as `Environment`.
    pub(super) fn running(environment: &Environment) -> Option<Arc<Self>> {
        ENVIRONMENTS.with(|environments| {
            let environments = environments.borrow();
            let mut built = environments.values();
            built
                .find(|(built, _)| ptr::eq(&raw const **built, environment))
                .and_then(|(_, service)| service.upgrade())
        })
    }

    fn this(&self) -> Option<Arc<Self>> {
        self.this.upgrade()
    }

    fn setup(&self) -> MutexGuard<'_, Vec<Setup>> {
        self.setup.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getLoader()`.
    #[must_use]
    pub fn loader(&self) -> Value {
        self.loader
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `addExtension($extension)`.
    ///
    /// # Errors
    ///
    /// Upstream's `LogicException` once the extensions are initialized.
    pub fn add_extension(&self, extension: Arc<ExtensionObject>) -> Result<(), twig::Error> {
        if self.built.load(Ordering::Relaxed) {
            return Err(twig::Error::logic(format!(
                "Unable to register extension \"{}\" as extensions have already been initialized.",
                extension.class()
            )));
        }
        self.setup().push(Setup::Extension(extension));
        Ok(())
    }

    /// The extension service registered under `name`, if the container
    /// added one (the environment's own extensions have none).
    fn extension_object(&self, name: &str) -> Option<Arc<ExtensionObject>> {
        self.setup().iter().find_map(|setup| match setup {
            Setup::Extension(extension) if extension.name() == name => Some(Arc::clone(extension)),
            _ => None,
        })
    }

    /// `addGlobal($name, $value)`; the environment this thread built (if
    /// any) gets it too.
    ///
    /// # Errors
    ///
    /// What the built environment's `addGlobal()` throws.
    pub fn add_global(&self, name: &str, value: Value) -> Result<(), twig::Error> {
        if let Some(environment) = self.built_here() {
            environment.add_global(name, value.clone())?;
        }
        self.setup().push(Setup::Global(name.to_owned(), value));
        Ok(())
    }

    /// `addRuntimeLoader($loader)`.
    pub fn add_runtime_loader(&self, loader: Arc<RuntimeLoaderObject>) {
        if let Some(environment) = self.built_here() {
            environment.add_runtime_loader(loader.loader());
        }
        self.setup().push(Setup::RuntimeLoader(loader));
    }

    /// `setLexer($lexer)`, for the environments built from now on.
    pub fn set_lexer(&self, lexer: Arc<LexerObject>) {
        self.setup().push(Setup::Lexer(lexer));
    }

    /// Runs `configure` on this thread's environment (if built) and on
    /// each environment built from now on: a configurator's `configure()`
    /// (`EnvironmentConfigurator` changes `CoreExtension`'s settings
    /// through [`Environment::core_options_mut`]).
    pub fn configure(&self, configure: impl Fn(&Environment) + Send + Sync + 'static) {
        if let Some(environment) = self.built_here() {
            configure(&environment);
        }
        self.setup().push(Setup::Configure(Box::new(configure)));
    }

    /// `registerUndefinedFilterCallback($callable)` and the function,
    /// test and token parser ones, for the environments built from now on
    /// (and this thread's, if built): a callback that suggests a package
    /// (twig/extra-bundle's `MissingExtensionSuggestor`) throws for a name.
    fn register_undefined(&self, kind: Undefined, callable: Value) {
        if let Some(environment) = self.built_here() {
            register_undefined(&environment, kind, &callable);
        }
        self.setup().push(Setup::Undefined(kind, callable));
    }

    /// The environment this thread built from this service, if any.
    #[must_use]
    pub fn built_here(&self) -> Option<Rc<Environment>> {
        ENVIRONMENTS.with(|environments| {
            let environments = environments.borrow();
            environments
                .get(&self.id)
                .map(|(built, _)| Rc::clone(built))
        })
    }

    /// Runs `f` on this thread's environment, built first if needed.
    ///
    /// # Errors
    ///
    /// What building the environment throws (an extension or a loader
    /// that cannot be made), else what `f` returns.
    pub fn with_environment<R>(
        &self,
        f: impl FnOnce(&Environment) -> Result<R, twig::Error>,
    ) -> Result<R, twig::Error> {
        let environment = self.environment()?;
        f(&environment)
    }

    /// This thread's environment, built first if needed: for the
    /// runtimes that keep it (a form renderer engine).
    ///
    /// # Errors
    ///
    /// What building the environment throws.
    pub fn environment(&self) -> Result<Rc<Environment>, twig::Error> {
        if let Some(environment) = self.built_here() {
            return Ok(environment);
        }
        let environment = Rc::new(self.build()?);
        ENVIRONMENTS.with(|environments| {
            environments
                .borrow_mut()
                .insert(self.id, (Rc::clone(&environment), self.this.clone()));
        });
        self.built.store(true, Ordering::Relaxed);
        Ok(environment)
    }

    fn build(&self) -> Result<Environment, twig::Error> {
        let options = EnvironmentOptions {
            autoescape: autoescape(option(&self.options, "autoescape")),
            optimizations: option(&self.options, "optimizations")
                .map_or(-1, php2rs_compatibility_tools::value::ops::to_int),
            debug: option(&self.options, "debug").is_some_and(Value::is_truthy),
            charset: option(&self.options, "charset")
                .and_then(Value::to_php_string)
                .map_or_else(|| b"UTF-8".to_vec(), |c| c.as_bytes().to_vec()),
            strict_variables: option(&self.options, "strict_variables")
                .is_some_and(Value::is_truthy),
            ..EnvironmentOptions::default()
        };
        // creating a lazy extension runs the container: not under the lock
        let services: Vec<Arc<ExtensionObject>> = self
            .setup()
            .iter()
            .filter_map(|item| match item {
                Setup::Extension(extension) => Some(Arc::clone(extension)),
                _ => None,
            })
            .collect();
        let services = services
            .iter()
            .map(ExtensionObject::real)
            .collect::<Result<Vec<_>, _>>()?;
        let extensions = services
            .iter()
            .map(|extension| extension.extension())
            .collect::<Result<Vec<_>, _>>()?;
        let mut services = services.iter();
        let setup = self.setup();
        let mut environment = Environment::with_options(extensions, options)?;
        if let Some(lexer) = setup.iter().rev().find_map(|item| match item {
            Setup::Lexer(lexer) => Some(lexer),
            _ => None,
        }) {
            let lexer = lexer.lexer(&environment);
            environment.set_lexer(lexer);
        }
        let loader = self.loader();
        if let Some(loader) = ArrayLoaderObject::of(&loader) {
            environment.set_loader(Rc::new(loader.template_loader()));
        } else if let Some(files) = loader_of(&loader)? {
            environment.set_loader(compiled(files, array_templates(&loader)));
        } else {
            return Err(twig::Error::logic(format!(
                "\"{}\" is no Twig loader.",
                loader.debug_type()
            )));
        }
        for item in setup.iter() {
            match item {
                Setup::Lexer(_) => {}
                Setup::Extension(_) => {
                    if let Some(extension) = services.next() {
                        extension.configure(&environment);
                    }
                }
                Setup::Global(name, value) => environment.add_global(name, value.clone())?,
                Setup::RuntimeLoader(loader) => environment.add_runtime_loader(loader.loader()),
                Setup::Configure(configure) => configure(&environment),
                Setup::Undefined(kind, callable) => {
                    register_undefined(&environment, *kind, callable);
                }
            }
        }
        // PHP's environment escapes with `getRuntime(EscaperRuntime::class)`:
        // the escaper of a runtime loader (the container's
        // `twig.runtime.escaper`, with its `addSafeClass()` calls) when one
        // has it. twig-rs's environment keeps its own escaper: the loader's
        // replaces it.
        for item in setup.iter() {
            if let Setup::RuntimeLoader(loader) = item
                && let Some(runtime) = loader.loader().load(ESCAPER_RUNTIME)?
            {
                if let Ok(escaper) = runtime.downcast::<EscaperRuntime>() {
                    *environment.escaper_mut() = EscaperRuntime::clone(&escaper);
                }
                break;
            }
        }
        Ok(environment)
    }

    /// `render($name, $context)`.
    ///
    /// # Errors
    ///
    /// What loading or rendering the template throws.
    pub fn render(&self, name: &[u8], context: PhpArray) -> Result<Vec<u8>, twig::Error> {
        self.with_environment(|environment| environment.render(name, context))
    }

    /// `load($name)`.
    ///
    /// # Errors
    ///
    /// What loading the template throws.
    pub fn load(&self, name: &[u8]) -> Result<TemplateWrapperObject, twig::Error> {
        let wrapper = self.with_environment(|environment| environment.load(name))?;
        self.wrapper(wrapper.name(), None)
    }

    /// `mergeGlobals($context)`, which Twig has deprecated.
    fn merge_globals(&self, mut context: PhpArray) -> Result<PhpArray, twig::Error> {
        trigger_deprecation(
            b"twig/twig",
            b"3.14",
            b"The \"Twig\\Environment::mergeGlobals\" method is deprecated.",
        );
        let globals = self.with_environment(|environment| Ok(environment.globals()))?;
        context.union(&globals);
        Ok(context)
    }

    /// `createTemplate($template, $name)`. A string that the build did not
    /// compile is read at run time (`twig::interpreter`).
    ///
    /// # Errors
    ///
    /// What reading the template throws.
    pub fn create_template(
        &self,
        template: &[u8],
        name: Option<&[u8]>,
    ) -> Result<TemplateWrapperObject, twig::Error> {
        let wrapper =
            self.with_environment(|environment| environment.create_template(template, name))?;
        let string = StringTemplate {
            template: template.to_vec(),
            name: name.map(<[u8]>::to_vec),
        };
        self.wrapper(wrapper.name(), Some(string))
    }

    fn wrapper(
        &self,
        name: &[u8],
        string: Option<StringTemplate>,
    ) -> Result<TemplateWrapperObject, twig::Error> {
        let this = self
            .this()
            .ok_or_else(|| twig::Error::logic("The Twig environment service is gone."))?;
        Ok(TemplateWrapperObject::new(this, name.to_vec(), string))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one arm per PHP method of Twig\\Environment"
    )]
    fn call(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, twig::Error>> {
        let string = |i: usize| -> PhpString {
            arguments
                .get(i)
                .and_then(Value::to_php_string)
                .unwrap_or_default()
        };
        let array = |i: usize| match arguments.get(i) {
            Some(Value::Array(array)) => array.clone(),
            _ => PhpArray::new(),
        };
        let wrapper = |result: Result<TemplateWrapperObject, twig::Error>| {
            result.map(|wrapper| Value::Object(Arc::new(wrapper)))
        };
        let missing = |what: &str| {
            Err(twig::Error::logic(format!(
                "Environment::{name}() takes {what} that has no Rust counterpart."
            )))
        };
        Some(match name.to_ascii_lowercase().as_str() {
            "getloader" => Ok(self.loader()),
            "setloader" => {
                *self.loader.lock().unwrap_or_else(PoisonError::into_inner) =
                    arguments.first().cloned().unwrap_or_default();
                Ok(Value::Null)
            }
            "addextension" => match arguments.first().and_then(ExtensionObject::of) {
                Some(extension) => self.add_extension(extension).map(|()| Value::Null),
                None => match (arguments.first(), self.lazy) {
                    (Some(object), Some(lazy)) if (lazy.is_lazy)(object) => self
                        .add_extension(Arc::new(ExtensionObject::lazy(
                            object.clone(),
                            lazy.initialize,
                        )))
                        .map(|()| Value::Null),
                    (Some(object), _) => match ExtensionObject::of_php_object(object) {
                        Some(extension) => self
                            .add_extension(Arc::new(extension))
                            .map(|()| Value::Null),
                        None => missing(&format!("the extension \"{}\"", object.debug_type())),
                    },
                    (None, _) => missing("an extension"),
                },
            },
            "addglobal" => {
                let name = string(0).to_string_lossy().into_owned();
                let value = arguments.get(1).cloned().unwrap_or_default();
                self.add_global(&name, value).map(|()| Value::Null)
            }
            "addruntimeloader" => match arguments.first().and_then(RuntimeLoaderObject::of) {
                Some(loader) => {
                    self.add_runtime_loader(loader);
                    Ok(Value::Null)
                }
                None => missing("a runtime loader"),
            },
            "setlexer" => match arguments.first().and_then(LexerObject::of) {
                Some(lexer) => {
                    self.set_lexer(lexer);
                    Ok(Value::Null)
                }
                None => missing("a lexer"),
            },
            "registerundefinedfiltercallback" => {
                self.register_undefined(
                    Undefined::Filter,
                    arguments.first().cloned().unwrap_or_default(),
                );
                Ok(Value::Null)
            }
            "registerundefinedfunctioncallback" => {
                self.register_undefined(
                    Undefined::Function,
                    arguments.first().cloned().unwrap_or_default(),
                );
                Ok(Value::Null)
            }
            "registerundefinedtestcallback" => {
                self.register_undefined(
                    Undefined::Test,
                    arguments.first().cloned().unwrap_or_default(),
                );
                Ok(Value::Null)
            }
            "registerundefinedtokenparsercallback" => {
                self.register_undefined(
                    Undefined::TokenParser,
                    arguments.first().cloned().unwrap_or_default(),
                );
                Ok(Value::Null)
            }
            "getcache" => Ok(self
                .cache
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()),
            "setcache" => {
                *self.cache.lock().unwrap_or_else(PoisonError::into_inner) =
                    arguments.first().cloned().unwrap_or(Value::Bool(false));
                Ok(Value::Null)
            }
            "render" => self
                .render(string(0).as_bytes(), array(1))
                .map(|output| Value::from(PhpString::from(output))),
            "load" => wrapper(self.load(string(0).as_bytes())),
            "createtemplate" => {
                let name = arguments
                    .get(1)
                    .filter(|name| !name.is_null())
                    .and_then(Value::to_php_string);
                wrapper(
                    self.create_template(
                        string(0).as_bytes(),
                        name.as_ref().map(PhpString::as_bytes),
                    ),
                )
            }
            "getglobals" => {
                self.with_environment(|environment| Ok(Value::Array(environment.globals())))
            }
            "mergeglobals" => self.merge_globals(array(0)).map(Value::Array),
            "resetglobals" => {
                if let Some(environment) = self.built_here() {
                    environment.reset_globals();
                }
                Ok(Value::Null)
            }
            "getextension" => {
                let class = string(0).to_string_lossy().into_owned();
                let class = class.trim_start_matches('\\');
                // the runtime, for an extension whose attributes declare its
                // callables
                self.with_environment(|environment| environment.extension_object(class))
                    .and_then(
                        |extension| match super::runtime_object::runtime_value(&extension) {
                            Some(runtime) => Ok(runtime),
                            None => self.extension_object(class).map_or_else(
                                || missing("an extension"),
                                |extension| Ok(extension.object()),
                            ),
                        },
                    )
            }
            "getruntime" => {
                let class = string(0).to_string_lossy().into_owned();
                self.with_environment(|environment| environment.runtime(&class))
                    .and_then(
                        |runtime| match super::runtime_object::runtime_value(&runtime) {
                            Some(object) => Ok(object),
                            None => missing("a runtime"),
                        },
                    )
            }
            "hasextension" => {
                let class = string(0).to_string_lossy().into_owned();
                self.with_environment(|environment| {
                    Ok(Value::Bool(environment.has_extension(&class)))
                })
            }
            "isdebug" => Ok(Value::Bool(
                option(&self.options, "debug").is_some_and(Value::is_truthy),
            )),
            "isstrictvariables" => Ok(Value::Bool(
                option(&self.options, "strict_variables").is_some_and(Value::is_truthy),
            )),
            "getcharset" => self.with_environment(|environment| {
                Ok(Value::from(PhpString::from(environment.charset().to_vec())))
            }),
            _ => return None,
        })
    }
}

/// Registers a PHP callback on an environment.
fn register_undefined(environment: &Environment, kind: Undefined, callable: &Value) {
    let callable = callable.clone();
    match kind {
        Undefined::Filter => {
            environment.register_undefined_filter_callback(move |name| {
                undefined_callback(&callable, name).map(|()| None)
            });
        }
        Undefined::Function => {
            environment.register_undefined_function_callback(move |name| {
                undefined_callback(&callable, name).map(|()| None)
            });
        }
        Undefined::Test => {
            environment.register_undefined_test_callback(move |name| {
                undefined_callback(&callable, name).map(|()| None)
            });
        }
        Undefined::TokenParser => {
            environment.register_undefined_token_parser_callback(move |name| {
                undefined_callback(&callable, name).map(|()| None)
            });
        }
    }
}

/// The methods [`EnvironmentObject`] answers.
const METHODS: [&str; 24] = [
    "getLoader",
    "setLoader",
    "addExtension",
    "addGlobal",
    "addRuntimeLoader",
    "setLexer",
    "getCache",
    "setCache",
    "render",
    "load",
    "createTemplate",
    "getGlobals",
    "mergeGlobals",
    "resetGlobals",
    "getExtension",
    "getRuntime",
    "hasExtension",
    "isDebug",
    "isStrictVariables",
    "getCharset",
    "registerUndefinedFilterCallback",
    "registerUndefinedFunctionCallback",
    "registerUndefinedTestCallback",
    "registerUndefinedTokenParserCallback",
];

impl PhpObject for EnvironmentObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.call(name, arguments)
            .map(|result| result.map_err(|e| super::thrown(&e)))
    }
}
