//! A `Route` and a `CompiledRoute` as PHP objects: a route that PHP code
//! of an application (a route loader, a listener) gets from a collection,
//! with its methods by name. PHP passes objects by handle, so the route is
//! shared and changed in place, behind a lock.
//!
//! Upstream: none

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::compiled_route::CompiledRoute;
use crate::object_arguments::{Parameter, text, texts, thrown};
use crate::route::{Arguments, CLASS, Route};

/// A shared `Route`.
#[derive(Debug)]
pub struct RouteObject {
    this: Weak<Self>,
    route: Mutex<Route>,
    /// How many times PHP code changed the route.
    changes: AtomicU64,
}

const METHODS: [&str; 32] = [
    "getPath",
    "setPath",
    "getHost",
    "setHost",
    "getSchemes",
    "setSchemes",
    "hasScheme",
    "getMethods",
    "setMethods",
    "getOptions",
    "setOptions",
    "addOptions",
    "setOption",
    "getOption",
    "hasOption",
    "getDefaults",
    "setDefaults",
    "addDefaults",
    "getDefault",
    "hasDefault",
    "setDefault",
    "getRequirements",
    "setRequirements",
    "addRequirements",
    "getRequirement",
    "hasRequirement",
    "setRequirement",
    "getCondition",
    "setCondition",
    "addCondition",
    "compile",
    "__serialize",
];

/// The parameter `$name` of a method of `Route`.
const fn parameter(method: &'static str, position: usize, name: &'static str) -> Parameter {
    Parameter {
        class: CLASS,
        method,
        position,
        name,
    }
}

/// The result of `method` of a route that an application wrote.
fn ask(object: &Value, method: &str) -> Result<Value, Thrown> {
    let result = object
        .as_object()
        .and_then(|object| object.call_method(method, &[]));
    result.unwrap_or_else(|| {
        let class = object.debug_type();
        let message = format!("Call to undefined method {class}::{method}()");
        Err(Thrown::new("Error", message, 0))
    })
}

/// The array that a getter of a route gives.
fn asked_array(object: &Value, method: &str) -> Result<PhpArray, Thrown> {
    match ask(object, method)? {
        Value::Array(array) => Ok(array),
        other => {
            let message = format!(
                "{}::{method}(): Return value must be of type array, {} returned",
                object.debug_type(),
                other.debug_type()
            );
            Err(Thrown::new("TypeError", message, 0))
        }
    }
}

impl RouteObject {
    /// The route as a shared object.
    pub fn new(route: Route) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            this: this.clone(),
            route: Mutex::new(route),
            changes: AtomicU64::new(0),
        })
    }

    /// The route as a PHP value.
    pub fn value(route: Route) -> Value {
        Value::Object(Self::new(route))
    }

    /// `new Route($path, $defaults, ...)`.
    ///
    /// # Errors
    ///
    /// The exception of the constructor.
    pub fn construct(arguments: &[Value]) -> Result<Value, Thrown> {
        let of = |i, name| parameter("__construct", i, name).array(arguments);
        let route = Route::with(
            text(arguments, 0),
            Arguments {
                defaults: of(1, "defaults")?,
                requirements: of(2, "requirements")?,
                options: of(3, "options")?,
                host: text(arguments, 4),
                schemes: texts(arguments, 5),
                methods: texts(arguments, 6),
                condition: text(arguments, 7),
            },
        );
        route.map(Self::value).map_err(|error| thrown(&error))
    }

    /// The object of [`RouteObject::new`] in `value`.
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = object.clone();
        any.downcast::<Self>().ok()
    }

    /// The route in `value`: that of a [`RouteObject`], or what the getters
    /// of a class of the application give that extends `Route`; `None` for
    /// a value that is not a route.
    ///
    /// # Errors
    ///
    /// What a getter throws.
    pub fn route_of(value: &Value) -> Result<Option<Route>, Thrown> {
        if let Some(object) = Self::of(value) {
            return Ok(Some(object.get()));
        }
        if !value
            .as_object()
            .is_some_and(|object| object.instance_of(CLASS))
        {
            return Ok(None);
        }
        let string =
            |method| ask(value, method).map(|text| text.to_php_string().unwrap_or_default());
        let list = |method| ask(value, method).map(|list| texts(&[list], 0));
        let route = Route::with(
            string("getPath")?,
            Arguments {
                defaults: asked_array(value, "getDefaults")?,
                requirements: asked_array(value, "getRequirements")?,
                options: asked_array(value, "getOptions")?,
                host: string("getHost")?,
                schemes: list("getSchemes")?,
                methods: list("getMethods")?,
                condition: string("getCondition")?,
            },
        );
        route.map(Some).map_err(|error| thrown(&error))
    }

    /// A copy of the route as it is now.
    pub fn get(&self) -> Route {
        self.route
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Takes the state that the collection of the route has.
    pub(crate) fn refresh(&self, route: &Route) {
        let mut own = self.route.lock().unwrap_or_else(PoisonError::into_inner);
        if *own != *route {
            own.clone_from(route);
        }
    }

    /// How many times PHP code changed the route.
    pub(crate) fn changes(&self) -> u64 {
        self.changes.load(Ordering::Relaxed)
    }

    /// The result of a getter; `None` for the name of another method.
    fn read(route: &mut Route, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let key = || text(arguments, 0);
        Some(Ok(match name {
            "getpath" => Value::String(route.path().clone()),
            "gethost" => Value::String(route.host().clone()),
            "getschemes" => Value::Array(route.schemes().clone()),
            "hasscheme" => Value::Bool(route.has_scheme(key().as_bytes())),
            "getmethods" => Value::Array(route.methods().clone()),
            "getoptions" => Value::Array(route.options().clone()),
            "getoption" => route.option(key().as_bytes()).cloned().unwrap_or_default(),
            "hasoption" => Value::Bool(route.has_option(key().as_bytes())),
            "getdefaults" => Value::Array(route.defaults().clone()),
            "getdefault" => route
                .default_value(key().as_bytes())
                .cloned()
                .unwrap_or_default(),
            "hasdefault" => Value::Bool(route.has_default(key().as_bytes())),
            "getrequirements" => Value::Array(route.requirements().clone()),
            "getrequirement" => route
                .requirement(key().as_bytes())
                .map_or(Value::Null, |regex| Value::String(regex.clone())),
            "hasrequirement" => Value::Bool(route.has_requirement(key().as_bytes())),
            "getcondition" => Value::String(route.condition().clone()),
            "__serialize" => Value::Array(route.serialize_data()),
            "compile" => {
                return Some(
                    route
                        .compile()
                        .map(|compiled| CompiledRouteObject::value(compiled.clone()))
                        .map_err(|error| thrown(&error)),
                );
            }
            _ => return None,
        }))
    }

    /// Runs a setter; `None` for the name of another method.
    fn change(route: &mut Route, name: &str, arguments: &[Value]) -> Option<Result<(), Thrown>> {
        let second = || arguments.get(1).cloned().unwrap_or_default();
        let result = match name {
            "setpath" => route.set_path(text(arguments, 0)),
            "sethost" => route.set_host(text(arguments, 0)),
            "setschemes" => Ok(route.set_schemes(texts(arguments, 0))),
            "setmethods" => Ok(route.set_methods(texts(arguments, 0))),
            "setoption" => Ok(route.set_option(text(arguments, 0).as_bytes(), second())),
            "setdefault" => route.set_default(text(arguments, 0).as_bytes(), second()),
            "setrequirement" => {
                route.set_requirement(text(arguments, 0).as_bytes(), text(arguments, 1).as_bytes())
            }
            "setcondition" => Ok(route.set_condition(text(arguments, 0))),
            "addcondition" => Ok(route.add_condition(text(arguments, 0))),
            "setoptions" | "addoptions" | "setdefaults" | "adddefaults" | "setrequirements"
            | "addrequirements" => {
                let (method, parameter_name) = match name {
                    "setoptions" => ("setOptions", "options"),
                    "addoptions" => ("addOptions", "options"),
                    "setdefaults" => ("setDefaults", "defaults"),
                    "adddefaults" => ("addDefaults", "defaults"),
                    "setrequirements" => ("setRequirements", "requirements"),
                    _ => ("addRequirements", "requirements"),
                };
                let given = match parameter(method, 0, parameter_name).array(arguments) {
                    Ok(given) => given,
                    Err(thrown) => return Some(Err(thrown)),
                };
                match name {
                    "setoptions" => Ok(route.set_options(&given)),
                    "addoptions" => Ok(route.add_options(&given)),
                    "setdefaults" => route.set_defaults(&given),
                    "adddefaults" => route.add_defaults(&given),
                    "setrequirements" => route.set_requirements(&given),
                    _ => route.add_requirements(&given),
                }
            }
            _ => return None,
        };
        Some(result.map(|_| ()).map_err(|error| thrown(&error)))
    }
}

impl PhpObject for RouteObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn magic_serialize(&self) -> Option<PhpArray> {
        Some(self.get().serialize_data())
    }

    fn methods(&self) -> Vec<String> {
        METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name = name.to_ascii_lowercase();
        let mut route = self.route.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(result) = Self::read(&mut route, &name, arguments) {
            return Some(result);
        }
        let result = Self::change(&mut route, &name, arguments)?;
        self.changes.fetch_add(1, Ordering::Relaxed);
        let this = || {
            self.this
                .upgrade()
                .map_or(Value::Null, |this| Value::Object(this))
        };
        Some(result.map(|()| this()))
    }
}

/// A `CompiledRoute` as a PHP object.
#[derive(Debug)]
pub struct CompiledRouteObject(CompiledRoute);

impl CompiledRouteObject {
    /// The compiled route as a PHP value.
    pub fn value(compiled: CompiledRoute) -> Value {
        Value::new_object(Self(compiled))
    }
}

impl PhpObject for CompiledRouteObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn magic_serialize(&self) -> Option<PhpArray> {
        Some(self.0.serialize_data())
    }

    fn methods(&self) -> Vec<String> {
        [
            "getStaticPrefix",
            "getRegex",
            "getHostRegex",
            "getTokens",
            "getHostTokens",
            "getVariables",
            "getPathVariables",
            "getHostVariables",
            "__serialize",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        let text = |text: &PhpString| Value::String(text.clone());
        let list = |list: &PhpArray| Value::Array(list.clone());
        let compiled = &self.0;
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getstaticprefix" => text(compiled.static_prefix()),
            "getregex" => text(compiled.regex()),
            "gethostregex" => compiled.host_regex().map_or(Value::Null, text),
            "gettokens" => list(compiled.tokens()),
            "gethosttokens" => list(compiled.host_tokens()),
            "getvariables" => list(compiled.variables()),
            "getpathvariables" => list(compiled.path_variables()),
            "gethostvariables" => list(compiled.host_variables()),
            "__serialize" => Value::Array(compiled.serialize_data()),
            _ => return None,
        }))
    }
}
