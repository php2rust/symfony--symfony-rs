//! Tests/Loader/PhpFileLoaderTest.php. Each PHP file of `Fixtures` the
//! tests load is ported in `loader_fixtures.rs` and registered on the
//! loader under its path. Tests skip, with a note, when `upstream/` is
//! not fetched.
//!
//! The attribute route loaders read the fixture classes as PHP's
//! reflection recorded them (`attribute_fixtures.rs`).
//!
//! Upstream: symfony/routing Tests/Loader/PhpFileLoaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_routing::loader::configurator::{ErrorSlot, RoutingConfigurator};
use php2rs_rustfony_routing::loader::{PhpFileLoader, YamlFileLoader};
use php2rs_rustfony_routing::route::Route;
use php2rs_rustfony_routing::route_collection::{RouteCollection, RouteCollectionObject};
use symfony_config::FileLocator;
use symfony_config::loader::{LoaderInterface, LoaderResolver};
use symfony_config::resource::FileResource;

use crate::common::{assert_collection_eq, has_glob_resource, loaded, routing_fixtures};
use crate::loader_fixtures::{self, register_php_fixtures};

/// A `PhpFileLoader` on `new FileLocator([$dir])` with the fixtures'
/// ports.
fn loader(fixtures: &str, dir: &str, env: Option<&str>) -> Arc<PhpFileLoader> {
    let loader = PhpFileLoader::new(Arc::new(FileLocator::new([dir])), env);
    register_php_fixtures(&loader, fixtures);
    loader
}

fn file_resource(path: &str) -> Arc<FileResource> {
    Arc::new(FileResource::new(path.as_bytes()).unwrap())
}

fn s(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::to_php_string)
        .map(|v| v.to_string_lossy().into_owned())
}

#[test]
fn testSupports() {
    let loader = PhpFileLoader::new(Arc::new(FileLocator::new(Vec::<&str>::new())), None);

    assert!(
        loader.supports(&Value::from("foo.php"), None),
        "->supports() returns true if the resource is loadable"
    );
    assert!(
        !loader.supports(&Value::from("foo.foo"), None),
        "->supports() returns true if the resource is loadable"
    );

    assert!(
        loader.supports(&Value::from("foo.php"), Some(b"php")),
        "->supports() checks the resource type if specified"
    );
    assert!(
        !loader.supports(&Value::from("foo.php"), Some(b"foo")),
        "->supports() checks the resource type if specified"
    );
}

#[test]
fn testLoadWithRoute() {
    let Some(f) = routing_fixtures() else { return };
    let loader = loader(&f, &f, None);
    let route_collection = loaded(&loader.load(&Value::from("validpattern.php"), None).unwrap());
    let routes = route_collection.all();

    assert_eq!(1, routes.len(), "One route is loaded");

    for (_, route) in routes {
        assert_eq!(b"/blog/{slug}", route.path().as_bytes());
        assert_eq!(
            Some("MyBlogBundle:Blog:show".to_owned()),
            s(route.default_value(b"_controller"))
        );
        assert_eq!(Some(&Value::Bool(true)), route.default_value(b"_stateless"));
        assert_eq!(b"{locale}.example.com", route.host().as_bytes());
        assert_eq!(
            Some("RouteCompiler".to_owned()),
            s(route.option(b"compiler_class"))
        );
        assert_eq!(
            crate::common::list(&["GET", "POST", "PUT", "OPTIONS"]),
            *route.methods()
        );
        assert_eq!(crate::common::list(&["https"]), *route.schemes());
    }
}

#[test]
fn testLoadWithImport() {
    let Some(f) = routing_fixtures() else { return };
    let loader = loader(&f, &f, None);
    let route_collection = loaded(
        &loader
            .load(&Value::from("validresource.php"), None)
            .unwrap(),
    );
    let routes = route_collection.all();

    assert_eq!(1, routes.len(), "One route is loaded");

    for (_, route) in routes {
        assert_eq!(b"/prefix/blog/{slug}", route.path().as_bytes());
        assert_eq!(
            Some("MyBlogBundle:Blog:show".to_owned()),
            s(route.default_value(b"_controller"))
        );
        assert_eq!(b"{locale}.example.com", route.host().as_bytes());
        assert_eq!(
            Some("RouteCompiler".to_owned()),
            s(route.option(b"compiler_class"))
        );
        assert_eq!(
            crate::common::list(&["GET", "POST", "PUT", "OPTIONS"]),
            *route.methods()
        );
        assert_eq!(crate::common::list(&["https"]), *route.schemes());
    }
}

#[test]
fn testThatDefiningVariableInConfigFileHasNoSideEffects() {
    let Some(f) = routing_fixtures() else { return };
    let loader = loader(&f, &f, None);
    let route_collection = loaded(
        &loader
            .load(&Value::from("with_define_path_variable.php"), None)
            .unwrap(),
    );
    let resources = route_collection.resources();
    assert_eq!(1, resources.len());
    let file_resource = &resources[0];
    assert_eq!(
        format!("{f}/with_define_path_variable.php").into_bytes(),
        file_resource.to_string()
    );
}

#[test]
fn testLoadingRouteWithDefaults() {
    let Some(f) = routing_fixtures() else { return };
    let routes = loaded(
        &loader(&f, &f, None)
            .load(&Value::from("defaults.php"), None)
            .unwrap(),
    );

    assert_eq!(1, routes.count());

    let defaults_route = routes.get(b"defaults").unwrap().unwrap();

    assert_eq!(b"/defaults", defaults_route.path().as_bytes());
    assert_eq!(
        Some("en".to_owned()),
        s(defaults_route.default_value(b"_locale"))
    );
    assert_eq!(
        Some("html".to_owned()),
        s(defaults_route.default_value(b"_format"))
    );
}

#[test]
fn testLoadingRouteWithCollectionDefaults() {
    let Some(f) = routing_fixtures() else { return };
    let routes = loaded(
        &loader(&f, &f, None)
            .load(&Value::from("collection-defaults.php"), None)
            .unwrap(),
    );

    assert_eq!(2, routes.count());

    let defaults_route = routes.get(b"defaultsA").unwrap().unwrap();
    assert_eq!(crate::common::list(&["GET"]), *defaults_route.methods());
    assert!(defaults_route.has_default(b"attribute"));
    assert_eq!(
        Some(&Value::Bool(true)),
        defaults_route.default_value(b"_stateless")
    );
    assert_eq!(b"/defaultsA", defaults_route.path().as_bytes());
    assert_eq!(
        Some("en".to_owned()),
        s(defaults_route.default_value(b"_locale"))
    );
    assert_eq!(
        Some("html".to_owned()),
        s(defaults_route.default_value(b"_format"))
    );

    // The second route has a specific method and is not stateless, overwriting the collection settings
    let defaults_route = routes.get(b"defaultsB").unwrap().unwrap();
    assert_eq!(crate::common::list(&["POST"]), *defaults_route.methods());
    assert!(defaults_route.has_default(b"attribute"));
    assert_eq!(
        Some(&Value::Bool(false)),
        defaults_route.default_value(b"_stateless")
    );
    assert_eq!(b"/defaultsB", defaults_route.path().as_bytes());
    assert_eq!(
        Some("en".to_owned()),
        s(defaults_route.default_value(b"_locale"))
    );
    assert_eq!(
        Some("html".to_owned()),
        s(defaults_route.default_value(b"_format"))
    );
}

/// The routes of `imported-with-defaults.*` once imported with the
/// importer's defaults.
pub fn imported_with_defaults_expected(f: &str, format: &str) -> RouteCollection {
    let mut expected_routes = RouteCollection::new();
    let mut locale_route = Route::new("/defaults/one").unwrap();
    locale_route
        .set_default(b"_locale", Value::from("g_locale"))
        .unwrap();
    locale_route
        .set_default(b"_format", Value::from("g_format"))
        .unwrap();
    locale_route
        .set_default(b"_stateless", Value::Bool(true))
        .unwrap();
    expected_routes.add("one", locale_route, 0);
    let mut format_route = Route::new("/defaults/two").unwrap();
    format_route
        .set_default(b"_locale", Value::from("g_locale"))
        .unwrap();
    format_route
        .set_default(b"_format", Value::from("g_format"))
        .unwrap();
    format_route
        .set_default(b"_stateless", Value::Bool(true))
        .unwrap();
    format_route
        .set_default(b"specific", Value::from("imported"))
        .unwrap();
    expected_routes.add("two", format_route, 0);

    expected_routes.add_resource(file_resource(&format!(
        "{f}/imported-with-defaults.{format}"
    )));
    expected_routes.add_resource(file_resource(&format!(
        "{f}/importer-with-defaults.{format}"
    )));
    expected_routes
}

#[test]
fn testLoadingImportedRoutesWithDefaults() {
    let Some(f) = routing_fixtures() else { return };
    let routes = loaded(
        &loader(&f, &f, None)
            .load(&Value::from("importer-with-defaults.php"), None)
            .unwrap(),
    );

    assert_eq!(2, routes.count());

    assert_collection_eq(&imported_with_defaults_expected(&f, "php"), &routes);
}

/// `utf8.*`'s routes.
pub fn utf8_expected(f: &str, format: &str) -> RouteCollection {
    let mut expected_routes = RouteCollection::new();
    expected_routes.add("some_route", Route::new("/").unwrap(), 0);

    let mut route = Route::new("/utf8").unwrap();
    route.set_option(b"utf8", Value::Bool(true));
    expected_routes.add("some_utf8_route", route, 0);

    expected_routes.add_resource(file_resource(&format!("{f}/localized/utf8.{format}")));
    expected_routes
}

#[test]
fn testLoadingUtf8Route() {
    let Some(f) = routing_fixtures() else { return };
    let routes = loaded(
        &loader(&f, &format!("{f}/localized"), None)
            .load(&Value::from("utf8.php"), None)
            .unwrap(),
    );

    assert_eq!(2, routes.count());

    assert_collection_eq(&utf8_expected(&f, "php"), &routes);
}

/// `importer-with-utf8.*`'s routes.
pub fn utf8_imported_expected(f: &str, format: &str) -> RouteCollection {
    let mut expected_routes = RouteCollection::new();
    let mut one = Route::new("/one").unwrap();
    one.set_option(b"utf8", Value::Bool(true));
    expected_routes.add("utf8_one", one, 0);

    let mut two = Route::new("/two").unwrap();
    two.set_option(b"utf8", Value::Bool(true));
    expected_routes.add("utf8_two", two, 0);

    expected_routes.add_resource(file_resource(&format!(
        "{f}/localized/imported-with-utf8.{format}"
    )));
    expected_routes.add_resource(file_resource(&format!(
        "{f}/localized/importer-with-utf8.{format}"
    )));
    expected_routes
}

#[test]
fn testLoadingUtf8ImportedRoutes() {
    let Some(f) = routing_fixtures() else { return };
    let routes = loaded(
        &loader(&f, &format!("{f}/localized"), None)
            .load(&Value::from("importer-with-utf8.php"), None)
            .unwrap(),
    );

    assert_eq!(2, routes.count());

    assert_collection_eq(&utf8_imported_expected(&f, "php"), &routes);
}

fn route_with(path: &str, f: impl FnOnce(&mut Route)) -> Route {
    let mut route = Route::new(path).unwrap();
    f(&mut route);
    route
}

#[test]
fn testRoutingConfigurator() {
    let Some(f) = routing_fixtures() else { return };
    let loader = loader(&f, &f, None);
    let route_collection_closure = loaded(&loader.load(&Value::from("php_dsl.php"), None).unwrap());
    let route_collection_object = loaded(
        &loader
            .load(&Value::from("php_object_dsl.php"), None)
            .unwrap(),
    );

    let id = php2rs_compatibility_tools::value::php_array!["id" => "\\d+"];
    let mut expected_collection = RouteCollection::new();

    expected_collection.add(
        "foo",
        route_with("/foo", |r| {
            r.set_options(&php2rs_compatibility_tools::value::php_array!["utf8" => true]);
            r.set_condition("abc");
        }),
        0,
    );
    expected_collection.add(
        "buz",
        route_with("/zub", |r| {
            r.set_defaults(
                &php2rs_compatibility_tools::value::php_array!["_controller" => "foo:act", "_stateless" => true],
            )
            .unwrap();
        }),
        0,
    );
    expected_collection.add(
        "controller_class",
        route_with("/controller", |r| {
            r.set_defaults(&php2rs_compatibility_tools::value::php_array![
                "_controller" => crate::common::list(&["Acme\\MyApp\\MyController", "myAction"]),
            ])
            .unwrap();
        }),
        0,
    );
    expected_collection.add(
        "c_root",
        route_with("/sub/pub/", |r| {
            r.set_requirements(&id).unwrap();
        }),
        0,
    );
    expected_collection.add(
        "c_bar",
        route_with("/sub/pub/bar", |r| {
            r.set_requirements(&id).unwrap();
        }),
        0,
    );
    expected_collection.add(
        "c_pub_buz",
        route_with("/sub/pub/buz", |r| {
            r.set_host("host").unwrap();
            r.set_requirements(&id).unwrap();
        }),
        0,
    );
    expected_collection.add("z_c_root", Route::new("/zub/pub/").unwrap(), 0);
    expected_collection.add("z_c_bar", Route::new("/zub/pub/bar").unwrap(), 0);
    expected_collection.add(
        "z_c_pub_buz",
        route_with("/zub/pub/buz", |r| {
            r.set_host("host").unwrap();
        }),
        0,
    );
    expected_collection.add("r_root", Route::new("/bus").unwrap(), 0);
    expected_collection.add("r_bar", Route::new("/bus/bar/").unwrap(), 0);
    expected_collection.add(
        "ouf",
        route_with("/ouf", |r| {
            r.set_schemes(["https"]);
            r.set_methods(["GET"]);
            r.set_defaults(&php2rs_compatibility_tools::value::php_array!["id" => 0_i64])
                .unwrap();
        }),
        0,
    );

    expected_collection.add_resource(file_resource(&format!("{f}/php_dsl_sub.php")));
    expected_collection.add_resource(file_resource(&format!("{f}/php_dsl_sub_root.php")));

    let mut expected_collection_closure = expected_collection.clone();
    let mut expected_collection_object = expected_collection;

    expected_collection_closure.add_resource(file_resource(&format!("{f}/php_dsl.php")));
    expected_collection_object.add_resource(file_resource(&format!("{f}/php_object_dsl.php")));

    assert_collection_eq(&expected_collection_closure, &route_collection_closure);
    assert_collection_eq(&expected_collection_object, &route_collection_object);
}

#[test]
fn testRoutingConfiguratorCanImportGlobPatterns() {
    let Some(f) = routing_fixtures() else { return };
    let route_collection = loaded(
        &loader(&f, &format!("{f}/glob"), None)
            .load(&Value::from("php_dsl.php"), None)
            .unwrap(),
    );

    let route = route_collection.get(b"bar_route").unwrap().unwrap();
    assert_eq!(
        Some("AppBundle:Bar:view".to_owned()),
        s(route.default_value(b"_controller"))
    );

    let route = route_collection.get(b"baz_route").unwrap().unwrap();
    assert_eq!(
        Some("AppBundle:Baz:view".to_owned()),
        s(route.default_value(b"_controller"))
    );
    assert!(has_glob_resource(
        &route_collection,
        &format!("{f}/glob"),
        "/php_dsl_ba?.php"
    ));
}

#[test]
fn testRoutingConfiguratorTracksGlobMatchingNoFiles() {
    let Some(f) = routing_fixtures() else { return };
    let collection = RouteCollectionObject::new(RouteCollection::new());
    let file = format!("{f}/../Loader/PhpFileLoaderTest.php");
    let routes = RoutingConfigurator::new(
        Arc::clone(&collection),
        PhpFileLoader::new(Arc::new(FileLocator::new(Vec::<&str>::new())), None),
        file.as_bytes(),
        file.as_bytes(),
        None,
        ErrorSlot::default(),
    );
    routes
        .import(format!("{f}/glob/*.missing"), None, false, &Value::Null)
        .unwrap();

    let collection = collection.lock();
    assert_eq!(1, collection.resources().len());
    assert!(has_glob_resource(
        &collection,
        &format!("{f}/glob"),
        "/*.missing"
    ));
}

/// `(new Route($path))->setDefaults(['_locale' => $locale,
/// '_canonical_route' => $canonical])->setRequirement('_locale', $locale)`.
fn localized(path: &str, locale: &str, canonical: &str) -> Route {
    route_with(path, |r| {
        r.set_defaults(
            &php2rs_compatibility_tools::value::php_array!["_locale" => locale, "_canonical_route" => canonical],
        )
        .unwrap();
        r.set_requirement(b"_locale", locale.as_bytes()).unwrap();
    })
}

#[test]
fn testRoutingI18nConfigurator() {
    let Some(f) = routing_fixtures() else { return };
    let route_collection = loaded(
        &loader(&f, &f, None)
            .load(&Value::from("php_dsl_i18n.php"), None)
            .unwrap(),
    );

    let mut expected_collection = RouteCollection::new();

    expected_collection.add("foo.en", localized("/glish/foo", "en", "foo"), 0);
    expected_collection.add("bar.en", localized("/glish/bar", "en", "bar"), 0);
    expected_collection.add("baz.en", localized("/baz", "en", "baz"), 0);
    expected_collection.add("c_foo.fr", localized("/ench/pub/foo", "fr", "c_foo"), 0);
    expected_collection.add("c_bar.fr", localized("/ench/pub/bar", "fr", "c_bar"), 0);
    let hello = |mut route: Route| {
        route
            .set_default(b"_controller", Value::string("hello"))
            .unwrap();
        route
    };
    expected_collection.add(
        "with_default_path.en",
        hello(localized("/hello", "en", "with_default_path")),
        0,
    );
    expected_collection.add(
        "with_default_path.fr",
        hello(localized("/bonjour", "fr", "with_default_path")),
        0,
    );
    expected_collection.add("with_default_path", hello(Route::new("/hi").unwrap()), 0);
    expected_collection.add(
        "non_localized.fr",
        localized("/ench/non-localized", "fr", "non_localized"),
        0,
    );

    expected_collection.add_resource(file_resource(&format!("{f}/php_dsl_sub_i18n.php")));
    expected_collection.add_resource(file_resource(&format!("{f}/php_dsl_i18n.php")));

    assert_collection_eq(&expected_collection, &route_collection);
}

#[test]
fn testCollectionPrefixCanDisableTrailingSlashOnRoot() {
    let Some(f) = routing_fixtures() else { return };
    let route_collection = loaded(
        &loader(&f, &f, None)
            .load(
                &Value::from("php_dsl_collection_prefix_no_trailing_slash.php"),
                None,
            )
            .unwrap(),
    );

    let mut expected_collection = RouteCollection::new();
    expected_collection.add("c_slash", Route::new("/categories").unwrap(), 0);
    expected_collection.add("c_empty", Route::new("/categories").unwrap(), 0);
    expected_collection.add("c_show", Route::new("/categories/{id}").unwrap(), 0);
    expected_collection.add_resource(file_resource(&format!(
        "{f}/php_dsl_collection_prefix_no_trailing_slash.php"
    )));

    assert_collection_eq(&expected_collection, &route_collection);
}

#[test]
fn testCollectionLocalizedPrefixCanDisableTrailingSlashOnRoot() {
    let Some(f) = routing_fixtures() else { return };
    let route_collection = loaded(
        &loader(&f, &f, None)
            .load(
                &Value::from("php_dsl_collection_localized_prefix_no_trailing_slash.php"),
                None,
            )
            .unwrap(),
    );

    let mut expected_collection = RouteCollection::new();
    expected_collection.add("c_slash.en", localized("/categories", "en", "c_slash"), 0);
    expected_collection.add("c_slash.fr", localized("/categorias", "fr", "c_slash"), 0);
    expected_collection.add(
        "c_show.en",
        localized("/categories/{id}", "en", "c_show"),
        0,
    );
    expected_collection.add(
        "c_show.fr",
        localized("/categorias/{id}", "fr", "c_show"),
        0,
    );
    expected_collection.add_resource(file_resource(&format!(
        "{f}/php_dsl_collection_localized_prefix_no_trailing_slash.php"
    )));

    assert_collection_eq(&expected_collection, &route_collection);
}

fn load_locale_and_host(f: &str, file: &str) -> RouteCollection {
    loaded(
        &loader(f, &format!("{f}/locale_and_host"), None)
            .load(&Value::from(file), None)
            .unwrap(),
    )
}

#[test]
fn testImportingRoutesWithHostsInImporter() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load_locale_and_host(&f, "importer-with-host.php");

    let dir = format!("{f}/locale_and_host");
    assert_collection_eq(
        &loader_fixtures::import_with_host_expected(&dir, "php"),
        &routes,
    );
}

#[test]
fn testImportingRoutesWithLocalesAndHostInImporter() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load_locale_and_host(&f, "importer-with-locale-and-host.php");

    let dir = format!("{f}/locale_and_host");
    assert_collection_eq(
        &loader_fixtures::import_with_locale_and_host_expected(&dir, "php"),
        &routes,
    );
}

#[test]
fn testImportingRoutesWithoutHostInImporter() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load_locale_and_host(&f, "importer-without-host.php");

    let dir = format!("{f}/locale_and_host");
    assert_collection_eq(
        &loader_fixtures::import_without_host_expected(&dir, "php"),
        &routes,
    );
}

#[test]
fn testImportingRoutesWithSingleHostInImporter() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load_locale_and_host(&f, "importer-with-single-host.php");

    let dir = format!("{f}/locale_and_host");
    assert_collection_eq(
        &loader_fixtures::import_with_single_host_expected(&dir, "php"),
        &routes,
    );
}

#[test]
fn testAddingRouteWithHosts() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load_locale_and_host(&f, "route-with-hosts.php");

    let dir = format!("{f}/locale_and_host");
    assert_collection_eq(
        &loader_fixtures::route_with_hosts_expected(&dir, "php"),
        &routes,
    );
}

#[test]
fn testImportingAliases() {
    let Some(f) = routing_fixtures() else { return };
    let routes = loaded(
        &loader(&f, &format!("{f}/alias"), None)
            .load(&Value::from("alias.php"), None)
            .unwrap(),
    );

    let dir = format!("{f}/alias");
    assert_collection_eq(&loader_fixtures::alias_expected(&dir, "php"), &routes);
}

fn names(routes: &RouteCollection) -> Vec<String> {
    routes
        .all()
        .into_iter()
        .map(|(n, _)| n.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn testWhenEnv() {
    let Some(f) = routing_fixtures() else { return };
    let routes = loaded(
        &loader(&f, &f, Some("some-env"))
            .load(&Value::from("when-env.php"), None)
            .unwrap(),
    );

    assert_eq!(vec!["b", "a"], names(&routes));
    assert_eq!(b"/b", routes.get(b"b").unwrap().unwrap().path().as_bytes());
}

#[test]
fn testLoadsArrayRoutes() {
    let Some(f) = routing_fixtures() else { return };
    let routes = loaded(
        &loader(&f, &f, None)
            .load(&Value::from("array_routes.php"), None)
            .unwrap(),
    );
    assert_eq!(b"/a", routes.get(b"a").unwrap().unwrap().path().as_bytes());
    assert_eq!(b"/b", routes.get(b"b").unwrap().unwrap().path().as_bytes());
    assert_eq!(
        crate::common::list(&["GET"]),
        *routes.get(b"b").unwrap().unwrap().methods()
    );
}

#[test]
fn testWhenEnvWithArray() {
    let Some(f) = routing_fixtures() else { return };
    let routes = loaded(
        &loader(&f, &f, Some("some-env"))
            .load(&Value::from("array_when_env.php"), None)
            .unwrap(),
    );
    assert_eq!(b"/a", routes.get(b"a").unwrap().unwrap().path().as_bytes());
    assert_eq!(b"/x", routes.get(b"x").unwrap().unwrap().path().as_bytes());
}

#[test]
fn testLoadsArrayRoutesWithHostControllerLocaleConditionRequirementsAndLocalizedPathsAndAlias() {
    let Some(f) = routing_fixtures() else { return };
    let routes = loaded(
        &loader(&f, &f, None)
            .load(&Value::from("array_routes_full.php"), None)
            .unwrap(),
    );

    let a = routes.get(b"a").unwrap().unwrap();
    assert_eq!(b"/a", a.path().as_bytes());
    assert_eq!(b"example.com", a.host().as_bytes());
    assert_eq!(
        Some("AppBundle:Blog:show".to_owned()),
        s(a.default_value(b"_controller"))
    );
    assert_eq!(Some("en".to_owned()), s(a.default_value(b"_locale")));
    assert_eq!(
        b"request.headers.get('User-Agent') matches '/firefox/i'",
        a.condition().as_bytes()
    );
    assert_eq!(
        Some(b"[a-z]+".as_slice()),
        a.requirement(b"slug")
            .map(php2rs_compatibility_tools::value::PhpString::as_bytes)
    );

    assert_eq!(
        b"/b-en",
        routes.get(b"b.en").unwrap().unwrap().path().as_bytes()
    );
    assert_eq!(
        b"/b-fr",
        routes.get(b"b.fr").unwrap().unwrap().path().as_bytes()
    );

    assert_eq!(b"a", routes.alias(b"c_alias").unwrap().id().as_bytes());
}

#[test]
fn testYamlImportsAreResolvedWhenProcessingPhpReturnedArrays() {
    let Some(f) = routing_fixtures() else { return };
    let locator = Arc::new(FileLocator::new([f.as_str()]));
    let loader = PhpFileLoader::new(locator.clone(), None);
    register_php_fixtures(&loader, &f);
    let yaml_file_loader = YamlFileLoader::new(locator, None);
    let loader_resolver = LoaderResolver::new(vec![loader.clone(), yaml_file_loader.clone()]);
    loader.set_resolver(loader_resolver.clone());
    yaml_file_loader.set_resolver(loader_resolver);

    let routes = loaded(
        &loader
            .load(&Value::from("importer-php-returns-array.php"), None)
            .unwrap(),
    );

    assert_eq!(
        b"/blog/{slug}",
        routes.get(b"blog_show").unwrap().unwrap().path().as_bytes()
    );
    assert_eq!(
        b"/direct",
        routes.get(b"direct").unwrap().unwrap().path().as_bytes()
    );
}

/// `new LoaderResolver([$loader, (new Psr4DirectoryLoader($locator)),
/// new class extends AttributeClassLoader {...}])`.
fn attribute_loader(fixtures: &str, psr4: bool) -> Arc<PhpFileLoader> {
    use php2rs_rustfony_routing::loader::{AttributeClassLoader, Psr4DirectoryLoader};
    use symfony_config::FileLocatorInterface;

    use crate::attribute_fixtures::{ControllerLoader, classes};

    let locator: Arc<dyn FileLocatorInterface> = Arc::new(FileLocator::new([fixtures]));
    let loader = PhpFileLoader::new(Arc::clone(&locator), None);
    register_php_fixtures(&loader, fixtures);
    let mut loaders: Vec<Arc<dyn LoaderInterface>> = vec![Arc::clone(&loader) as _];
    if psr4 {
        loaders.push(Psr4DirectoryLoader::new(locator, classes()));
    }
    loaders.push(AttributeClassLoader::new(ControllerLoader, None, classes()));
    LoaderResolver::new(loaders);
    loader
}

const MY_CONTROLLER: &str =
    "Symfony\\Component\\Routing\\Tests\\Fixtures\\Psr4Controllers\\MyController";

#[test]
fn testImportAttributesWithPsr4Prefix() {
    let Some(fixtures) = routing_fixtures() else {
        return;
    };
    for config_file in ["psr4-attributes.php", "psr4-controllers-redirection.php"] {
        let routes = loaded(
            &attribute_loader(&fixtures, true)
                .load(&Value::from(config_file), None)
                .unwrap(),
        );
        let route = routes.get(b"my_route").unwrap().unwrap();
        assert_eq!(
            b"/my-prefix/my/route",
            route.path().as_bytes(),
            "{config_file}"
        );
        assert_eq!(
            Some(&Value::string(format!("{MY_CONTROLLER}::__invoke"))),
            route.default_value(b"_controller"),
            "{config_file}"
        );
    }
}

#[test]
fn testImportAttributesFromClass() {
    let Some(fixtures) = routing_fixtures() else {
        return;
    };
    let routes = loaded(
        &attribute_loader(&fixtures, false)
            .load(&Value::from("class-attributes.php"), None)
            .unwrap(),
    );
    let route = routes.get(b"my_route").unwrap().unwrap();
    assert_eq!(b"/my-prefix/my/route", route.path().as_bytes());
    assert_eq!(
        Some(&Value::string(format!("{MY_CONTROLLER}::__invoke"))),
        route.default_value(b"_controller")
    );
}

fn condition(routes: &RouteCollection, name: &str) -> String {
    let route = routes.get(name.as_bytes()).unwrap().unwrap();
    route.condition().to_string_lossy().into_owned()
}

fn default(routes: &RouteCollection, name: &str, key: &str) -> Option<String> {
    let route = routes.get(name.as_bytes()).unwrap().unwrap();
    s(route.default_value(key.as_bytes()))
}

#[test]
fn testRoutingConfiguratorAddCondition() {
    let Some(f) = routing_fixtures() else { return };
    let routes = loaded(
        &loader(&f, &f, None)
            .load(&Value::from("php_dsl_add_condition.php"), None)
            .unwrap(),
    );

    assert_eq!(
        "(context.getMethod() == \"GET\") and (request.isSecure())",
        condition(&routes, "with_condition")
    );
    assert_eq!(
        "request.isSecure()",
        condition(&routes, "without_condition")
    );
    assert_eq!(
        "(request.isSecure()) and (context.getMethod() == \"GET\")",
        condition(&routes, "c_foo")
    );
}

const REDIRECT_ACTION: &str =
    r"Symfony\Component\Routing\Controller\RedirectController::redirectAction";
const URL_REDIRECT_ACTION: &str =
    r"Symfony\Component\Routing\Controller\RedirectController::urlRedirectAction";

#[test]
fn testLoadsArrayRoutesWithControllerShortcuts() {
    let Some(f) = routing_fixtures() else { return };
    let routes = loaded(
        &loader(&f, &format!("{f}/controller_shortcuts"), None)
            .load(&Value::from("routing.php"), None)
            .unwrap(),
    );

    for (name, key, expected) in [
        ("faq", "_template", "pages/faq.html.twig"),
        ("doc_debug_mode", "_controller", REDIRECT_ACTION),
        ("doc_debug_mode", "route", "doc_page"),
        ("external", "_controller", URL_REDIRECT_ACTION),
        ("external", "path", "https://example.com/some/path"),
    ] {
        assert_eq!(
            Some(expected.to_owned()),
            default(&routes, name, key),
            "{name} {key}"
        );
    }
}

#[test]
fn testLoadRoutesWithFluentControllerShortcuts() {
    let Some(f) = routing_fixtures() else { return };
    let dir = format!("{f}/controller_shortcuts");
    let routes = loaded(
        &loader(&f, &dir, None)
            .load(&Value::from("fluent.php"), None)
            .unwrap(),
    );
    let yaml = YamlFileLoader::new(Arc::new(FileLocator::new([dir.as_str()])), None);
    let expected_routes = loaded(&yaml.load(&Value::from("routing.yml"), None).unwrap());

    assert_eq!(8, routes.all().len());
    for (name, route) in expected_routes.all() {
        let actual = routes.get(name.as_bytes()).unwrap().unwrap();
        assert!(
            php2rs_compatibility_tools::value::vectors::phpunit_equals(
                &route.to_value(),
                &actual.to_value()
            ),
            "route {name:?}: expected {route:#?}, got {actual:#?}"
        );
    }

    let defaults = |name: &str| {
        let route = routes.get(name.as_bytes()).unwrap().unwrap();
        Value::Array(route.defaults().clone())
    };
    assert!(
        defaults("collection_faq").identical(&Value::Array(php_array![
            "_template" => "pages/faq.html.twig",
            "maxAge" => 300_i64,
        ]))
    );
    for locale in ["en", "fr"] {
        let name = format!("localized_faq.{locale}");
        assert_eq!(
            Some("pages/faq.html.twig".to_owned()),
            default(&routes, &name, "_template")
        );
        assert_eq!(Some(locale.to_owned()), default(&routes, &name, "_locale"));
    }

    assert!(
        defaults("imported_defaults").identical(&Value::Array(php_array![
            "_locale" => "en",
            "_format" => "html",
            "_stateless" => true,
            "_controller" => URL_REDIRECT_ACTION,
            "path" => "/faq.html",
            "permanent" => true,
        ])),
        "{:?}",
        defaults("imported_defaults")
    );
}
