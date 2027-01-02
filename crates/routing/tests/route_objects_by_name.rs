//! Routes, collections of routes and the request context that the PHP code
//! of an application uses by name, checked against
//! `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). Each case here makes the same calls as the recorder's
//! case of the same name.
//!
//! Upstream: none

use std::slice;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_routing::request_context::RequestContext;
use php2rs_rustfony_routing::request_context_object::RequestContextObject;
use php2rs_rustfony_routing::route_collection::{ROUTE_COLLECTION_CLASS, RouteCollectionObject};
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::objects_by_name::{Case, ROUTING, actual, call, construct, make, recorded};

const ROUTE: &str = "Symfony\\Component\\Routing\\Route";

/// The `ShopRoutes` of the recorder: a collection of a class of the
/// application.
#[derive(Debug)]
struct ShopRoutes(Arc<RouteCollectionObject>);

impl PhpObject for ShopRoutes {
    fn class(&self) -> &'static str {
        "ShopRoutes"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "ShopRoutes" || class == ROUTE_COLLECTION_CLASS
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Case> {
        self.0.call_method(name, arguments)
    }
}

fn run(object: &Value, method: &str, arguments: &PhpArray) -> Case {
    let arguments: Vec<_> = arguments.values().cloned().collect();
    call(object, method, &arguments)
}

/// `$seen[] = $value`.
fn push(seen: &mut PhpArray, value: impl Into<Value>) {
    seen.push(value.into()).unwrap();
}

/// A method without arguments that does not throw.
fn get(object: &Value, method: &str) -> Value {
    call(object, method, &[]).unwrap()
}

/// A method with one argument that does not throw.
fn get_of(object: &Value, method: &str, argument: &str) -> Value {
    call(object, method, &[argument.into()]).unwrap()
}

fn route(path: &str) -> Value {
    construct(ROUTE, &php_array![path]).unwrap()
}

fn collection(routes: &[(&str, &str)]) -> Value {
    let collection = construct(ROUTE_COLLECTION_CLASS, &PhpArray::new()).unwrap();
    for (name, path) in routes {
        run(&collection, "add", &php_array![*name, route(path)]).unwrap();
    }
    collection
}

/// `$routes->all()[$name]`.
fn of_all(routes: &Value, name: &str) -> Value {
    let all = get(routes, "all");
    let all = all.as_array().unwrap();
    all.get(&Key::from(name)).unwrap().clone()
}

/// `array_keys($object->$method())`.
fn keys(object: &Value, method: &str) -> Value {
    let all = get(object, method);
    let keys = all
        .as_array()
        .unwrap()
        .iter()
        .map(|(name, _)| name.to_value());
    PhpArray::list(keys).into()
}

/// `route_values()` of the recorder.
fn route_values(route: &Value) -> Value {
    let getters = [
        "getPath",
        "getHost",
        "getSchemes",
        "getMethods",
        "getDefaults",
        "getRequirements",
        "getOptions",
        "getCondition",
    ];
    PhpArray::list(getters.map(|getter| get(route, getter))).into()
}

/// `array_map(route_values(...), $routes->all())`.
fn all_values(routes: &Value) -> PhpArray {
    let all = get(routes, "all");
    let all = all.as_array().unwrap();
    all.iter()
        .map(|(name, route)| (name.clone(), route_values(route)))
        .collect()
}

/// `ownRoutes()` of the recorder's loader.
pub(crate) fn own_routes() -> Value {
    let routes = collection(&[("first", "/first")]);
    let own = construct(ROUTE, &php_array!["/own", php_array!["x" => 1]]).unwrap();
    run(&routes, "add", &php_array!["own", own, 3]).unwrap();
    let alias = run(&routes, "addAlias", &php_array!["other", "own"]).unwrap();
    let message = php_array!["shop", "1.0", "Not %alias_id%."];
    run(&alias, "setDeprecated", &message).unwrap();
    Value::new_object(ShopRoutes(RouteCollectionObject::of(&routes).unwrap()))
}

fn a_route() -> Case {
    let route = construct(
        ROUTE,
        &php_array![
            "/shop/{id<\\d+>?5}",
            php_array!["a" => 1],
            php_array!["b" => "^x$"],
            php_array!["c" => true],
            "{sub}.example.org",
            "HTTPS",
            php_array!["get", "post"],
            "c == 1"
        ],
    )?;
    let mut seen = php_array![
        route_values(&route),
        get_of(&route, "hasScheme", "https"),
        get_of(&route, "hasOption", "c"),
        get_of(&route, "getOption", "none"),
        get_of(&route, "getDefault", "id"),
        get_of(&route, "hasDefault", "none"),
        get_of(&route, "getRequirement", "id"),
        get_of(&route, "hasRequirement", "none")
    ];
    let calls = [
        ("setPath", php_array!["new/{x}"]),
        ("setHost", php_array![Value::Null]),
        ("setSchemes", php_array![PhpArray::new()]),
        ("setMethods", php_array!["put"]),
        ("setOption", php_array!["d", 2]),
        ("addOptions", php_array![php_array!["e" => 3]]),
        ("setDefault", php_array!["f", Value::Null]),
        ("addDefaults", php_array![php_array!["g" => 4]]),
        ("setRequirement", php_array!["x", "[a-z]"]),
        ("addRequirements", php_array![php_array!["y" => "z"]]),
        ("addCondition", php_array!["d == 2"]),
    ];
    let mut same = route.clone();
    for (method, arguments) in calls {
        same = run(&same, method, &arguments)?;
    }
    push(
        &mut seen,
        Value::from(php_array![same.identical(&route), route_values(&route)]),
    );
    run(&route, "setOptions", &php_array![php_array!["only" => 1]])?;
    run(&route, "setDefaults", &php_array![php_array!["one" => 1]])?;
    run(
        &route,
        "setRequirements",
        &php_array![php_array!["r" => "s"]],
    )?;
    run(&route, "setCondition", &php_array![""])?;
    push(&mut seen, route_values(&route));
    Ok(seen.into())
}

fn a_compiled_route() -> Case {
    let route = construct(
        ROUTE,
        &php_array![
            "/shop/{id}/{name}",
            php_array!["name" => "x"],
            php_array!["id" => "\\d+"],
            PhpArray::new(),
            "{sub}.example.org"
        ],
    )?;
    let compiled = get(&route, "compile");
    let mut seen = php_array![compiled.as_object().unwrap().class()];
    for getter in [
        "getStaticPrefix",
        "getRegex",
        "getHostRegex",
        "getTokens",
        "getHostTokens",
        "getVariables",
        "getPathVariables",
        "getHostVariables",
    ] {
        push(&mut seen, get(&compiled, getter));
    }
    Ok(seen.into())
}

fn a_collection() -> Case {
    let routes = collection(&[("first", "/first")]);
    let second = route("/second");
    run(&routes, "add", &php_array!["second", second.clone(), 5])?;
    run(&routes, "add", &php_array!["third", route("/third")])?;
    let object = routes.as_object().unwrap();
    let first = get_of(&routes, "get", "first");
    let mut seen = php_array![
        object.php_count().unwrap()?,
        get(&routes, "count"),
        keys(&routes, "all"),
        get_of(&routes, "get", "second").identical(&second),
        first.identical(&of_all(&routes, "first")),
        get_of(&routes, "get", "none"),
        get_of(&routes, "getPriority", "second"),
        get_of(&routes, "getPriority", "first")
    ];
    for iterated in [routes.clone(), get(&routes, "getIterator")] {
        for (name, route) in iterated.as_object().unwrap().traverse().unwrap()? {
            push(
                &mut seen,
                Value::from(php_array![name, get(&route, "getPath")]),
            );
        }
    }
    run(&routes, "remove", &php_array![php_array!["first", "none"]])?;
    run(&routes, "remove", &php_array!["third"])?;
    push(&mut seen, keys(&routes, "all"));
    Ok(seen.into())
}

fn a_shared_route() -> Case {
    let routes = collection(&[]);
    let a = route("/a");
    run(&routes, "add", &php_array!["a", a.clone()])?;
    run(&a, "setPath", &php_array!["/changed"])?;
    let of = |routes: &Value, name: &str| get_of(routes, "get", name);
    let mut seen = php_array![get(&of(&routes, "a"), "getPath")];
    run(&of(&routes, "a"), "setHost", &php_array!["example.org"])?;
    push(&mut seen, get(&a, "getHost"));
    let prefix = php_array!["/below", php_array!["d" => 1], php_array!["r" => "x"]];
    run(&routes, "addPrefix", &prefix)?;
    push(&mut seen, route_values(&a));
    let others = collection(&[]);
    call(&others, "addCollection", slice::from_ref(&routes))?;
    run(&a, "setMethods", &php_array!["GET"])?;
    let other = of(&others, "a");
    push(
        &mut seen,
        Value::from(php_array![get(&other, "getMethods"), other.identical(&a)]),
    );
    run(&others, "addNamePrefix", &php_array!["p_"])?;
    push(
        &mut seen,
        Value::from(php_array![
            keys(&others, "all"),
            of(&others, "p_a").identical(&a),
            keys(&routes, "all")
        ]),
    );
    let copy = RouteCollectionObject::of(&routes).unwrap().cloned();
    run(&of(&copy, "a"), "setPath", &php_array!["/copy"])?;
    push(
        &mut seen,
        Value::from(php_array![
            get(&a, "getPath"),
            get(&of(&copy, "a"), "getPath")
        ]),
    );
    run(&routes, "add", &php_array!["a", route("/other")])?;
    run(&a, "setPath", &php_array!["/gone"])?;
    push(&mut seen, get(&of(&routes, "a"), "getPath"));
    Ok(seen.into())
}

fn changes_of_all_routes() -> Case {
    let routes = collection(&[("a", "/a"), ("b", "/b")]);
    run(
        &get_of(&routes, "get", "b"),
        "setCondition",
        &php_array!["x"],
    )?;
    let calls = [
        (
            "setHost",
            php_array![
                "{h}.org",
                php_array!["h" => "shop"],
                php_array!["h" => "shop|home"]
            ],
        ),
        ("addDefaults", php_array![php_array!["d" => 1]]),
        ("addRequirements", php_array![php_array!["r" => "x"]]),
        ("addOptions", php_array![php_array!["o" => 2]]),
        ("setSchemes", php_array!["https"]),
        ("setMethods", php_array![php_array!["POST", "put"]]),
        ("addCondition", php_array!["y"]),
    ];
    for (method, arguments) in calls {
        run(&routes, method, &arguments)?;
    }
    let mut seen = all_values(&routes);
    run(&routes, "setCondition", &php_array![Value::Null])?;
    push(&mut seen, get(&get_of(&routes, "get", "b"), "getCondition"));
    Ok(seen.into())
}

fn an_alias() -> Case {
    let routes = collection(&[("a", "/a")]);
    let alias = run(&routes, "addAlias", &php_array!["b", "a"])?;
    let mut seen = php_array![
        get(&alias, "getId"),
        get(&alias, "isDeprecated"),
        get_of(&routes, "get", "b").identical(&get_of(&routes, "get", "a")),
        get_of(&routes, "getAlias", "none")
    ];
    let message = php_array!["shop", "1.0", "Not %alias_id%."];
    run(&alias, "setDeprecated", &message)?;
    let aliases = get(&routes, "getAliases");
    let found = aliases.as_array().unwrap().values().next().unwrap().clone();
    push(
        &mut seen,
        Value::from(php_array![
            get(&get_of(&routes, "getAlias", "b"), "isDeprecated"),
            get_of(&found, "getDeprecation", "b"),
            keys(&routes, "getAliases")
        ]),
    );
    Ok(seen.into())
}

fn a_circular_alias() -> Case {
    let routes = collection(&[]);
    run(&routes, "addAlias", &php_array!["a", "b"])?;
    run(&routes, "addAlias", &php_array!["b", "a"])?;
    run(&routes, "get", &php_array!["a"])
}

fn no_route() -> Case {
    let object = Value::new_object(StdClass::default());
    run(&collection(&[]), "add", &php_array!["a", object])
}

fn the_request_of_a_context() -> Case {
    let arguments = Create {
        method: Some("PUT".into()),
        ..Create::default()
    };
    let request = Request::create_with("https://example.org:8443/a/b?c=d", arguments)
        .map_err(|error| Thrown::new("Error", error.to_string(), 0))?;
    let request = RequestObject::value(RequestHandle::new(request));
    let context = RequestContextObject::value(RequestContext::default());
    let same = run(&context, "fromRequest", &php_array![request])?;
    let mut seen = php_array![same.identical(&context)];
    for getter in [
        "getScheme",
        "getHost",
        "getHttpPort",
        "getHttpsPort",
        "getPathInfo",
        "getQueryString",
        "getMethod",
        "getBaseUrl",
    ] {
        push(&mut seen, get(&context, getter));
    }
    Ok(seen.into())
}

fn own_collection_of_a_loader() -> Case {
    let loader = make(ROUTING, [php_array!["a" => 1], PhpArray::new()]);
    let routes = run(&loader, "load", &php_array!["own.shop"])?;
    let alias = get_of(&routes, "getAlias", "other");
    Ok(php_array![
        all_values(&routes),
        get_of(&routes, "getPriority", "own"),
        get(&alias, "getId"),
        get_of(&alias, "getDeprecation", "other")
    ]
    .into())
}

#[rstest]
#[case::a_route("a_route", a_route())]
#[case::a_compiled_route("a_compiled_route", a_compiled_route())]
#[case::an_empty_requirement(
    "an_empty_requirement",
    run(&route("/"), "setRequirement", &php_array!["a", "^$"])
)]
#[case::a_route_without_an_array(
    "a_route_without_an_array",
    construct(ROUTE, &php_array!["/", "text"])
)]
#[case::a_collection("a_collection", a_collection())]
#[case::a_shared_route("a_shared_route", a_shared_route())]
#[case::changes_of_all_routes("changes_of_all_routes", changes_of_all_routes())]
#[case::an_alias("an_alias", an_alias())]
#[case::an_alias_of_itself(
    "an_alias_of_itself",
    run(&collection(&[]), "addAlias", &php_array!["a", "a"])
)]
#[case::a_circular_alias("a_circular_alias", a_circular_alias())]
#[case::no_route("no_route", no_route())]
#[case::the_request_of_a_context("the_request_of_a_context", the_request_of_a_context())]
#[case::own_collection_of_a_loader("own_collection_of_a_loader", own_collection_of_a_loader())]
fn a_route_is_as_in_php(#[case] name: &str, #[case] case: Case) {
    assert_eq!(actual(case), recorded(name));
}
