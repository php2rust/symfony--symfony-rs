//! Tests/Loader/YamlFileLoaderTest.php on the YAML files of upstream's
//! `Fixtures`; the `*expected*.php` collections are ported in
//! `loader_fixtures.rs`. Tests skip, with a note, when `upstream/` is
//! not fetched.
//!
//! The attribute route loaders read the fixture classes as PHP's
//! reflection recorded them (`attribute_fixtures.rs`).
//!
//! Upstream: symfony/routing Tests/Loader/YamlFileLoaderTest.php

use std::sync::Arc;

use opis_json_schema::error_formatter::Multiple;
use opis_json_schema::{ErrorFormatter, StopAt, Validator};
use php2rs_compatibility_tools::value::object::{EnumCase, StdClass};
use php2rs_compatibility_tools::value::{PhpArray, Value, json, php_array};
use php2rs_rustfony_routing::loader::YamlFileLoader;
use php2rs_rustfony_routing::route_collection::RouteCollection;
use symfony_config::loader::LoaderInterface;
use symfony_config::{Error as ConfigError, FileLocator, FileLocatorInterface, Located};
use symfony_yaml::{Flags, TaggedValue};

use crate::common::{assert_collection_eq, has_glob_resource, list, loaded, routing_fixtures};
use crate::loader_fixtures;
use crate::php_file_loader_test::{
    imported_with_defaults_expected, utf8_expected, utf8_imported_expected,
};

fn loader(dir: &str, env: Option<&str>) -> Arc<YamlFileLoader> {
    YamlFileLoader::new(Arc::new(FileLocator::new([dir])), env)
}

fn load(dir: &str, file: &str) -> RouteCollection {
    loaded(&loader(dir, None).load(&Value::from(file), None).unwrap())
}

fn load_error(dir: &str, file: &str) -> ConfigError {
    loader(dir, None)
        .load(&Value::from(file), None)
        .unwrap_err()
}

fn s(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::to_php_string)
        .map(|v| v.to_string_lossy().into_owned())
}

fn path(routes: &RouteCollection, name: &str) -> String {
    routes
        .get(name.as_bytes())
        .unwrap()
        .unwrap()
        .path()
        .to_string_lossy()
        .into_owned()
}

fn default(routes: &RouteCollection, name: &str, key: &str) -> Option<String> {
    s(routes
        .get(name.as_bytes())
        .unwrap()
        .unwrap()
        .default_value(key.as_bytes()))
}

/// `FileLocatorStub`.
struct FileLocatorStub;

impl FileLocatorInterface for FileLocatorStub {
    fn locate(
        &self,
        name: &[u8],
        current_path: Option<&[u8]>,
        _first: bool,
    ) -> Result<Located, ConfigError> {
        if name.starts_with(b"http") {
            return Ok(Located::Path(name.to_vec()));
        }

        let mut current = current_path.unwrap_or_default().to_vec();
        while current.last() == Some(&b'/') {
            current.pop();
        }
        current.push(b'/');
        current.extend_from_slice(name);
        Ok(Located::Path(current))
    }
}

#[test]
fn testSupports() {
    let loader = YamlFileLoader::new(Arc::new(FileLocatorStub), None);

    assert!(
        loader.supports(&Value::from("foo.yml"), None),
        "->supports() returns true if the resource is loadable"
    );
    assert!(
        loader.supports(&Value::from("foo.yaml"), None),
        "->supports() returns true if the resource is loadable"
    );
    assert!(
        !loader.supports(&Value::from("foo.foo"), None),
        "->supports() returns true if the resource is loadable"
    );

    assert!(
        loader.supports(&Value::from("foo.yml"), Some(b"yaml")),
        "->supports() checks the resource type if specified"
    );
    assert!(
        loader.supports(&Value::from("foo.yaml"), Some(b"yaml")),
        "->supports() checks the resource type if specified"
    );
    assert!(
        !loader.supports(&Value::from("foo.yml"), Some(b"foo")),
        "->supports() checks the resource type if specified"
    );
}

#[test]
fn testLoadDoesNothingIfEmpty() {
    let Some(f) = routing_fixtures() else { return };
    let collection = load(&f, "empty.yml");

    assert_eq!(0, collection.all().len());
    let resources: Vec<Vec<u8>> = collection
        .resources()
        .iter()
        .map(|r| r.to_string())
        .collect();
    assert_eq!(vec![format!("{f}/empty.yml").into_bytes()], resources);
}

#[test]
fn testLoadThrowsExceptionWithInvalidFile() {
    let Some(f) = routing_fixtures() else { return };
    for file_path in [
        "nonvalid.yml",
        "nonvalid2.yml",
        "incomplete.yml",
        "nonvalidkeys.yml",
        "nonesense_resource_plus_path.yml",
        "nonesense_type_without_resource.yml",
        "bad_format.yml",
        "alias/invalid-alias.yaml",
        "alias/invalid-deprecated-no-package.yaml",
        "alias/invalid-deprecated-no-version.yaml",
    ] {
        let error = load_error(&f, file_path);

        assert!(
            error.class().is_invalid_argument(),
            "{file_path}: {error:?}"
        );
    }
}

#[test]
fn testLoadSpecialRouteName() {
    let Some(f) = routing_fixtures() else { return };
    let route_collection = load(&f, "special_route_name.yml");
    let route = route_collection
        .get("#$péß^a|".as_bytes())
        .unwrap()
        .unwrap();

    assert_eq!(b"/true", route.path().as_bytes());
}

#[test]
fn testLoadWithRoute() {
    let Some(f) = routing_fixtures() else { return };
    let route_collection = load(&f, "validpattern.yml");
    let route = route_collection.get(b"blog_show").unwrap().unwrap();

    assert_eq!(b"/blog/{slug}", route.path().as_bytes());
    assert_eq!(b"{locale}.example.com", route.host().as_bytes());
    assert_eq!(
        Some("MyBundle:Blog:show".to_owned()),
        s(route.default_value(b"_controller"))
    );
    assert_eq!(
        Some(b"\\w+".as_slice()),
        route
            .requirement(b"locale")
            .map(php2rs_compatibility_tools::value::PhpString::as_bytes)
    );
    assert_eq!(
        Some("RouteCompiler".to_owned()),
        s(route.option(b"compiler_class"))
    );
    assert_eq!(list(&["GET", "POST", "PUT", "OPTIONS"]), *route.methods());
    assert_eq!(list(&["https"]), *route.schemes());
    assert_eq!(
        b"context.getMethod() == \"GET\"",
        route.condition().as_bytes()
    );
    assert_eq!(Some(&Value::Bool(true)), route.default_value(b"_stateless"));
    assert_eq!(Some(&Value::from("api")), route.default_value(b"_firewall"));
}

#[test]
fn testLoadWithResource() {
    let Some(f) = routing_fixtures() else { return };
    let route_collection = load(&f, "validresource.yml");
    let routes = route_collection.all();

    assert_eq!(2, routes.len(), "Two routes are loaded");

    for (_, route) in routes {
        assert_eq!(b"/{foo}/blog/{slug}", route.path().as_bytes());
        assert_eq!(Some(&Value::from("123")), route.default_value(b"foo"));
        assert_eq!(
            Some(b"\\d+".as_slice()),
            route
                .requirement(b"foo")
                .map(php2rs_compatibility_tools::value::PhpString::as_bytes)
        );
        assert_eq!(Some("bar".to_owned()), s(route.option(b"foo")));
        assert_eq!(b"", route.host().as_bytes());
        assert_eq!(
            b"context.getMethod() == \"POST\"",
            route.condition().as_bytes()
        );
    }
}

#[test]
fn testLoadWithAddCondition() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load(&f, "add_condition.yml");

    for (name, expected) in [
        (
            "route_with_conditions",
            "(context.getMethod() == \"GET\") and (request.isSecure())",
        ),
        (
            "added_blog_show",
            "(context.getMethod() == \"GET\") and (request.isSecure())",
        ),
        ("added_blog_show_inherited", "request.isSecure()"),
        (
            "replaced_blog_show",
            "(context.getMethod() == \"POST\") and (request.isSecure())",
        ),
    ] {
        let route = routes.get(name.as_bytes()).unwrap().unwrap();
        assert_eq!(expected.as_bytes(), route.condition().as_bytes(), "{name}");
    }
}

#[test]
fn testLoadRouteWithControllerAttribute() {
    let Some(f) = routing_fixtures() else { return };
    let route_collection = load(&format!("{f}/controller"), "routing.yml");

    assert_eq!(
        Some("AppBundle:Homepage:show".to_owned()),
        default(&route_collection, "app_homepage", "_controller")
    );
}

#[test]
fn testLoadRouteWithoutControllerAttribute() {
    let Some(f) = routing_fixtures() else { return };
    let route_collection = load(&format!("{f}/controller"), "routing.yml");

    assert_eq!(
        None,
        default(&route_collection, "app_logout", "_controller")
    );
}

#[test]
fn testLoadRouteWithControllerSetInDefaults() {
    let Some(f) = routing_fixtures() else { return };
    let route_collection = load(&format!("{f}/controller"), "routing.yml");

    assert_eq!(
        Some("AppBundle:Blog:list".to_owned()),
        default(&route_collection, "app_blog", "_controller")
    );
}

/// `expectExceptionMessageMatches('/The routing file "[^"]*" must not
/// specify both the "controller" key and the defaults key "_controller"
/// for "$name"/')`.
fn assert_controller_conflict(error: &ConfigError, name: &str) {
    assert!(error.class().is_invalid_argument(), "{error:?}");
    let message = String::from_utf8_lossy(error.get_message()).into_owned();
    let rest = message.strip_prefix("The routing file \"").unwrap();
    let rest = &rest[rest.find('"').unwrap()..];
    assert!(
        rest.starts_with(&format!(
            "\" must not specify both the \"controller\" key and the defaults key \"_controller\" for \"{name}\""
        )),
        "{message}"
    );
}

#[test]
fn testOverrideControllerInDefaults() {
    let Some(f) = routing_fixtures() else { return };
    let error = load_error(&format!("{f}/controller"), "override_defaults.yml");

    assert_controller_conflict(&error, "app_blog");
}

#[test]
fn testImportRouteWithController() {
    let Some(f) = routing_fixtures() else { return };
    for file in ["import_controller.yml", "import__controller.yml"] {
        let route_collection = load(&format!("{f}/controller"), file);

        for name in ["app_homepage", "app_blog", "app_logout"] {
            assert_eq!(
                Some("FrameworkBundle:Template:template".to_owned()),
                default(&route_collection, name, "_controller"),
                "{file} {name}"
            );
        }
    }
}

#[test]
fn testImportWithOverriddenController() {
    let Some(f) = routing_fixtures() else { return };
    let error = load_error(&format!("{f}/controller"), "import_override_defaults.yml");

    assert_controller_conflict(&error, "_static");
}

#[test]
fn testImportRouteWithGlobMatchingSingleFile() {
    let Some(f) = routing_fixtures() else { return };
    let route_collection = load(&format!("{f}/glob"), "import_single.yml");

    assert_eq!(
        Some("AppBundle:Bar:view".to_owned()),
        default(&route_collection, "bar_route", "_controller")
    );
}

#[test]
fn testImportRouteWithGlobMatchingMultipleFiles() {
    let Some(f) = routing_fixtures() else { return };
    let route_collection = load(&format!("{f}/glob"), "import_multiple.yml");

    assert_eq!(
        Some("AppBundle:Bar:view".to_owned()),
        default(&route_collection, "bar_route", "_controller")
    );
    assert_eq!(
        Some("AppBundle:Baz:view".to_owned()),
        default(&route_collection, "baz_route", "_controller")
    );
    assert!(has_glob_resource(
        &route_collection,
        &format!("{f}/glob"),
        "/ba?.yml"
    ));
}

#[test]
fn testImportRouteWithNamePrefix() {
    let Some(f) = routing_fixtures() else { return };
    let route_collection = load(&format!("{f}/import_with_name_prefix"), "routing.yml");

    assert_eq!("/blog", path(&route_collection, "app_blog"));
    assert_eq!("/api/blog", path(&route_collection, "api_app_blog"));
}

#[test]
fn testRedirectToRouteKeepsItsTargetInAnImportWithANamePrefix() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load(
        &format!("{f}/redirect_to_route_with_name_prefix"),
        "routing.yml",
    );

    assert_eq!(
        Some("home".to_owned()),
        default(&routes, "legacy_old_home", "route")
    );
}

#[test]
fn testLoadRoutesWithControllerShortcuts() {
    const REDIRECT: &str = r"Symfony\Component\Routing\Controller\RedirectController";
    let Some(f) = routing_fixtures() else { return };
    let routes = load(&format!("{f}/controller_shortcuts"), "routing.yml");

    for (name, expected) in [
        (
            "faq",
            php_array!["maxAge" => 300_i64, "_template" => "pages/faq.html.twig"],
        ),
        (
            "doc_debug_mode",
            php_array![
                "page" => "configuration/front_controllers_and_kernel",
                "_fragment" => "debug-mode",
                "_controller" => format!("{REDIRECT}::redirectAction"),
                "route" => "doc_page",
            ],
        ),
        (
            "doc_index",
            php_array![
                "_controller" => format!("{REDIRECT}::urlRedirectAction"),
                "path" => "/doc/current/{page}",
            ],
        ),
        (
            "external",
            php_array![
                "_controller" => format!("{REDIRECT}::urlRedirectAction"),
                "path" => "https://example.com/some/path",
            ],
        ),
    ] {
        let route = routes.get(name.as_bytes()).unwrap().unwrap();
        let actual = Value::Array(route.defaults().clone());
        assert!(
            actual.identical(&Value::Array(expected)),
            "{name}: {actual:?}"
        );
    }
}

#[test]
fn testLoadThrowsExceptionWithInvalidControllerShortcut() {
    let Some(f) = routing_fixtures() else { return };
    // provideInvalidControllerShortcuts()
    for (file, message) in [
        (
            "template_with_controller.yml",
            r#"must not specify both the "template" key and a controller for "faq"."#,
        ),
        (
            "redirect_with_controller_default.yml",
            r#"must not specify both the "redirect_to" key and a controller for "external"."#,
        ),
        (
            "two_shortcuts.yml",
            r#"must not specify more than one of the "redirect_to_route", "redirect_to" keys for "doc"."#,
        ),
        (
            "import_with_shortcut.yml",
            r#"The "template" key for the import "pages" in"#,
        ),
        (
            "template_with_template_default.yml",
            r#"must not specify both the "template" key and the defaults key "_template" for "faq"."#,
        ),
        (
            "redirect_to_route_with_route_default.yml",
            r#"must not specify both the "redirect_to_route" key and the defaults key "route" for "doc"."#,
        ),
        (
            "redirect_to_with_path_default.yml",
            r#"must not specify both the "redirect_to" key and the defaults key "path" for "doc"."#,
        ),
        (
            "redirect_to_route_with_route_placeholder.yml",
            r#"must not specify both the "redirect_to_route" key and a "{route}" placeholder for "doc"."#,
        ),
        (
            "redirect_to_route_with_mapped_route_placeholder.yml",
            r#"must not specify both the "redirect_to_route" key and a "{route}" placeholder for "doc"."#,
        ),
        (
            "redirect_to_with_path_placeholder.yml",
            r#"must not specify both the "redirect_to" key and a "{path}" placeholder for "go"."#,
        ),
        (
            "redirect_to_with_mapped_path_placeholder.yml",
            r#"must not specify both the "redirect_to" key and a "{path}" placeholder for "go"."#,
        ),
        (
            "redirect_to_with_path_host_placeholder.yml",
            r#"must not specify both the "redirect_to" key and a "{path}" placeholder for "go"."#,
        ),
    ] {
        let error = load_error(&format!("{f}/controller_shortcuts"), file).to_string();
        assert!(error.contains(message), "{file}: {error}");
    }
}

#[test]
fn testFileIsTrackedBeforeItIsRead() {
    let file = std::env::temp_dir().join(format!("sf_routes_{}.yml", std::process::id()));
    std::fs::write(&file, "test: { path: /v1 }").unwrap();
    let written = std::fs::File::options().write(true).open(&file).unwrap();
    written
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(10))
        .unwrap();
    drop(written);

    let loader = YamlFileLoader::new(Arc::new(FileLocator::new(Vec::<&str>::new())), None);
    let changed = file.clone();
    loader.set_yaml_parser(Arc::new(move |path, flags| {
        let result = symfony_yaml::Parser::new().parse_file(path, flags);
        std::fs::write(&changed, "test: { path: /v2 }").unwrap();
        result
    }));

    let collection = loader.load(&Value::from(file.to_string_lossy().into_owned()), None);
    let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
    let modified = modified
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let routes = loaded(&collection.unwrap());
    assert_eq!("/v1", path(&routes, "test"));
    let resource = &routes.resources()[0];
    let resource = resource.as_self_checking().unwrap();
    assert!(!resource.is_fresh(i64::try_from(modified).unwrap()).unwrap());
    std::fs::remove_file(&file).unwrap();
}

#[test]
fn testRemoteSourcesAreNotAccepted() {
    let loader = YamlFileLoader::new(Arc::new(FileLocatorStub), None);
    let error = loader
        .load(&Value::from("http://remote.com/here.yml"), None)
        .unwrap_err();
    assert!(error.class().is_invalid_argument(), "{error:?}");
}

#[test]
fn testLoadingRouteWithDefaults() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load(&f, "defaults.yml");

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
    assert_eq!(
        Some(&Value::Bool(true)),
        defaults_route.default_value(b"_stateless")
    );
}

#[test]
fn testLoadingImportedRoutesWithDefaults() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load(&f, "importer-with-defaults.yml");

    assert_eq!(2, routes.count());

    assert_collection_eq(&imported_with_defaults_expected(&f, "yml"), &routes);
}

#[test]
fn testLoadingUtf8Route() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load(&format!("{f}/localized"), "utf8.yml");

    assert_eq!(2, routes.count());

    assert_collection_eq(&utf8_expected(&f, "yml"), &routes);
}

#[test]
fn testLoadingUtf8ImportedRoutes() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load(&format!("{f}/localized"), "importer-with-utf8.yml");

    assert_eq!(2, routes.count());

    assert_collection_eq(&utf8_imported_expected(&f, "yml"), &routes);
}

#[test]
fn testLoadingLocalizedRoute() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load(&format!("{f}/localized"), "localized-route.yml");

    assert_eq!(3, routes.count());
}

#[test]
fn testImportingRoutesFromDefinition() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load(&format!("{f}/localized"), "importing-localized-route.yml");

    assert_eq!(3, routes.count());
    assert_eq!("/nl", path(&routes, "home.nl"));
    assert_eq!("/en", path(&routes, "home.en"));
    assert_eq!("/here", path(&routes, "not_localized"));
}

fn requirement(routes: &RouteCollection, name: &str, key: &str) -> Option<String> {
    routes
        .get(name.as_bytes())
        .unwrap()
        .unwrap()
        .requirement(key.as_bytes())
        .map(|r| r.to_string_lossy().into_owned())
}

#[test]
fn testImportingRoutesWithLocales() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load(&format!("{f}/localized"), "importer-with-locale.yml");

    assert_eq!(2, routes.count());
    assert_eq!("/nl/voorbeeld", path(&routes, "imported.nl"));
    assert_eq!("/en/example", path(&routes, "imported.en"));

    assert_eq!(
        Some("nl".to_owned()),
        requirement(&routes, "imported.nl", "_locale")
    );
    assert_eq!(
        Some("en".to_owned()),
        requirement(&routes, "imported.en", "_locale")
    );
}

#[test]
fn testImportingNonLocalizedRoutesWithLocales() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load(
        &format!("{f}/localized"),
        "importer-with-locale-imports-non-localized-route.yml",
    );

    assert_eq!(2, routes.count());
    assert_eq!("/nl/imported", path(&routes, "imported.nl"));
    assert_eq!("/en/imported", path(&routes, "imported.en"));

    assert_eq!(
        Some("nl".to_owned()),
        requirement(&routes, "imported.nl", "_locale")
    );
    assert_eq!(
        Some("en".to_owned()),
        requirement(&routes, "imported.en", "_locale")
    );
}

#[test]
fn testImportingRoutesWithOfficialLocales() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load(
        &format!("{f}/localized"),
        "officially_formatted_locales.yml",
    );

    assert_eq!(3, routes.count());
    assert_eq!("/omelette-au-fromage", path(&routes, "official.fr.UTF-8"));
    assert_eq!("/eu-não-sou-espanhol", path(&routes, "official.pt-PT"));
    assert_eq!("/churrasco", path(&routes, "official.pt_BR"));
}

#[test]
fn testImportingRoutesFromDefinitionMissingLocalePrefix() {
    let Some(f) = routing_fixtures() else { return };
    let error = load_error(&format!("{f}/localized"), "missing-locale-in-importer.yml");
    assert!(error.class().is_invalid_argument(), "{error:?}");
}

#[test]
fn testImportingRouteWithoutPathOrLocales() {
    let Some(f) = routing_fixtures() else { return };
    let error = load_error(
        &format!("{f}/localized"),
        "route-without-path-or-locales.yml",
    );
    assert!(error.class().is_invalid_argument(), "{error:?}");
}

#[test]
fn testImportingWithControllerDefault() {
    let Some(f) = routing_fixtures() else { return };
    let routes = load(
        &format!("{f}/localized"),
        "importer-with-controller-default.yml",
    );
    assert_eq!(3, routes.count());
    for name in ["home.en", "home.nl", "not_localized"] {
        assert_eq!(
            Some("DefaultController::defaultAction".to_owned()),
            default(&routes, name, "_controller")
        );
    }
}

#[test]
fn testImportRouteWithNoTrailingSlash() {
    let Some(f) = routing_fixtures() else { return };
    let route_collection = load(&format!("{f}/import_with_no_trailing_slash"), "routing.yml");

    assert_eq!("/slash/", path(&route_collection, "a_app_homepage"));
    assert_eq!("/no-slash", path(&route_collection, "b_app_homepage"));
}

#[test]
fn testRequirementsWithoutPlaceholderName() {
    let Some(f) = routing_fixtures() else { return };
    let error = load_error(&f, "requirements_without_placeholder_name.yml");

    assert!(error.class().is_invalid_argument());
    assert!(
        String::from_utf8_lossy(error.get_message()).contains(
            "A placeholder name must be a string (0 given). Did you forget to specify the placeholder key for the requirement \"\\d+\" of route \"foo\""
        ),
        "{error:?}"
    );
}

#[test]
fn testImportingRoutesWithHostsInImporter() {
    let Some(f) = routing_fixtures() else { return };
    let dir = format!("{f}/locale_and_host");
    let routes = load(&dir, "importer-with-host.yml");

    assert_collection_eq(
        &loader_fixtures::import_with_host_expected(&dir, "yml"),
        &routes,
    );
}

#[test]
fn testImportingRoutesWithLocalesAndHostInImporter() {
    let Some(f) = routing_fixtures() else { return };
    let dir = format!("{f}/locale_and_host");
    let routes = load(&dir, "importer-with-locale-and-host.yml");

    assert_collection_eq(
        &loader_fixtures::import_with_locale_and_host_expected(&dir, "yml"),
        &routes,
    );
}

#[test]
fn testImportingRoutesWithoutHostInImporter() {
    let Some(f) = routing_fixtures() else { return };
    let dir = format!("{f}/locale_and_host");
    let routes = load(&dir, "importer-without-host.yml");

    assert_collection_eq(
        &loader_fixtures::import_without_host_expected(&dir, "yml"),
        &routes,
    );
}

#[test]
fn testImportingRoutesWithSingleHostInImporter() {
    let Some(f) = routing_fixtures() else { return };
    let dir = format!("{f}/locale_and_host");
    let routes = load(&dir, "importer-with-single-host.yml");

    assert_collection_eq(
        &loader_fixtures::import_with_single_host_expected(&dir, "yml"),
        &routes,
    );
}

#[test]
fn testAddingRouteWithHosts() {
    let Some(f) = routing_fixtures() else { return };
    let dir = format!("{f}/locale_and_host");
    let routes = load(&dir, "route-with-hosts.yml");

    assert_collection_eq(
        &loader_fixtures::route_with_hosts_expected(&dir, "yml"),
        &routes,
    );
}

#[test]
fn testWhenEnv() {
    let Some(f) = routing_fixtures() else { return };
    let routes = loaded(
        &loader(&f, Some("some-env"))
            .load(&Value::from("when-env.yml"), None)
            .unwrap(),
    );

    let names: Vec<String> = routes
        .all()
        .into_iter()
        .map(|(n, _)| n.to_string_lossy().into_owned())
        .collect();
    assert_eq!(vec!["b", "a"], names);
    assert_eq!("/b", path(&routes, "b"));
    assert_eq!("/a1", path(&routes, "a"));
}

#[test]
fn testImportingAliases() {
    let Some(f) = routing_fixtures() else { return };
    let dir = format!("{f}/alias");
    let routes = load(&dir, "alias.yaml");

    assert_collection_eq(&loader_fixtures::alias_expected(&dir, "yaml"), &routes);
}

/// `new LoaderResolver([$loader, (new Psr4DirectoryLoader($locator)),
/// new class extends AttributeClassLoader {...}])`.
fn attribute_loader(dir: &str, psr4: bool) -> Arc<YamlFileLoader> {
    use php2rs_rustfony_routing::loader::{AttributeClassLoader, Psr4DirectoryLoader};
    use symfony_config::loader::LoaderResolver;

    use crate::attribute_fixtures::{ControllerLoader, classes};

    let locator: Arc<dyn FileLocatorInterface> = Arc::new(FileLocator::new([dir]));
    let loader = YamlFileLoader::new(Arc::clone(&locator), None);
    let mut loaders: Vec<Arc<dyn LoaderInterface>> = vec![Arc::clone(&loader) as _];
    if psr4 {
        loaders.push(Psr4DirectoryLoader::new(locator, classes()));
    }
    loaders.push(AttributeClassLoader::new(ControllerLoader, None, classes()));
    LoaderResolver::new(loaders);
    loader
}

#[test]
fn testPriorityWithPrefix() {
    let Some(fixtures) = routing_fixtures() else {
        return;
    };
    let routes = loaded(
        &attribute_loader(&format!("{fixtures}/localized"), false)
            .load(&Value::from("localized-prefix.yml"), None)
            .unwrap(),
    );

    assert_eq!(Some(2), routes.priority(b"important.cs"));
    assert_eq!(Some(2), routes.priority(b"important.en"));
    assert_eq!(Some(1), routes.priority(b"also_important"));
}

#[test]
fn testPriorityWithHost() {
    let Some(fixtures) = routing_fixtures() else {
        return;
    };
    let routes = loaded(
        &attribute_loader(&format!("{fixtures}/locale_and_host"), false)
            .load(&Value::from("priorized-host.yml"), None)
            .unwrap(),
    );

    assert_eq!(Some(2), routes.priority(b"important.cs"));
    assert_eq!(Some(2), routes.priority(b"important.en"));
    assert_eq!(Some(1), routes.priority(b"also_important"));
}

const MY_CONTROLLER: &str =
    "Symfony\\Component\\Routing\\Tests\\Fixtures\\Psr4Controllers\\MyController";

#[test]
fn testImportAttributesWithPsr4Prefix() {
    let Some(fixtures) = routing_fixtures() else {
        return;
    };
    for config_file in ["psr4-attributes.yaml", "psr4-controllers-redirection.yaml"] {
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
            .load(&Value::from("class-attributes.yaml"), None)
            .unwrap(),
    );
    let route = routes.get(b"my_route").unwrap().unwrap();
    assert_eq!(b"/my-prefix/my/route", route.path().as_bytes());
    assert_eq!(
        Some(&Value::string(format!("{MY_CONTROLLER}::__invoke"))),
        route.default_value(b"_controller")
    );
}

#[test]
fn testSchemaAcceptsTheFilesTheLoaderAccepts() {
    use php2rs_rustfony_routing::loader::{DirectoryLoader, PhpFileLoader, Psr4DirectoryLoader};
    use symfony_config::loader::LoaderResolver;

    use crate::attribute_fixtures::{classes, traceable};
    use crate::loader_fixtures::register_php_fixtures;

    let Some(fixtures_path) = routing_fixtures() else {
        return;
    };
    let validator = Validator::new(None, 100, StopAt::MaxErrors);
    let schema = routing_schema();
    let mut failures = PhpArray::new();

    for file in yaml_files(std::path::Path::new(&fixtures_path)) {
        let dir = file
            .parent()
            .map_or_default(|dir| dir.to_string_lossy().into_owned());
        let name = file
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        let locator: Arc<dyn FileLocatorInterface> = Arc::new(FileLocator::new([dir.as_str()]));
        let loader = YamlFileLoader::new(Arc::clone(&locator), Some("some-env"));
        let php_file_loader = PhpFileLoader::new(Arc::clone(&locator), None);
        register_php_fixtures(&php_file_loader, &fixtures_path);
        LoaderResolver::new(vec![
            Arc::clone(&loader) as Arc<dyn LoaderInterface>,
            php_file_loader,
            DirectoryLoader::new(Arc::clone(&locator), None),
            Psr4DirectoryLoader::new(locator, classes()),
            traceable(None),
        ]);

        if loader.load(&Value::from(name.as_str()), None).is_err() {
            continue;
        }

        let Ok(data) = symfony_yaml::parse_file(
            &file.to_string_lossy(),
            Flags::PARSE_CONSTANT | Flags::PARSE_CUSTOM_TAGS | Flags::PARSE_OBJECT_FOR_MAP,
        ) else {
            continue;
        };
        if data.is_null() {
            continue;
        }

        let result = validator
            .validate(&to_json_data(&data), schema.clone(), None, None)
            .unwrap();

        if let Some(error) = result.error() {
            failures.insert(
                name,
                Value::Array(ErrorFormatter::new().format(error, Multiple::First, None, None)),
            );
        }
    }

    assert_eq!(failures, PhpArray::new());
}

#[test]
fn testSchemaRejectsTheDeprecatedKeyOnRouteDefinitions() {
    let schema = routing_schema();
    let data = StdClass::object(php_array![
        "blog_show" => StdClass::object(php_array![
            "path" => "/blog/{slug}",
            "deprecated" => StdClass::object(php_array!["package" => "acme/blog", "version" => "1.2"]),
        ]),
    ]);

    assert!(
        !Validator::default()
            .validate(&data, schema, None, None)
            .unwrap()
            .is_valid()
    );
}

/// `json_decode(file_get_contents(.../Loader/schema/routing.schema.json))`.
fn routing_schema() -> Value {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/resources/schema/routing.schema.json"
    ))
    .unwrap();
    json::decode_object(&bytes, 512, false).unwrap()
}

/// The `yml` and `yaml` files under `dir`, as `RecursiveDirectoryIterator`
/// finds them (sorted here, for stable output).
fn yaml_files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path
                .extension()
                .is_some_and(|ext| ext == "yml" || ext == "yaml")
            {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// `self::toJsonData($value)`.
fn to_json_data(value: &Value) -> Value {
    let object = value.as_object();
    if let Some(tagged) = object.and_then(|o| o.downcast_ref::<TaggedValue>()) {
        return to_json_data(tagged.get_value());
    }
    if let Some(case) = object.and_then(|o| o.downcast_ref::<EnumCase>()) {
        return Value::from(case.name());
    }
    if let Some(object) = object.filter(|o| o.downcast_ref::<StdClass>().is_some()) {
        return StdClass::object(map(&object.properties()));
    }
    match value {
        Value::Array(array) => Value::Array(map(array)),
        _ => value.clone(),
    }
}

/// `array_map(self::toJsonData(...), $array)`.
fn map(array: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for (key, value) in array.iter() {
        out.insert(key.clone(), to_json_data(value));
    }
    out
}
