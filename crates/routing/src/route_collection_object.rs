//! A `RouteCollection` as a PHP object: the value a route loader returns
//! and the router keeps, with its methods by name for the PHP code of an
//! application. PHP passes objects by handle, so the collection is shared
//! and changed in place, behind a lock.
//!
//! A route that PHP code gets from the collection, or puts in it, stays the
//! same object: what the code changes in it, the collection sees at its
//! next use.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::object::ArrayIterator;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value, ops};
#[cfg(feature = "config")]
use symfony_config::resource::ResourceObject;

use crate::alias::Alias;
use crate::object_arguments::{Parameter, text, texts, thrown};
use crate::route::{self, Route};
use crate::route_collection::RouteCollection;
use crate::route_object::RouteObject;

/// `RouteCollection::class`.
pub const ROUTE_COLLECTION_CLASS: &str = "Symfony\\Component\\Routing\\RouteCollection";

/// `Alias::class`.
const ALIAS_CLASS: &str = "Symfony\\Component\\Routing\\Alias";

const METHODS: [&str; 24] = [
    "getIterator",
    "count",
    "add",
    "all",
    "get",
    "remove",
    "addCollection",
    "addPrefix",
    "addNamePrefix",
    "setHost",
    "setCondition",
    "addCondition",
    "addDefaults",
    "addRequirements",
    "addOptions",
    "setSchemes",
    "setMethods",
    "getResources",
    "addResource",
    "addAlias",
    "getAliases",
    "getAlias",
    "getPriority",
    "__clone",
];

/// The parameter `$name` of a method of `RouteCollection`.
const fn parameter(method: &'static str, position: usize, name: &'static str) -> Parameter {
    Parameter {
        class: ROUTE_COLLECTION_CLASS,
        method,
        position,
        name,
    }
}

/// A route of the collection that PHP code holds.
#[derive(Debug, Clone)]
struct Shared {
    name: PhpString,
    route: Arc<RouteObject>,
    /// The changes of the route that the collection has.
    seen: u64,
}

/// A shared `RouteCollection`.
#[derive(Debug)]
pub struct RouteCollectionObject {
    this: Weak<Self>,
    collection: Mutex<RouteCollection>,
    /// Locked only while `collection` is.
    shared: Mutex<Vec<Shared>>,
}

impl RouteCollectionObject {
    pub fn new(collection: RouteCollection) -> Arc<Self> {
        Self::with_shared(collection, Vec::new())
    }

    fn with_shared(collection: RouteCollection, shared: Vec<Shared>) -> Arc<Self> {
        Arc::new_cyclic(|this| Self {
            this: this.clone(),
            collection: Mutex::new(collection),
            shared: Mutex::new(shared),
        })
    }

    /// The collection, locked, with what PHP code changed in its routes.
    pub fn lock(&self) -> MutexGuard<'_, RouteCollection> {
        let mut collection = self
            .collection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for shared in self.shared().iter_mut() {
            let changes = shared.route.changes();
            if changes != shared.seen {
                shared.seen = changes;
                if let Some(route) = collection.own_route_mut(shared.name.as_bytes()) {
                    *route = shared.route.get();
                }
            }
        }
        collection
    }

    fn shared(&self) -> MutexGuard<'_, Vec<Shared>> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The object as a PHP value.
    pub fn to_value(self: &Arc<Self>) -> Value {
        Value::Object(self.clone())
    }

    /// `$value instanceof RouteCollection`: the object. A class of the
    /// application that extends `RouteCollection` gives a copy of its
    /// routes, aliases and resources.
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        let Value::Object(object) = value else {
            return None;
        };
        let any: Arc<dyn std::any::Any + Send + Sync> = object.clone();
        any.downcast::<Self>()
            .ok()
            .or_else(|| copied(&**object).map(Self::new))
    }

    /// A copy, as `clone $collection` makes it: with its own routes.
    pub fn cloned(&self) -> Value {
        Self::new(self.lock().clone()).to_value()
    }

    /// The object of the route `name`, the same one each time.
    fn object(&self, name: &PhpString, route: &Route) -> Value {
        let mut shared = self.shared();
        let known = shared.iter().find(|shared| shared.name == *name);
        if let Some(known) = known {
            known.route.refresh(route);
            return Value::Object(known.route.clone());
        }
        let object = RouteObject::new(route.clone());
        shared.push(Shared {
            name: name.clone(),
            route: object.clone(),
            seen: 0,
        });
        Value::Object(object)
    }

    /// Keeps the object `route` as that of the route `name`.
    fn share(&self, name: PhpString, route: Arc<RouteObject>) {
        let mut shared = self.shared();
        shared.retain(|shared| shared.name != name);
        let seen = route.changes();
        shared.push(Shared { name, route, seen });
    }

    /// Gives the objects of the routes what the collection has now.
    fn refresh(&self, collection: &RouteCollection) {
        self.shared().retain(|shared| {
            let route = collection.own_route(shared.name.as_bytes());
            if let Some(route) = route {
                shared.route.refresh(route);
            }
            route.is_some()
        });
    }

    /// `all()`.
    fn all(&self) -> PhpArray {
        let collection = self.lock();
        let all = collection.all();
        all.into_iter()
            .map(|(name, route)| {
                let key = Key::from_bytes(name.as_bytes());
                (key, self.object(name, route))
            })
            .collect()
    }

    /// `add($name, $route, $priority)`.
    fn add(&self, arguments: &[Value]) -> Result<(), Thrown> {
        let name = text(arguments, 0);
        let given = arguments.get(1).cloned().unwrap_or_default();
        let Some(route) = RouteObject::route_of(&given)? else {
            return Err(parameter("add", 1, "route").wrong_type(route::CLASS, &given));
        };
        let priority = arguments.get(2).map_or(0, ops::to_int);
        let mut collection = self.lock();
        collection.add(name.clone(), route, priority);
        if let Some(object) = RouteObject::of(&given) {
            self.share(name, object);
        } else {
            self.refresh(&collection);
        }
        Ok(())
    }

    /// `addCollection($collection)`.
    fn add_collection(&self, arguments: &[Value]) -> Result<(), Thrown> {
        let given = arguments.first().cloned().unwrap_or_default();
        let Some(other) = Self::of(&given) else {
            let parameter = parameter("addCollection", 0, "collection");
            return Err(parameter.wrong_type(ROUTE_COLLECTION_CLASS, &given));
        };
        // Not both locks at once: a collection can be added to itself.
        let added = other.lock().clone();
        let objects = other.shared().clone();
        let mut collection = self.lock();
        collection.add_collection(added);
        for object in objects {
            self.share(object.name, object.route);
        }
        self.refresh(&collection);
        Ok(())
    }

    /// Runs a method that changes the collection; `None` for the name of
    /// another method.
    fn change(&self, name: &str, arguments: &[Value]) -> Option<Result<(), Thrown>> {
        match name {
            "add" => return Some(self.add(arguments)),
            "addcollection" => return Some(self.add_collection(arguments)),
            _ => {}
        }
        let mut collection = self.lock();
        let given = |method, i, name| parameter(method, i, name).array(arguments);
        let first = text(arguments, 0);
        let first = first.as_bytes();
        let result = match name {
            "remove" => {
                let names = texts(arguments, 0);
                let names: Vec<_> = names.iter().map(PhpString::as_bytes).collect();
                collection.remove_all(&names);
                Ok(())
            }
            "addprefix" | "sethost" => {
                let is_prefix = name == "addprefix";
                let method = if is_prefix { "addPrefix" } else { "setHost" };
                let given = given(method, 1, "defaults")
                    .and_then(|defaults| Ok((defaults, given(method, 2, "requirements")?)));
                match given {
                    Ok((defaults, requirements)) if is_prefix => {
                        collection.add_prefix(first, &defaults, &requirements)
                    }
                    Ok((defaults, requirements)) => {
                        collection.set_host(first, &defaults, &requirements)
                    }
                    Err(thrown) => return Some(Err(thrown)),
                }
            }
            "addnameprefix" => {
                for shared in self.shared().iter_mut() {
                    shared.name = [first, shared.name.as_bytes()].concat().into();
                }
                collection.add_name_prefix(first)
            }
            "setcondition" => {
                collection.set_condition(first);
                Ok(())
            }
            "addcondition" => {
                collection.add_condition(first);
                Ok(())
            }
            "adddefaults" => match given("addDefaults", 0, "defaults") {
                Ok(defaults) => collection.add_defaults(&defaults),
                Err(thrown) => return Some(Err(thrown)),
            },
            "addrequirements" => match given("addRequirements", 0, "requirements") {
                Ok(requirements) => collection.add_requirements(&requirements),
                Err(thrown) => return Some(Err(thrown)),
            },
            "addoptions" => match given("addOptions", 0, "options") {
                Ok(options) => {
                    collection.add_options(&options);
                    Ok(())
                }
                Err(thrown) => return Some(Err(thrown)),
            },
            "setschemes" | "setmethods" => {
                for route in collection.own_routes_mut() {
                    if name == "setschemes" {
                        route.set_schemes(texts(arguments, 0));
                    } else {
                        route.set_methods(texts(arguments, 0));
                    }
                }
                Ok(())
            }
            #[cfg(feature = "config")]
            "addresource" => {
                let given = arguments.first().cloned().unwrap_or_default();
                let Some(resource) = ResourceObject::of(&given) else {
                    let parameter = parameter("addResource", 0, "resource");
                    let wanted = "Symfony\\Component\\Config\\Resource\\ResourceInterface";
                    return Some(Err(parameter.wrong_type(wanted, &given)));
                };
                collection.add_resource(resource);
                Ok(())
            }
            _ => return None,
        };
        self.refresh(&collection);
        Some(result.map_err(|error| thrown(&error)))
    }

    /// The alias `name` as an object of this collection.
    fn alias(&self, name: PhpString) -> Value {
        self.this.upgrade().map_or(Value::Null, |collection| {
            Value::new_object(AliasObject { collection, name })
        })
    }
}

/// The collection that the getters of an object of the application give, or
/// `None` for another class.
fn copied(object: &dyn PhpObject) -> Option<RouteCollection> {
    if !object.instance_of(ROUTE_COLLECTION_CLASS) {
        return None;
    }
    let ask = |method: &str, arguments: &[Value]| object.call_method(method, arguments)?.ok();
    let pairs = |method: &str| match ask(method, &[]) {
        Some(Value::Array(array)) => array,
        _ => PhpArray::new(),
    };
    let mut collection = RouteCollection::new();
    for (name, route) in pairs("all").iter() {
        let name = PhpString::from(name.bytes().into_owned());
        let route = RouteObject::route_of(route).ok()??;
        let priority = ask("getPriority", &[Value::String(name.clone())]);
        collection.add(
            name,
            route,
            priority.map_or(0, |priority| ops::to_int(&priority)),
        );
    }
    for (name, alias) in pairs("getAliases").iter() {
        let ask = |method: &str, arguments: &[Value]| {
            alias.as_object()?.call_method(method, arguments)?.ok()
        };
        let id = ask("getId", &[])?.to_php_string()?;
        let made = collection.add_alias(&name.bytes(), id.as_bytes()).ok()?;
        if ask("isDeprecated", &[]).is_some_and(|is| is.is_truthy()) {
            let told = ask("getDeprecation", &["%alias_id%".into()])?;
            let of = |key: &str| {
                told.as_array()?
                    .get(&Key::from(key))
                    .and_then(Value::to_php_string)
            };
            made.set_deprecated(of("package")?, of("version")?, of("message")?)
                .ok()?;
        }
    }
    #[cfg(feature = "config")]
    for resource in pairs("getResources").values() {
        if let Some(resource) = ResourceObject::of(resource) {
            collection.add_resource(resource);
        }
    }
    Some(collection)
}

impl PhpObject for RouteCollectionObject {
    fn class(&self) -> &str {
        ROUTE_COLLECTION_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        ["IteratorAggregate", "Traversable", "Countable"]
            .iter()
            .any(|c| class.eq_ignore_ascii_case(c))
            || class.eq_ignore_ascii_case(ROUTE_COLLECTION_CLASS)
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        let count = self.lock().count();
        Some(Ok(i64::try_from(count).unwrap_or(i64::MAX)))
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        let all = self.all();
        let pairs = all
            .iter()
            .map(|(name, route)| (name.to_value(), route.clone()));
        Some(Ok(pairs.collect()))
    }

    fn methods(&self) -> Vec<String> {
        METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name = name.to_ascii_lowercase();
        Some(Ok(match name.as_str() {
            "getiterator" => Value::new_object(ArrayIterator::new(self.all())),
            "count" => return Some(self.php_count()?.map(Value::Int)),
            "all" => Value::Array(self.all()),
            "get" => {
                let collection = self.lock();
                let resolved = collection.resolve(text(arguments, 0).as_bytes());
                let name = match resolved {
                    Ok(name) => PhpString::from(name),
                    Err(error) => return Some(Err(thrown(&error))),
                };
                collection
                    .own_route(name.as_bytes())
                    .map_or(Value::Null, |route| self.object(&name, route))
            }
            #[cfg(feature = "config")]
            "getresources" => Value::Array(PhpArray::list(
                self.lock()
                    .resources()
                    .into_iter()
                    .map(ResourceObject::value),
            )),
            "addalias" => {
                let [name, alias] = [text(arguments, 0), text(arguments, 1)];
                let mut collection = self.lock();
                let added = collection.add_alias(name.as_bytes(), alias.as_bytes());
                if let Err(error) = added.map(|_| ()) {
                    return Some(Err(thrown(&error)));
                }
                self.refresh(&collection);
                self.alias(name)
            }
            "getaliases" => {
                let collection = self.lock();
                let names = collection.aliases().into_iter().map(|(name, _)| name);
                let aliases = names.map(|name| {
                    let key = Key::from_bytes(name.as_bytes());
                    (key, self.alias(name.clone()))
                });
                Value::Array(aliases.collect())
            }
            "getalias" => {
                let name = text(arguments, 0);
                match self.lock().alias(name.as_bytes()) {
                    Some(_) => self.alias(name),
                    None => Value::Null,
                }
            }
            "getpriority" => self
                .lock()
                .priority(text(arguments, 0).as_bytes())
                .map_or(Value::Null, Value::Int),
            _ => return Some(self.change(&name, arguments)?.map(|()| Value::Null)),
        }))
    }
}

/// An `Alias` of a collection as a PHP object, which reads and changes the
/// one in the collection.
#[derive(Debug)]
struct AliasObject {
    collection: Arc<RouteCollectionObject>,
    name: PhpString,
}

impl AliasObject {
    fn with<R>(&self, f: impl FnOnce(&mut Alias) -> R) -> Option<R> {
        let mut collection = self.collection.lock();
        collection.alias_mut(self.name.as_bytes()).map(f)
    }
}

impl PhpObject for AliasObject {
    fn class(&self) -> &str {
        ALIAS_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["getId", "setDeprecated", "isDeprecated", "getDeprecation"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let of = |i| text(arguments, i);
        Some(match name.to_ascii_lowercase().as_str() {
            "getid" => Ok(self
                .with(|alias| Value::String(alias.id().clone()))
                .unwrap_or_default()),
            "isdeprecated" => Ok(Value::Bool(
                self.with(|alias| alias.is_deprecated()).unwrap_or(false),
            )),
            "setdeprecated" => {
                let set = self.with(|alias| {
                    alias
                        .set_deprecated(of(0), of(1), of(2))
                        .map(|_| ())
                        .map_err(|error| thrown(&error))
                });
                set.unwrap_or(Ok(()))
                    .map(|()| self.collection.alias(self.name.clone()))
            }
            "getdeprecation" => {
                let told = self.with(|alias| alias.deprecation(of(0).as_bytes()));
                Ok(told.flatten().map_or(Value::Null, |told| {
                    let pairs = [
                        ("package", told.package),
                        ("version", told.version),
                        ("message", told.message),
                    ];
                    let pairs = pairs.map(|(key, text)| (Key::from(key), Value::String(text)));
                    Value::Array(pairs.into_iter().collect())
                }))
            }
            _ => return None,
        })
    }
}
