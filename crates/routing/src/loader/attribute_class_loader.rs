//! Port of Symfony\Component\Routing\Loader\AttributeClassLoader.php:
//! loads the routes of the `#[Route]` attributes of a class and its
//! methods (feature `attribute`).
//!
//! PHP reflects the class at run time. This port reads it from a
//! symfony-dependency-injection [`ClassRegistry`] (the classes a PHP
//! install declares, recorded from its reflection, or declared by the
//! application): the class, its parents, their methods with their
//! parameters and default values, and the attributes with their
//! arguments. `ReflectionAttribute::newInstance()` is a constructor of
//! the attribute class: `Route`'s ([`RouteAttribute::from_arguments`]),
//! and those given to [`AttributeClassLoader::with_constructors`] for
//! its subclasses. An attribute class that declares its own constructor
//! without one added is refused.
//!
//! The abstract class's `configureRoute()` and `createRoute()` are the
//! [`AttributeClassLoaderSubclass`] trait. The routes are built in
//! memory: the `ReflectionClassResource` upstream adds to the collection
//! (for its cache) is not added.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/AttributeClassLoader.php

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::regex::{Pcre, preg_quote};
use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::value::PhpObject as _;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_config::Error as ConfigError;
use symfony_config::loader::{LoaderInterface, LoaderResolverInterface};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry, MethodMetadata,
};

use super::php_file_loader::no_type;
use super::{cfg, string_of};
use crate::attribute::{Route as RouteAttribute, RouteAlias, RoutePath};
use crate::exception::{Class, Error};
use crate::route::{Arguments, Route};
use crate::route_collection::{RouteCollection, RouteCollectionObject};

/// `AttributeClassLoader::class`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Loader\\AttributeClassLoader";

/// `ReflectionAttribute::newInstance()` of a route attribute class: the
/// attribute built from its arguments.
pub type AttributeConstructor = fn(&PhpArray) -> Result<RouteAttribute, Error>;

/// What a concrete `AttributeClassLoader` declares.
pub trait AttributeClassLoaderSubclass: Send + Sync {
    /// `static::class`.
    fn class(&self) -> &str;

    /// `configureRoute($route, $class, $method, $attr)`.
    ///
    /// # Errors
    ///
    /// What the subclass throws.
    fn configure_route(
        &self,
        route: &mut Route,
        class: &ClassMetadata,
        method: &MethodMetadata,
        attr: &RouteAttribute,
    ) -> Result<(), Error>;

    /// Called by `load()` with the class before it loads it (a subclass
    /// that overrides `load()` to watch it). Nothing by default.
    fn loading(&self, _class: &[u8]) {}

    /// `createRoute(...)`: `new Route(...)` by default.
    ///
    /// # Errors
    ///
    /// The route's own errors.
    fn create_route(&self, path: PhpString, arguments: Arguments) -> Result<Route, Error> {
        Route::with(path, arguments)
    }

    /// `getDefaultRouteName($class, $method)` of a subclass that calls the
    /// parent's: `name` is what the parent gives. `name` by default.
    fn default_route_name(
        &self,
        name: PhpString,
        _class: &ClassMetadata,
        _method: &MethodMetadata,
    ) -> PhpString {
        name
    }
}

/// The routing globals of a class (`getGlobals()`).
#[derive(Debug, Clone, Default)]
struct Globals {
    path: Option<PhpString>,
    localized_paths: PhpArray,
    requirements: PhpArray,
    options: PhpArray,
    defaults: PhpArray,
    schemes: Vec<Value>,
    methods: Vec<Value>,
    host: PhpString,
    condition: PhpString,
    name: PhpString,
    priority: i64,
    env: Option<Vec<Value>>,
}

/// `AttributeClassLoader` with its subclass.
pub struct AttributeClassLoader<S: AttributeClassLoaderSubclass> {
    env: Option<PhpString>,
    route_attribute_class: Mutex<String>,
    default_route_index: AtomicI64,
    classes: Arc<ClassRegistry>,
    constructors: Vec<(String, AttributeConstructor)>,
    subclass: S,
}

/// The `\InvalidArgumentException` of PHP.
fn php_invalid_argument(message: String) -> Error {
    Error::new(Class::PhpInvalidArgument, message)
}

/// The `\LogicException` of PHP.
fn php_logic(message: String) -> Error {
    Error::new(Class::PhpLogic, message)
}

fn lossy(s: &[u8]) -> String {
    String::from_utf8_lossy(s).into_owned()
}

fn lowercase(name: &str) -> String {
    name.trim_start_matches('\\').to_ascii_lowercase()
}

/// `array_replace($a, $b)`.
fn array_replace(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut replaced = a.clone();
    for (key, value) in b.iter() {
        replaced.insert(key.clone(), value.clone());
    }
    replaced
}

/// `array_unique(array_merge($a, $b))`: values compared as strings,
/// the first kept.
fn merge_unique(a: &[Value], b: &[Value]) -> Vec<PhpString> {
    let mut merged: Vec<PhpString> = Vec::new();
    for value in a.iter().chain(b) {
        let value = crate::attribute::string_value(value);
        if !merged.contains(&value) {
            merged.push(value);
        }
    }
    merged
}

/// A key's string form (`$locale` in a string context).
fn key_string(key: &Key) -> PhpString {
    match key {
        Key::Int(i) => PhpString::from(i.to_string()),
        Key::Str(s) => s.clone(),
    }
}

/// `0 !== $locale`.
fn is_locale(key: &Key) -> bool {
    !matches!(key, Key::Int(0))
}

/// `preg_match('/^(?:\\\\?[a-zA-Z_\x7f-\xff][a-zA-Z0-9_\x7f-\xff]*)+$/', $resource)`.
fn is_class_name(resource: &[u8]) -> bool {
    let start = |c: u8| c.is_ascii_alphabetic() || c == b'_' || c >= 0x7f;
    let rest = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c >= 0x7f;
    let mut i = 0;
    if resource.is_empty() {
        return false;
    }
    while i < resource.len() {
        if resource[i] == b'\\' {
            i += 1;
        }
        if !resource.get(i).copied().is_some_and(start) {
            return false;
        }
        i += 1;
        while resource.get(i).copied().is_some_and(rest) {
            i += 1;
        }
    }
    true
}

impl<S: AttributeClassLoaderSubclass + 'static> AttributeClassLoader<S> {
    /// `new static($env)`, reading the classes of `classes`.
    pub fn new(subclass: S, env: Option<&str>, classes: Arc<ClassRegistry>) -> Arc<Self> {
        Self::with_constructors(subclass, env, classes, Vec::new())
    }

    /// `new static($env)`, with the constructors of route attribute
    /// classes other than `Route` (its subclasses).
    pub fn with_constructors(
        subclass: S,
        env: Option<&str>,
        classes: Arc<ClassRegistry>,
        constructors: Vec<(String, AttributeConstructor)>,
    ) -> Arc<Self> {
        let mut all: Vec<(String, AttributeConstructor)> = vec![(
            lowercase(RouteAttribute::CLASS),
            RouteAttribute::from_arguments,
        )];
        all.extend(constructors.into_iter().map(|(c, f)| (lowercase(&c), f)));
        Arc::new(Self {
            env: env.map(PhpString::from),
            route_attribute_class: Mutex::new(RouteAttribute::CLASS.to_owned()),
            default_route_index: AtomicI64::new(0),
            classes,
            constructors: all,
            subclass,
        })
    }

    /// The classes the loader reads.
    pub fn classes(&self) -> &ClassRegistry {
        &self.classes
    }

    /// `load($class, $type)`: [`Self::load_class`]; the type is not
    /// read (upstream passes it on to subclasses that override `load()`).
    ///
    /// # Errors
    ///
    /// See [`Self::load_class`].
    pub fn load_class_typed(
        &self,
        class: &[u8],
        _type: Option<&[u8]>,
    ) -> Result<RouteCollection, Error> {
        self.load_class(class)
    }

    /// The subclass.
    pub fn subclass(&self) -> &S {
        &self.subclass
    }

    /// `$this->env`.
    pub fn env(&self) -> Option<&PhpString> {
        self.env.as_ref()
    }

    /// `setRouteAttributeClass($class)`.
    pub fn set_route_attribute_class(&self, class: &str) {
        class.clone_into(
            &mut self
                .route_attribute_class
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
    }

    fn route_attribute_class(&self) -> String {
        self.route_attribute_class
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `load($class, $type)`: the routes of a class's attributes.
    ///
    /// # Errors
    ///
    /// Upstream's exceptions: a class that does not exist or is
    /// abstract, aliases on a non-invokable class, requirements without
    /// a placeholder name, localized paths and prefixes that do not
    /// match; the route's and the attribute's own errors.
    pub fn load_class(&self, class: &[u8]) -> Result<RouteCollection, Error> {
        self.subclass.loading(class);
        let name = lossy(class);
        let reflected = match self.classes.reflect(&name) {
            Ok(Some(c)) if matches!(c.kind, ClassKind::Class | ClassKind::Enum) => c,
            Ok(_) => {
                return Err(php_invalid_argument(format!(
                    "Class \"{name}\" does not exist."
                )));
            }
            Err(message) => return Err(Error::new(Class::PhpError, message)),
        };
        if reflected.is_abstract {
            return Err(php_invalid_argument(format!(
                "Attributes from class \"{}\" cannot be read as it is abstract.",
                reflected.name
            )));
        }

        let mut globals = self.get_globals(&reflected)?;
        let mut collection = RouteCollection::new();
        if let Some(envs) = &globals.env
            && !envs.is_empty()
            && !envs.iter().any(|e| self.is_env(e))
        {
            return Ok(collection);
        }
        let mut fqcn_alias = false;

        let invoke = self.classes.find_method(&reflected, "__invoke");
        if invoke.is_none() {
            for attr in self.get_attributes(&reflected.attributes)? {
                if !attr.aliases.is_empty() {
                    return Err(Error::new(
                        Class::InvalidArgument,
                        format!(
                            "Route aliases cannot be used on non-invokable class \"{}\".",
                            reflected.name
                        ),
                    ));
                }
            }
        }

        for method in self.get_methods(&reflected) {
            self.default_route_index.store(0, Ordering::Relaxed);
            let route_names_before: Vec<PhpString> = collection
                .all()
                .into_iter()
                .map(|(n, _)| n.clone())
                .collect();
            for attr in self.get_attributes(&method.attributes)? {
                let is_added =
                    self.add_route(&mut collection, &attr, &globals, &reflected, &method)?;
                if method.name == "__invoke" && is_added {
                    fqcn_alias = true;
                }
            }

            if collection.count() == route_names_before.len() + 1 {
                let new_route_name = collection
                    .all()
                    .into_iter()
                    .map(|(n, _)| n.clone())
                    .find(|n| !route_names_before.contains(n));
                if let Some(new_route_name) = new_route_name {
                    let alias_name = format!("{}::{}", reflected.name, method.name);
                    if new_route_name.as_bytes() != alias_name.as_bytes() {
                        collection.add_alias(alias_name.as_bytes(), new_route_name.as_bytes())?;
                    }
                }
            }
        }
        if collection.count() == 0
            && let Some(invoke) = &invoke
        {
            globals = Globals::default();
            for attr in self.get_attributes(&reflected.attributes)? {
                self.add_route(&mut collection, &attr, &globals, &reflected, &invoke.1)?;
                fqcn_alias = true;
            }
        }
        if fqcn_alias && collection.count() == 1 {
            let invoke_route_name = collection
                .all()
                .first()
                .map_or_default(|(n, _)| (*n).clone());
            if invoke_route_name.as_bytes() != reflected.name.as_bytes() {
                collection.add_alias(reflected.name.as_bytes(), invoke_route_name.as_bytes())?;
            }
            let alias_name = format!("{}::__invoke", reflected.name);
            if invoke_route_name.as_bytes() != alias_name.as_bytes() {
                collection.add_alias(alias_name.as_bytes(), invoke_route_name.as_bytes())?;
            }
        }

        Ok(collection)
    }

    /// `in_array($this->env, ..., true)` for one value.
    fn is_env(&self, value: &Value) -> bool {
        match (&self.env, value) {
            (None, Value::Null) => true,
            (Some(env), Value::String(s)) => env == s,
            _ => false,
        }
    }

    /// `$class->getMethods()`: the class's own methods, then those of
    /// its parents it does not override.
    fn get_methods(&self, class: &ClassMetadata) -> Vec<MethodMetadata> {
        let mut methods: Vec<MethodMetadata> = Vec::new();
        let mut current = Some(Arc::new(class.clone()));
        while let Some(c) = current {
            for method in &c.methods {
                let key = method.name.to_ascii_lowercase();
                if !methods.iter().any(|m| m.name.to_ascii_lowercase() == key) {
                    methods.push(method.clone());
                }
            }
            current = c.parent.as_deref().and_then(|p| self.classes.class(p));
        }
        methods
    }

    /// `addRoute($collection, $attr, $globals, $class, $method)`: whether it added a
    /// route (an attribute for another environment adds none).
    fn add_route(
        &self,
        collection: &mut RouteCollection,
        attr: &RouteAttribute,
        globals: &Globals,
        class: &ClassMetadata,
        method: &MethodMetadata,
    ) -> Result<bool, Error> {
        if !attr.envs.is_empty() && !attr.envs.iter().any(|e| self.is_env(e)) {
            return Ok(false);
        }

        let name = match &attr.name {
            Some(name) => name.clone(),
            None => self.get_default_route_name(class, method),
        };
        let name = PhpString::from([globals.name.as_bytes(), name.as_bytes()].concat());

        for (placeholder, requirement) in attr.requirements.iter() {
            if let Key::Int(placeholder) = placeholder {
                return Err(php_invalid_argument(format!(
                    "A placeholder name must be a string ({placeholder} given). Did you forget to specify the placeholder key for the requirement \"{}\" of route \"{}\" in \"{}::{}()\"?",
                    lossy(crate::attribute::string_value(requirement).as_bytes()),
                    lossy(name.as_bytes()),
                    class.name,
                    method.name
                )));
            }
        }

        let mut defaults = array_replace(&globals.defaults, &attr.defaults);
        let requirements = array_replace(&globals.requirements, &attr.requirements);
        let options = array_replace(&globals.options, &attr.options);
        let schemes = merge_unique(&globals.schemes, &attr.schemes);
        let methods = merge_unique(&globals.methods, &attr.methods);

        let host = attr.host.clone().unwrap_or_else(|| globals.host.clone());
        let condition = attr
            .condition
            .clone()
            .unwrap_or_else(|| globals.condition.clone());
        let priority = attr.priority.unwrap_or(globals.priority);

        let paths = Self::paths(attr, globals, class, method)?;

        map_parameter_defaults(&mut defaults, method, &paths)?;

        for (locale, path) in &paths {
            let arguments = Arguments {
                defaults: defaults.clone(),
                requirements: requirements.clone(),
                options: options.clone(),
                host: host.clone(),
                schemes: schemes.clone(),
                methods: methods.clone(),
                condition: condition.clone(),
            };
            let mut route = self.subclass.create_route(path.clone(), arguments)?;
            self.subclass
                .configure_route(&mut route, class, method, attr)?;
            if is_locale(locale) {
                let locale_string = key_string(locale);
                let locale_value = match locale {
                    Key::Int(i) => Value::Int(*i),
                    Key::Str(s) => Value::String(s.clone()),
                };
                route.set_default(b"_locale", locale_value)?;
                route.set_requirement(b"_locale", &preg_quote(locale_string.as_bytes(), None))?;
                route.set_default(b"_canonical_route", Value::String(name.clone()))?;
                let route_name = [name.as_bytes(), b".", locale_string.as_bytes()].concat();
                collection.add(PhpString::from(route_name), route, priority);
            } else {
                collection.add(name.clone(), route, priority);
            }
        }

        for alias_attribute in &attr.aliases {
            let alias_name = match alias_attribute {
                RouteAlias::Name(name) => name.clone(),
                RouteAlias::Deprecated(deprecated) => deprecated.alias_name.clone(),
            };
            for (locale, _) in &paths {
                let suffix = if is_locale(locale) {
                    [b".".as_slice(), key_string(locale).as_bytes()].concat()
                } else {
                    Vec::new()
                };
                let alias = collection.add_alias(
                    &[alias_name.as_bytes(), &suffix].concat(),
                    &[name.as_bytes(), &suffix].concat(),
                )?;
                if let RouteAlias::Deprecated(deprecated) = alias_attribute {
                    alias.set_deprecated(
                        deprecated.package.clone(),
                        deprecated.version.clone(),
                        deprecated.message.clone(),
                    )?;
                }
            }
        }
        Ok(true)
    }

    /// The paths of a route, by locale (`0` for one without).
    fn paths(
        attr: &RouteAttribute,
        globals: &Globals,
        class: &ClassMetadata,
        method: &MethodMetadata,
    ) -> Result<Vec<(Key, PhpString)>, Error> {
        let prefix_paths = &globals.localized_paths;
        let prefix = globals.path.clone().unwrap_or_default();
        let concat = |a: &[u8], b: &[u8]| Value::String(PhpString::from([a, b].concat()));
        let mut paths = PhpArray::new();
        match &attr.path {
            RoutePath::Localized(path) => {
                if prefix_paths.is_empty() {
                    for (locale, locale_path) in path.iter() {
                        paths.insert(
                            locale.clone(),
                            concat(
                                prefix.as_bytes(),
                                crate::attribute::string_value(locale_path).as_bytes(),
                            ),
                        );
                    }
                } else {
                    let missing: Vec<String> = prefix_paths
                        .iter()
                        .filter(|(k, _)| path.get(k).is_none())
                        .map(|(k, _)| lossy(key_string(k).as_bytes()))
                        .collect();
                    if !missing.is_empty() {
                        return Err(php_logic(format!(
                            "Route to \"{}\" is missing paths for locale(s) \"{}\".",
                            format_args!("{}::{}", class.name, method.name),
                            missing.join("\", \"")
                        )));
                    }
                    for (locale, locale_path) in path.iter() {
                        let Some(locale_prefix) = prefix_paths
                            .get(locale)
                            .filter(|p| !matches!(p, Value::Null))
                        else {
                            return Err(php_logic(format!(
                                "Route to \"{}\" with locale \"{}\" is missing a corresponding prefix in class \"{}\".",
                                method.name,
                                lossy(key_string(locale).as_bytes()),
                                class.name
                            )));
                        };
                        paths.insert(
                            locale.clone(),
                            concat(
                                crate::attribute::string_value(locale_prefix).as_bytes(),
                                crate::attribute::string_value(locale_path).as_bytes(),
                            ),
                        );
                    }
                }
            }
            path => {
                let path = match path {
                    RoutePath::Path(p) => p.clone(),
                    _ => PhpString::default(),
                };
                if prefix_paths.is_empty() {
                    paths.insert(Key::Int(0), concat(prefix.as_bytes(), path.as_bytes()));
                } else {
                    for (locale, locale_prefix) in prefix_paths.iter() {
                        paths.insert(
                            locale.clone(),
                            concat(
                                crate::attribute::string_value(locale_prefix).as_bytes(),
                                path.as_bytes(),
                            ),
                        );
                    }
                }
            }
        }
        Ok(paths
            .iter()
            .map(|(k, v)| (k.clone(), crate::attribute::string_value(v)))
            .collect())
    }

    /// `getDefaultRouteName($class, $method)`.
    fn get_default_route_name(&self, class: &ClassMetadata, method: &MethodMetadata) -> PhpString {
        let name = format!("{}_{}", class.name.replace('\\', "_"), method.name);
        // mb_strtolower() of valid UTF-8, strtolower() otherwise; a
        // Rust string is valid UTF-8.
        let mut name = name.to_lowercase();
        let index = self.default_route_index.fetch_add(1, Ordering::Relaxed);
        if index > 0 {
            name = format!("{name}_{index}");
        }
        self.subclass
            .default_route_name(PhpString::from(name), class, method)
    }

    /// `getGlobals($class)`.
    fn get_globals(&self, class: &ClassMetadata) -> Result<Globals, Error> {
        let mut globals = Globals::default();
        let route_attribute_class = self.route_attribute_class();
        let Some(attribute) = class
            .attributes
            .iter()
            .find(|a| self.classes.is_a(&a.class, &route_attribute_class))
        else {
            return Ok(globals);
        };
        let attr = self.new_instance(attribute)?;
        if let Some(name) = attr.name {
            globals.name = name;
        }
        match attr.path {
            RoutePath::Path(path) => {
                globals.path = Some(path);
                globals.localized_paths = PhpArray::new();
            }
            RoutePath::Localized(paths) => globals.localized_paths = paths,
            RoutePath::None => globals.localized_paths = PhpArray::new(),
        }
        globals.requirements = attr.requirements;
        globals.options = attr.options;
        globals.defaults = attr.defaults;
        globals.schemes = attr.schemes;
        globals.methods = attr.methods;
        if let Some(host) = attr.host {
            globals.host = host;
        }
        if let Some(condition) = attr.condition {
            globals.condition = condition;
        }
        globals.priority = attr.priority.unwrap_or(0);
        globals.env = Some(attr.envs);

        for (placeholder, requirement) in globals.requirements.iter() {
            if let Key::Int(placeholder) = placeholder {
                return Err(php_invalid_argument(format!(
                    "A placeholder name must be a string ({placeholder} given). Did you forget to specify the placeholder key for the requirement \"{}\" in \"{}\"?",
                    lossy(crate::attribute::string_value(requirement).as_bytes()),
                    class.name
                )));
            }
        }
        Ok(globals)
    }

    /// `getAttributes($reflection)`: the route attributes, built.
    fn get_attributes(
        &self,
        attributes: &[AttributeMetadata],
    ) -> Result<Vec<RouteAttribute>, Error> {
        let route_attribute_class = self.route_attribute_class();
        attributes
            .iter()
            .filter(|a| self.classes.is_a(&a.class, &route_attribute_class))
            .map(|a| self.new_instance(a))
            .collect()
    }

    /// `$attribute->newInstance()`: the constructor of the attribute
    /// class, or of the parent it inherits its constructor from.
    fn new_instance(&self, attribute: &AttributeMetadata) -> Result<RouteAttribute, Error> {
        let mut current = attribute.class.clone();
        loop {
            let key = lowercase(&current);
            if let Some((_, constructor)) = self.constructors.iter().find(|(c, _)| *c == key) {
                return constructor(&attribute.arguments);
            }
            let class = self.classes.class(&current);
            let declares = class
                .as_ref()
                .is_some_and(|c| c.declared_method("__construct").is_some());
            match class.and_then(|c| c.parent.clone()) {
                Some(parent) if !declares => current = parent,
                _ => {
                    return Err(Error::new(
                        Class::NotPorted,
                        format!(
                            "The constructor of the route attribute class \"{}\" is not ported: give it to AttributeClassLoader::with_constructors().",
                            attribute.class
                        ),
                    ));
                }
            }
        }
    }
}

/// The defaults of the method's parameters that have one, under the
/// placeholder the first path that names them maps them to (unless the
/// defaults already set a non-null value): a scalar or `null`, or a
/// backed enum's value.
fn map_parameter_defaults(
    defaults: &mut PhpArray,
    method: &MethodMetadata,
    paths: &[(Key, PhpString)],
) -> Result<(), Error> {
    for parameter in &method.parameters {
        let is_set = defaults
            .get(&Key::from(parameter.name.as_str()))
            .is_some_and(|v| !matches!(v, Value::Null));
        let Some(default_value) = &parameter.default else {
            continue;
        };
        if is_set {
            continue;
        }
        let pattern = mapped_parameter_pattern(&parameter.name)?;
        for (_, path) in paths {
            let Some(placeholder) = mapped_placeholder(&pattern, path.as_bytes())? else {
                continue;
            };
            match default_value {
                Value::Null
                | Value::Bool(_)
                | Value::Int(_)
                | Value::Float(_)
                | Value::String(_) => {
                    defaults.insert(placeholder, default_value.clone());
                }
                Value::Object(object) => {
                    if let Some(case) = object.downcast_ref::<EnumCase>()
                        && let Some(value) = case.properties().get(&Key::from("value"))
                    {
                        defaults.insert(placeholder, value.clone());
                    }
                }
                _ => {}
            }
            break;
        }
    }

    Ok(())
}

/// `/\{(?|([^\}:<]++):%s(?:\.[^\}<]++)?|(%1$s))(?:<.*?>)?\}/` for a
/// parameter name. php-pcre has no branch reset group: the two
/// alternatives capture in groups 1 and 2.
fn mapped_parameter_pattern(name: &str) -> Result<Pcre, Error> {
    let quoted = lossy(&preg_quote(name.as_bytes(), None));
    let pattern =
        format!(r"/\{{(?:([^\}}:<]++):{quoted}(?:\.[^\}}<]++)?|({quoted}))(?:<.*?>)?\}}/");
    Pcre::new(pattern.as_bytes()).map_err(|e| Error::new(Class::NotPorted, e.to_string()))
}

/// The placeholder a path maps the parameter to (`$matches[1]`).
fn mapped_placeholder(pattern: &Pcre, path: &[u8]) -> Result<Option<PhpString>, Error> {
    let groups = pattern
        .captures_from(path, 0)
        .map_err(crate::route::match_error)?;
    Ok(groups.and_then(|groups| {
        groups
            .get(1)
            .copied()
            .flatten()
            .or_else(|| groups.get(2).copied().flatten())
            .map(|(start, end)| PhpString::from(&path[start..end]))
    }))
}

impl<S: AttributeClassLoaderSubclass + 'static> LoaderInterface for AttributeClassLoader<S> {
    fn class(&self) -> &str {
        self.subclass.class()
    }

    fn load(&self, resource: &Value, _type: Option<&[u8]>) -> Result<Value, ConfigError> {
        let class = string_of(resource, "class_exists", 1, "class")?;
        let collection = self.load_class(&class).map_err(cfg)?;
        Ok(RouteCollectionObject::new(collection).to_value())
    }

    fn supports(&self, resource: &Value, r#type: Option<&[u8]>) -> bool {
        matches!(resource, Value::String(s) if is_class_name(s.as_bytes()))
            && (no_type(r#type) || r#type == Some(b"attribute"))
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        Err(cfg(Error::new(
            Class::Logic,
            format!("The \"{CLASS}::getResolver()\" method must not be called."),
        )))
    }

    fn set_resolver(&self, _resolver: Arc<dyn LoaderResolverInterface>) {}

    fn into_any(self: Arc<Self>) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        Some(self)
    }
}
