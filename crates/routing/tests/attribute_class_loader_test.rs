//! Port of Symfony\Component\Routing\Tests\Loader\AttributeClassLoaderTest.php.
//!
//! The fixture classes are PHP's reflection of them, recorded
//! (`attribute_fixtures.rs`).
//!
//! Upstream: symfony/routing Tests/Loader/AttributeClassLoaderTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_routing::alias::Alias;
use php2rs_rustfony_routing::exception::Class;
use php2rs_rustfony_routing::route::Route;
use php2rs_rustfony_routing::route_collection::RouteCollection;
use symfony_config::loader::LoaderInterface;

use crate::attribute_fixtures::{FIXTURES, traceable};
use crate::common::list;

fn load(class: &str) -> RouteCollection {
    traceable(None)
        .load_class(format!("{FIXTURES}{class}").as_bytes())
        .unwrap()
}

fn route<'a>(routes: &'a RouteCollection, name: &str) -> &'a Route {
    routes.get(name.as_bytes()).unwrap().unwrap()
}

fn path(routes: &RouteCollection, name: &str) -> String {
    String::from_utf8_lossy(route(routes, name).path().as_bytes()).into_owned()
}

fn names(routes: &RouteCollection) -> Vec<String> {
    routes
        .all()
        .into_iter()
        .map(|(n, _)| String::from_utf8_lossy(n.as_bytes()).into_owned())
        .collect()
}

fn alias(routes: &RouteCollection, name: &str) -> Option<Alias> {
    routes.alias(name.as_bytes()).cloned()
}

/// `getDefault($name)`: `null` for a missing default.
fn default(routes: &RouteCollection, name: &str, key: &str) -> Value {
    route(routes, name)
        .default_value(key.as_bytes())
        .cloned()
        .unwrap_or(Value::Null)
}

fn error(class: &str) -> (Class, String) {
    let e = traceable(None)
        .load_class(format!("{FIXTURES}{class}").as_bytes())
        .unwrap_err();
    (
        e.class(),
        String::from_utf8_lossy(e.message().as_bytes()).into_owned(),
    )
}

#[test]
fn testGetResolver() {
    let e = traceable(None).get_resolver().err().unwrap();
    assert_eq!(
        "Symfony\\Component\\Routing\\Exception\\LogicException",
        e.class().name()
    );
}

#[test]
fn testSupportsChecksResource() {
    let cases: [(Value, bool); 7] = [
        (Value::string("class"), true),
        (Value::string("\\fully\\qualified\\class\\name"), true),
        (
            Value::string("namespaced\\class\\without\\leading\\slash"),
            true,
        ),
        (Value::string("ÿClassWithLegalSpecialCharacters"), true),
        (Value::string("5"), false),
        (Value::string("foo.foo"), false),
        (Value::Null, false),
    ];
    let loader = traceable(None);
    for (resource, expected) in cases {
        assert_eq!(
            expected,
            loader.supports(&resource, None),
            "->supports() returns true if the resource is loadable: {resource:?}"
        );
    }
}

#[test]
fn testSupportsChecksTypeIfSpecified() {
    let loader = traceable(None);
    assert!(loader.supports(&Value::string("class"), Some(b"attribute")));
    assert!(!loader.supports(&Value::string("class"), Some(b"foo")));
}

#[test]
fn testSimplePathRoute() {
    let routes = load("ActionPathController");
    assert_eq!(1, routes.count());
    assert_eq!("/path", path(&routes, "action"));
    assert_eq!(
        Some(Alias::new("action")),
        alias(&routes, &format!("{FIXTURES}ActionPathController::action"))
    );
}

#[test]
fn testRequirementsWithoutPlaceholderName() {
    let (class, message) = error("RequirementsWithoutPlaceholderNameController");
    assert_eq!(Class::PhpInvalidArgument, class);
    assert!(message.starts_with("A placeholder name must be a string (0 given). Did you forget to specify the placeholder key for the requirement \"foo\""));
}

#[test]
fn testInvokableControllerLoader() {
    let routes = load("InvokableController");
    assert_eq!(1, routes.count());
    assert_eq!("/here", path(&routes, "lol"));
    assert_eq!(&list(&["GET", "POST"]), route(&routes, "lol").methods());
    assert_eq!(&list(&["https"]), route(&routes, "lol").schemes());
    assert_eq!(
        Some(Alias::new("lol")),
        alias(&routes, &format!("{FIXTURES}InvokableController"))
    );
    assert_eq!(
        Some(Alias::new("lol")),
        alias(&routes, &format!("{FIXTURES}InvokableController::__invoke"))
    );
}

#[test]
fn testInvokableFQCNAliasConflictController() {
    let class = format!("{FIXTURES}InvokableFQCNAliasConflictController");
    let routes = load("InvokableFQCNAliasConflictController");
    assert_eq!(1, routes.count());
    assert_eq!("/foobarccc", path(&routes, &class));
    assert_eq!(None, alias(&routes, &class));
    assert_eq!(
        Some(Alias::new(class.as_str())),
        alias(&routes, &format!("{class}::__invoke"))
    );
}

#[test]
fn testInvokableMethodControllerLoader() {
    let routes = load("InvokableMethodController");
    assert_eq!(1, routes.count());
    assert_eq!("/here", path(&routes, "lol"));
    assert_eq!(&list(&["GET", "POST"]), route(&routes, "lol").methods());
    assert_eq!(&list(&["https"]), route(&routes, "lol").schemes());
    assert_eq!(
        Some(Alias::new("lol")),
        alias(&routes, &format!("{FIXTURES}InvokableMethodController"))
    );
    assert_eq!(
        Some(Alias::new("lol")),
        alias(
            &routes,
            &format!("{FIXTURES}InvokableMethodController::__invoke")
        )
    );
}

#[test]
fn testInvokableMethodControllerExcludedByEnv() {
    let routes = load("InvokableMethodWithEnvController");
    let class = format!("{FIXTURES}InvokableMethodWithEnvController");
    assert_eq!(1, routes.count());
    assert_eq!("/show", path(&routes, "show"));
    assert_eq!(
        Some(Alias::new("show")),
        alias(&routes, &format!("{class}::show"))
    );
    assert_eq!(None, alias(&routes, &class));
    assert_eq!(None, alias(&routes, &format!("{class}::__invoke")));
}

#[test]
fn testInvokableLocalizedControllerLoading() {
    let routes = load("InvokableLocalizedController");
    assert_eq!(2, routes.count());
    assert_eq!("/here", path(&routes, "action.en"));
    assert_eq!("/hier", path(&routes, "action.nl"));
}

#[test]
fn testLocalizedPathRoutes() {
    let routes = load("LocalizedActionPathController");
    assert_eq!(2, routes.count());
    assert_eq!("/path", path(&routes, "action.en"));
    assert_eq!("/pad", path(&routes, "action.nl"));

    assert_eq!(
        Some(b"nl".as_slice()),
        route(&routes, "action.nl")
            .requirement(b"_locale")
            .map(php2rs_compatibility_tools::value::PhpString::as_bytes)
    );
    assert_eq!(
        Some(b"en".as_slice()),
        route(&routes, "action.en")
            .requirement(b"_locale")
            .map(php2rs_compatibility_tools::value::PhpString::as_bytes)
    );
}

#[test]
fn testLocalizedPathRoutesWithExplicitPathPropety() {
    let routes = load("ExplicitLocalizedActionPathController");
    assert_eq!(2, routes.count());
    assert_eq!("/path", path(&routes, "action.en"));
    assert_eq!("/pad", path(&routes, "action.nl"));
}

#[test]
fn testDefaultValuesForMethods() {
    let routes = load("DefaultValueController");
    assert_eq!(7, routes.count());
    assert_eq!("/{default}/path", path(&routes, "action"));
    assert_eq!(
        Value::string("value"),
        default(&routes, "action", "default")
    );
    assert_eq!(
        Value::string("Symfony"),
        default(&routes, "hello_with_default", "name")
    );
    assert_eq!(
        Value::string("World"),
        default(&routes, "hello_without_default", "name")
    );
    assert_eq!(
        Value::string("diamonds"),
        default(&routes, "string_enum_action", "default")
    );
    assert!(route(&routes, "defaultMappedParam_default").has_default(b"libelle"));
    assert_eq!(
        Value::Null,
        default(&routes, "defaultMappedParam_default", "libelle")
    );
    assert!(route(&routes, "defaultAdvancedMappedParam_default").has_default(b"barLibelle"));
    assert_eq!(
        Value::Null,
        default(&routes, "defaultAdvancedMappedParam_default", "barLibelle")
    );
    assert_eq!(
        Value::Int(20),
        default(&routes, "int_enum_action", "default")
    );
}

#[test]
fn testMethodActionControllers() {
    let routes = load("MethodActionControllers");
    assert_eq!(vec!["put", "post"], names(&routes));
    assert_eq!("/the/path", path(&routes, "put"));
    assert_eq!("/the/path", path(&routes, "post"));
    assert_eq!(
        Some(Alias::new("post")),
        alias(&routes, &format!("{FIXTURES}MethodActionControllers::post"))
    );
    assert_eq!(
        Some(Alias::new("put")),
        alias(&routes, &format!("{FIXTURES}MethodActionControllers::put"))
    );
}

#[test]
fn testInvokableClassRouteLoadWithMethodAttribute() {
    let routes = load("LocalizedMethodActionControllers");
    assert_eq!(4, routes.count());
    assert_eq!("/the/path", path(&routes, "put.en"));
    assert_eq!("/the/path", path(&routes, "post.en"));
}

#[test]
fn testGlobalDefaultsRoutesLoadWithAttribute() {
    let routes = load("GlobalDefaultsClass");
    assert_eq!(4, routes.count());

    assert_eq!(
        "/defaults/specific-locale",
        path(&routes, "specific_locale")
    );
    assert_eq!(
        Value::string("s_locale"),
        default(&routes, "specific_locale", "_locale")
    );
    assert_eq!(
        Value::string("g_format"),
        default(&routes, "specific_locale", "_format")
    );

    assert_eq!(
        "/defaults/specific-format",
        path(&routes, "specific_format")
    );
    assert_eq!(
        Value::string("g_locale"),
        default(&routes, "specific_format", "_locale")
    );
    assert_eq!(
        Value::string("s_format"),
        default(&routes, "specific_format", "_format")
    );

    assert_eq!(
        &list(&["GET"]),
        route(&routes, "redundant_method").methods()
    );
    assert_eq!(
        &list(&["https"]),
        route(&routes, "redundant_scheme").schemes()
    );
}

#[test]
fn testUtf8RoutesLoadWithAttribute() {
    let routes = load("Utf8ActionControllers");
    assert_eq!(vec!["one", "two"], names(&routes));
    assert_eq!(
        Some(&Value::Bool(true)),
        route(&routes, "one").option(b"utf8"),
        "The route must accept utf8"
    );
    assert_eq!(
        Some(&Value::Bool(false)),
        route(&routes, "two").option(b"utf8"),
        "The route must not accept utf8"
    );
}

#[test]
fn testRouteWithPathWithPrefix() {
    let routes = load("PrefixedActionPathController");
    assert_eq!(1, routes.count());
    let route = route(&routes, "action");
    assert_eq!(b"/prefix/path", route.path().as_bytes());
    assert_eq!(b"lol=fun", route.condition().as_bytes());
    assert_eq!(b"frankdejonge.nl", route.host().as_bytes());
}

#[test]
fn testLocalizedRouteWithPathWithPrefix() {
    let routes = load("PrefixedActionLocalizedRouteController");
    assert_eq!(2, routes.count());
    assert_eq!("/prefix/path", path(&routes, "action.en"));
    assert_eq!("/prefix/pad", path(&routes, "action.nl"));
}

#[test]
fn testLocalizedPrefixLocalizedRoute() {
    let routes = load("LocalizedPrefixLocalizedActionController");
    assert_eq!(2, routes.count());
    assert_eq!("/nl/actie", path(&routes, "action.nl"));
    assert_eq!("/en/action", path(&routes, "action.en"));
}

#[test]
fn testInvokableClassMultipleRouteLoad() {
    let routes = load("BazClass");
    let first = route(&routes, "route1");
    assert_eq!(
        b"/1",
        first.path().as_bytes(),
        "->load preserves class route path"
    );
    assert_eq!(
        &list(&["https"]),
        first.schemes(),
        "->load preserves class route schemes"
    );
    assert_eq!(
        &list(&["GET"]),
        first.methods(),
        "->load preserves class route methods"
    );

    let second = route(&routes, "route2");
    assert_eq!(
        b"/2",
        second.path().as_bytes(),
        "->load preserves class route path"
    );
    assert_eq!(
        &list(&["https"]),
        second.schemes(),
        "->load preserves class route schemes"
    );
    assert_eq!(
        &list(&["GET"]),
        second.methods(),
        "->load preserves class route methods"
    );
}

#[test]
fn testMissingPrefixLocale() {
    assert_eq!(
        (
            Class::PhpLogic,
            format!(
                "Route to \"action\" with locale \"en\" is missing a corresponding prefix in class \"{FIXTURES}LocalizedPrefixMissingLocaleActionController\"."
            )
        ),
        error("LocalizedPrefixMissingLocaleActionController")
    );
}

#[test]
fn testMissingRouteLocale() {
    assert_eq!(
        (
            Class::PhpLogic,
            format!(
                "Route to \"{FIXTURES}LocalizedPrefixMissingRouteLocaleActionController::action\" is missing paths for locale(s) \"en\"."
            )
        ),
        error("LocalizedPrefixMissingRouteLocaleActionController")
    );
}

#[test]
fn testRouteWithoutName() {
    let routes = load("MissingRouteNameController");
    let all = routes.all();
    assert_eq!(1, all.len());
    assert_eq!(b"/path", all[0].1.path().as_bytes());
}

#[test]
fn testNothingButName() {
    let routes = load("NothingButNameController");
    let all = routes.all();
    assert_eq!(1, all.len());
    assert_eq!(b"/", all[0].1.path().as_bytes());
}

#[test]
fn testNonExistingClass() {
    // \InvalidArgumentException is a \LogicException.
    let e = traceable(None)
        .load_class(b"ClassThatDoesNotExist")
        .unwrap_err();
    assert_eq!(Class::PhpInvalidArgument, e.class());
}

#[test]
fn testLoadingAbstractClass() {
    // \InvalidArgumentException is a \LogicException.
    assert_eq!(
        Class::PhpInvalidArgument,
        error("AbstractClassController").0
    );
}

#[test]
fn testLocalizedPrefixWithoutRouteLocale() {
    let routes = load("LocalizedPrefixWithRouteWithoutLocale");
    assert_eq!(2, routes.count());
    assert_eq!("/en/suffix", path(&routes, "action.en"));
    assert_eq!("/nl/suffix", path(&routes, "action.nl"));
}

#[test]
fn testLoadingRouteWithPrefix() {
    let routes = load("RouteWithPrefixController");
    assert_eq!(1, routes.count());
    assert_eq!("/prefix/path", path(&routes, "action"));
}

#[test]
fn testWhenEnv() {
    let class = format!("{FIXTURES}RouteWithEnv");
    let routes = traceable(None).load_class(class.as_bytes()).unwrap();
    assert_eq!(0, routes.count());

    let routes = traceable(Some("some-env"))
        .load_class(class.as_bytes())
        .unwrap();
    assert_eq!(3, routes.count());
    assert_eq!("/path", path(&routes, "action"));
    assert_eq!("/path4", path(&routes, "action4"));
    assert_eq!("/path5", path(&routes, "action5"));
}

#[test]
fn testMethodsAndSchemes() {
    let routes = load("MethodsAndSchemes");
    assert_eq!(
        &list(&["GET", "POST"]),
        route(&routes, "array_many").methods()
    );
    assert_eq!(
        &list(&["http", "https"]),
        route(&routes, "array_many").schemes()
    );
    assert_eq!(&list(&["GET"]), route(&routes, "array_one").methods());
    assert_eq!(&list(&["http"]), route(&routes, "array_one").schemes());
    assert_eq!(&list(&["POST"]), route(&routes, "string").methods());
    assert_eq!(&list(&["https"]), route(&routes, "string").schemes());
}

#[test]
fn testLoadingExtendedRouteOnClass() {
    let routes = load("ExtendedRouteOnClassController");
    assert_eq!(1, routes.count());
    assert_eq!(
        "/{section}/class-level/method-level",
        path(&routes, "action")
    );
    let expected: PhpArray = std::iter::once(("section", Value::string("foo"))).collect();
    assert_eq!(&expected, route(&routes, "action").defaults());
}

#[test]
fn testLoadingExtendedRouteOnMethod() {
    let routes = load("ExtendedRouteOnMethodController");
    assert_eq!(1, routes.count());
    assert_eq!("/{section}/method-level", path(&routes, "action"));
    let expected: PhpArray = std::iter::once(("section", Value::string("foo"))).collect();
    assert_eq!(&expected, route(&routes, "action").defaults());
}

#[test]
fn testDefaultRouteName() {
    let routes = load("EncodingClass");
    assert_eq!(
        "symfony_component_routing_tests_fixtures_attributefixtures_encodingclass_routeàction",
        names(&routes)[0]
    );
}

#[test]
fn testAliasesOnMethod() {
    let routes = load("AliasRouteController");
    assert_eq!(1, routes.count());
    assert_eq!("/path", path(&routes, "action_with_alias"));
    assert_eq!(
        Some(Alias::new("action_with_alias")),
        alias(&routes, "alias")
    );
    assert_eq!(
        Some(Alias::new("action_with_alias")),
        alias(&routes, "completely_different_name")
    );
}

#[test]
fn testLocalizedRouteWithAliases() {
    let routes = load("AliasLocalizedRouteController");
    assert_eq!(2, routes.count());
    assert_eq!("/nl/localized", path(&routes, "localized_route.nl_NL"));
    assert_eq!("/fr/localized", path(&routes, "localized_route.fr_FR"));

    assert_eq!(None, alias(&routes, "localized_alias"));
    assert_eq!(
        Some(Alias::new("localized_route.nl_NL")),
        alias(&routes, "localized_alias.nl_NL")
    );
    assert_eq!(
        Some(Alias::new("localized_route.fr_FR")),
        alias(&routes, "localized_alias.fr_FR")
    );
}

#[test]
fn testThrowsWithAliasesOnClass() {
    assert_eq!(
        (
            Class::InvalidArgument,
            format!(
                "Route aliases cannot be used on non-invokable class \"{FIXTURES}AliasClassController\"."
            )
        ),
        error("AliasClassController")
    );
}

#[test]
fn testAliasesOnInvokableClass() {
    let routes = load("AliasInvokableController");
    assert_eq!(1, routes.count());
    assert_eq!("/path", path(&routes, "invokable_path"));
    assert_eq!(Some(Alias::new("invokable_path")), alias(&routes, "alias"));
    assert_eq!(
        Some(Alias::new("invokable_path")),
        alias(&routes, "completely_different_name")
    );
}

fn deprecated(id: &str, package: &str, version: &str, message: &str) -> Alias {
    let mut alias = Alias::new(id);
    alias.set_deprecated(package, version, message).unwrap();
    alias
}

#[test]
fn testDeprecatedAlias() {
    let routes = load("DeprecatedAliasRouteController");
    let expected = deprecated(
        "action_with_deprecated_alias",
        "MyBundleFixture",
        "1.0",
        "The \"%alias_id%\" route alias is deprecated. You should stop using it, as it will be removed in the future.",
    );
    assert_eq!(1, routes.count());
    assert_eq!("/path", path(&routes, "action_with_deprecated_alias"));
    assert_eq!(Some(expected), alias(&routes, "my_other_alias_deprecated"));
}

#[test]
fn testDeprecatedAliasWithCustomMessage() {
    let routes = load("DeprecatedAliasCustomMessageRouteController");
    let expected = deprecated(
        "action_with_deprecated_alias",
        "MyBundleFixture",
        "1.0",
        "%alias_id% alias is deprecated.",
    );
    assert_eq!(1, routes.count());
    assert_eq!("/path", path(&routes, "action_with_deprecated_alias"));
    assert_eq!(Some(expected), alias(&routes, "my_other_alias_deprecated"));
}

#[test]
fn testMultipleDeprecatedAlias() {
    let routes = load("MultipleDeprecatedAliasRouteController");
    assert_eq!(1, routes.count());
    assert_eq!(
        "/path",
        path(&routes, "action_with_multiple_deprecated_alias")
    );

    let dataset = [
        ("my_first_alias_deprecated", "MyFirstBundleFixture", "1.0"),
        ("my_second_alias_deprecated", "MySecondBundleFixture", "2.0"),
        (
            "my_third_alias_deprecated",
            "SurprisedThirdBundleFixture",
            "3.0",
        ),
    ];
    for (alias_name, package, version) in dataset {
        let expected = deprecated(
            "action_with_multiple_deprecated_alias",
            package,
            version,
            "The \"%alias_id%\" route alias is deprecated. You should stop using it, as it will be removed in the future.",
        );
        assert_eq!(Some(expected), alias(&routes, alias_name));
    }
}
