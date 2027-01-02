//! The loaders of Config and Routing with a loader that an application
//! wrote, called by name on PHP values, checked against
//! `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). Each case here makes the same calls as the recorder's
//! case of the same name.
//!
//! Upstream: none

use std::slice;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_routing::dependency_injection::services::register_classes;
use php2rs_rustfony_routing::route::{Arguments, Route};
use php2rs_rustfony_routing::route_collection::{RouteCollection, RouteCollectionObject};
use rstest::rstest;
use symfony_dependency_injection::Container;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_object::RequestObject;

use crate::route_objects_by_name::own_routes;

const RESOLVER: &str = "Symfony\\Component\\Config\\Loader\\LoaderResolver";
const CONFIG: &str = "Symfony\\Component\\Config\\Loader\\DelegatingLoader";
pub(crate) const ROUTING: &str = "Symfony\\Component\\Routing\\Loader\\DelegatingLoader";

const ROUTER: &str = "Symfony\\Component\\Routing\\DependencyInjection\\Router";

pub(crate) type Case = Result<Value, Thrown>;

pub(crate) fn recorded(name: &str) -> Outcome {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("data/objects_by_name.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    match outcome(&case["outcome"]).unwrap() {
        // where PHP called the method from
        Outcome::Throws { class, message } => Outcome::Throws {
            class,
            message: message.split(", called in").next().unwrap().to_owned(),
        },
        value @ Outcome::Value(_) => value,
    }
}

/// `ShopLoader` of the recorder.
#[derive(Debug, Default)]
struct ShopLoader {
    resolver: Mutex<Value>,
}

impl ShopLoader {
    fn load(&self, resource: &Value, r#type: &Value) -> Case {
        let name = resource.to_php_string().unwrap();
        Ok(match &*name.to_string_lossy() {
            "refused.shop" => {
                let mut thrown = Thrown::new("DomainException", "No such shop.", 7);
                let cause = Thrown::new("LogicException", "The cause.", 0);
                thrown.previous = Some(Box::new(cause));
                return Err(thrown);
            }
            name @ ("routes.shop" | "post.shop") => {
                let mut routes = RouteCollection::new();
                let mut route = Route::with("/shop", Arguments::default()).unwrap();
                if name == "post.shop" {
                    route.set_methods(["POST"]);
                }
                routes.add("shop", route, 0);
                RouteCollectionObject::new(routes).to_value()
            }
            "own.shop" => own_routes(),
            "imports.shop" => {
                let resolver = self.resolver.lock().unwrap().clone();
                let loader = call(&resolver, "resolve", &["other.shop".into(), "shop".into()])?;
                let other = call(&loader, "load", &["other.shop".into()])?;
                php_array!["imported", other].into()
            }
            _ => php_array![resource.clone(), r#type.clone()].into(),
        })
    }
}

impl PhpObject for ShopLoader {
    fn class(&self) -> &'static str {
        "ShopLoader"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Symfony\\Component\\Config\\Loader\\LoaderInterface"
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Case> {
        let argument = |position: usize| arguments.get(position).cloned().unwrap_or_default();
        Some(match name {
            "load" => self.load(&argument(0), &argument(1)),
            "supports" => match argument(0) {
                Value::String(name) if name.as_bytes() == b"broken" => {
                    Err(Thrown::new("DomainException", "The file is broken.", 8))
                }
                Value::String(name) => Ok(name.as_bytes().ends_with(b".shop").into()),
                _ => Ok(false.into()),
            },
            "getResolver" => Ok(self.resolver.lock().unwrap().clone()),
            "setResolver" => {
                *self.resolver.lock().unwrap() = argument(0);
                Ok(Value::Null)
            }
            _ => return None,
        })
    }
}

pub(crate) fn call(value: &Value, method: &str, arguments: &[Value]) -> Case {
    let object = value.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

/// `new $class(...$arguments)` as the container makes it.
pub(crate) fn construct(class: &str, arguments: &PhpArray) -> Case {
    let mut classes = ClassRegistry::new();
    register_classes(&mut classes);
    let class = classes.class(class).unwrap();
    let constructor = class.constructor.as_ref().unwrap();
    constructor
        .call(arguments)
        .map_err(|error| Thrown::new(error.class(), error.message(), error.code()))
}

/// The loader `$class` with a `ShopLoader` in its resolver.
pub(crate) fn make(class: &str, rest: [PhpArray; 2]) -> Value {
    let loaders = php_array![Value::new_object(ShopLoader::default())];
    let resolver = construct(RESOLVER, &php_array![loaders]).unwrap();
    let [options, requirements] = rest;
    let arguments = if class == ROUTING {
        php_array![resolver, options, requirements]
    } else {
        php_array![resolver]
    };
    construct(class, &arguments).unwrap()
}

fn load(class: &str, arguments: &[Value]) -> Case {
    call(&make(class, Default::default()), "load", arguments)
}

/// The class, the message, the code and the cause of what `load()` throws.
fn thrown(class: &str, resource: &str) -> Value {
    let thrown = load(class, &[resource.into()]).unwrap_err();
    let previous = thrown.previous.map_or(Value::Null, |previous| {
        php_array![previous.class, previous.message].into()
    });
    php_array![thrown.class, thrown.message, thrown.code, previous].into()
}

fn routes() -> Case {
    let loader = make(ROUTING, [php_array!["a" => 1], php_array!["b" => "2"]]);
    let routes = call(&loader, "load", &["routes.shop".into()])?;
    let routes = RouteCollectionObject::of(&routes).unwrap();
    let routes = routes.lock();
    let route = routes.get(b"shop").unwrap().unwrap();
    Ok(php_array![
        route.path().clone(),
        route.option(b"a").cloned().unwrap(),
        route.requirements().clone()
    ]
    .into())
}

/// `(new Router($container, 'post.shop'))->matchRequest($request)`.
fn match_request(method: &str) -> Case {
    let loader = make(ROUTING, Default::default());
    let container = Container::new(None);
    container.set("routing.loader", Some(loader)).unwrap();
    let router = construct(ROUTER, &php_array![Value::Object(container), "post.shop"])?;
    let mut request = Request::create("/shop").unwrap();
    request.set_method(method);
    call(
        &router,
        "matchRequest",
        &[RequestObject::value(Handle::new(request))],
    )
}

fn allowed_methods() -> Value {
    let thrown = match_request("GET").unwrap_err();
    thrown.property("allowedMethods").cloned().unwrap()
}

fn supports() -> Case {
    let loader = make(CONFIG, Default::default());
    let ask = |resource: Value| call(&loader, "supports", slice::from_ref(&resource));
    Ok(php_array![
        ask("a.shop".into())?,
        ask("a.other".into())?,
        ask(Value::Null)?
    ]
    .into())
}

fn the_same_object() -> Case {
    let loader = Value::new_object(ShopLoader::default());
    let resolver = construct(RESOLVER, &PhpArray::new())?;
    call(&resolver, "addLoader", slice::from_ref(&loader))?;
    let found = call(&resolver, "resolve", &["a.shop".into()])?;
    let loaders = call(&resolver, "getLoaders", &[])?;
    let first = loaders.as_array().unwrap().values().next().unwrap().clone();
    Ok(php_array![
        loader.identical(&found),
        loader.identical(&first),
        call(&resolver, "resolve", &["a.other".into()])?
    ]
    .into())
}

fn not_a_loader() -> Case {
    let resolver = construct(RESOLVER, &PhpArray::new())?;
    call(
        &resolver,
        "addLoader",
        &[Value::new_object(StdClass::default())],
    )
}

/// The outcome of a case, as the recorder writes it.
pub(crate) fn actual(case: Case) -> Outcome {
    match case {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class.clone(),
            message: thrown.message.to_string_lossy().into_owned(),
        },
    }
}

#[rstest]
#[case::load("load", load(CONFIG, &["a.shop".into(), "some".into()]))]
#[case::load_without_a_type("load_without_a_type", load(CONFIG, &["a.shop".into()]))]
#[case::load_an_unknown_resource(
    "load_an_unknown_resource",
    load(CONFIG, &["a.other".into(), "some".into()])
)]
#[case::import_with_the_resolver(
    "import_with_the_resolver",
    load(CONFIG, &["imports.shop".into()])
)]
#[case::load_throws("load_throws", Ok(thrown(CONFIG, "refused.shop")))]
#[case::supports_throws("supports_throws", Ok(thrown(CONFIG, "broken")))]
#[case::routing_load_throws("routing_load_throws", Ok(thrown(ROUTING, "refused.shop")))]
#[case::routing_supports_throws("routing_supports_throws", Ok(thrown(ROUTING, "broken")))]
#[case::routes("routes", routes())]
#[case::match_a_request("match_a_request", match_request("POST"))]
#[case::match_a_request_with_another_method(
    "match_a_request_with_another_method",
    Ok(allowed_methods())
)]
#[case::supports("supports", supports())]
#[case::the_same_object("the_same_object", the_same_object())]
#[case::not_a_loader("not_a_loader", not_a_loader())]
#[case::not_a_resolver(
    "not_a_resolver",
    construct(CONFIG, &php_array![Value::new_object(StdClass::default())])
)]
fn a_loader_of_an_application_works_as_in_php(#[case] name: &str, #[case] case: Case) {
    assert_eq!(actual(case), recorded(name));
}

/// PHP's cycle collector frees the loader, its resolver and the delegating
/// loader together.
#[rstest]
fn a_loader_of_an_application_is_freed() {
    let loader = Arc::new(ShopLoader::default());
    let weak = Arc::downgrade(&loader);
    let resolver = construct(RESOLVER, &php_array![php_array![Value::Object(loader)]]).unwrap();
    let delegating = construct(CONFIG, &php_array![resolver]).unwrap();
    drop(delegating);
    assert!(weak.upgrade().is_none());
}

/// A loader that something still holds keeps its resolver.
#[rstest]
fn a_loader_in_use_keeps_its_resolver() {
    let loader = Value::new_object(ShopLoader::default());
    let resolver = construct(RESOLVER, &php_array![php_array![loader.clone()]]).unwrap();
    drop(resolver);
    let resolver = call(&loader, "getResolver", &[]).unwrap();
    let found = call(&resolver, "resolve", &["a.shop".into()]).unwrap();
    assert!(loader.identical(&found));
}
