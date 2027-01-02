//! The PHP files of `Tests/Fixtures` that the loader tests load or
//! `require`, ported to Rust: routing files ([`register_php_fixtures`],
//! registered on a `PhpFileLoader` under their paths) and the
//! `*expected*.php` collections.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_routing::loader::configurator::{
    AddTrait, RouteTrait, RoutesReference, RoutingConfigurator,
};
use php2rs_rustfony_routing::loader::{PhpFile, PhpFileLoader, Returned};
use php2rs_rustfony_routing::route::{Arguments, Route};
use php2rs_rustfony_routing::route_collection::{RouteCollection, RouteCollectionObject};
use symfony_config::Error as ConfigError;
use symfony_config::resource::FileResource;

/// `['path' => $path, 'namespace' => 'Symfony\Component\Routing\Tests\Fixtures\Psr4Controllers']`.
fn psr4_resource(path: &str) -> Value {
    Value::Array(php_array![
        "path" => path,
        "namespace" => "Symfony\\Component\\Routing\\Tests\\Fixtures\\Psr4Controllers",
    ])
}

fn none() -> Value {
    Value::Null
}

/// `Fixtures/php_dsl.php` (and the `__invoke()` of
/// `Fixtures/php_object_dsl.php`).
fn php_dsl(routes: &RoutingConfigurator) -> Result<(), ConfigError> {
    routes
        .collection("")?
        .add("foo", "/foo")?
        .condition("abc")?
        .options(&php_array!["utf8" => true])?
        .add("buz", "zub")?
        .controller("foo:act")?
        .stateless(true)?
        .add("controller_class", "/controller")?
        .controller(Value::Array(PhpArray::list([
            Value::from("Acme\\MyApp\\MyController"),
            Value::from("myAction"),
        ])))?;

    routes
        .import("php_dsl_sub.php", None, false, &none())?
        .prefix("/sub", true)?
        .requirements(&php_array!["id" => "\\d+"])?;

    routes
        .import("php_dsl_sub.php", None, false, &none())?
        .name_prefix("z_")?
        .prefix("/zub", true)?;

    routes
        .import("php_dsl_sub_root.php", None, false, &none())?
        .prefix("/bus", false)?;

    routes
        .add("ouf", "/ouf")?
        .schemes(&["https"])?
        .methods(&["GET"])?
        .defaults(&php_array!["id" => 0_i64])?;
    Ok(())
}

/// `Fixtures/locale_and_host/imported.php`.
fn locale_and_host_imported(routes: &RoutingConfigurator) -> Result<(), ConfigError> {
    routes
        .add(
            "imported",
            php_array!["nl" => "/voorbeeld", "en" => "/example"],
        )?
        .controller("ImportedController::someAction")?
        .host(php_array!["nl" => "www.custom.nl", "en" => "www.custom.com"])?
        .add("imported_not_localized", "/here")?
        .controller("ImportedController::someAction")?
        .add("imported_single_host", "/here_again")?
        .controller("ImportedController::someAction")?
        .host("www.custom.com")?;
    Ok(())
}

fn hosts() -> PhpArray {
    php_array!["nl" => "www.example.nl", "en" => "www.example.com"]
}

/// `Fixtures/controller_shortcuts/fluent.php`.
fn controller_shortcuts_fluent(routes: &RoutingConfigurator) -> Result<(), ConfigError> {
    routes
        .add("faq", "/faq.html")?
        .template("pages/faq.html.twig")?
        .defaults(&php_array!["maxAge" => 300_i64])?;

    routes
        .add("doc_debug_mode", "/doc/{version}/debug-mode")?
        .redirect_to_route("doc_page")?
        .defaults(&php_array![
            "page" => "configuration/front_controllers_and_kernel",
            "_fragment" => "debug-mode",
        ])?;

    routes
        .add("doc_index", "/doc/{version}")?
        .redirect_to("/doc/current/{page}")?;

    routes
        .add("external", "/external")?
        .redirect_to("https://example.com/some/path")?;

    routes
        .collection("collection_")?
        .template("pages/faq.html.twig")?
        .defaults(&php_array!["maxAge" => 300_i64])?
        .add("faq", "/collection/faq.html")?;

    routes
        .add(
            "localized_faq",
            php_array!["en" => "/en/faq", "fr" => "/fr/faq"],
        )?
        .template("pages/faq.html.twig")?;

    routes
        .import("../defaults.php", None, false, &none())?
        .redirect_to("/faq.html")?
        .defaults(&php_array!["permanent" => true])?
        .name_prefix("imported_")?;
    Ok(())
}

/// The routing PHP files of `Fixtures` (under `fixtures`).
#[expect(clippy::too_many_lines, reason = "one entry for each fixture file")]
pub fn register_php_fixtures(loader: &PhpFileLoader, fixtures: &str) {
    let files: Vec<(&str, PhpFile)> = vec![
        (
            "php_dsl_add_condition.php",
            PhpFile::callable(|routes| {
                routes
                    .import("php_dsl_sub_add_condition.php", None, false, &none())?
                    .add_condition("request.isSecure()")?;

                routes
                    .collection("c_")?
                    .add_condition("request.isSecure()")?
                    .add("foo", "/foo")?
                    .add_condition("context.getMethod() == \"GET\"")?;
                Ok(())
            }),
        ),
        (
            "php_dsl_sub_add_condition.php",
            PhpFile::callable(|routes| {
                routes
                    .add("with_condition", "/with-condition")?
                    .condition("context.getMethod() == \"GET\"")?;

                routes.add("without_condition", "/without-condition")?;
                Ok(())
            }),
        ),
        (
            "controller_shortcuts/fluent.php",
            PhpFile::callable(controller_shortcuts_fluent),
        ),
        (
            "controller_shortcuts/routing.php",
            PhpFile::array(|| {
                RoutesReference::config(php_array![
                    "faq" => php_array![
                        "path" => "/faq.html",
                        "template" => "pages/faq.html.twig",
                    ],
                    "doc_debug_mode" => php_array![
                        "path" => "/doc/{version}/debug-mode",
                        "redirect_to_route" => "doc_page",
                    ],
                    "external" => php_array![
                        "path" => "/external",
                        "redirect_to" => "https://example.com/some/path",
                    ],
                ])
            }),
        ),
        (
            "validpattern.php",
            PhpFile::new(|_| {
                let mut collection = RouteCollection::new();
                let route = Route::with(
                    "/blog/{slug}",
                    Arguments {
                        defaults: php_array![
                            "_controller" => "MyBlogBundle:Blog:show",
                            "_stateless" => true,
                        ],
                        requirements: php_array!["locale" => "\\w+"],
                        options: php_array!["compiler_class" => "RouteCompiler"],
                        host: "{locale}.example.com".into(),
                        schemes: vec!["https".into()],
                        methods: vec!["GET".into(), "POST".into(), "put".into(), "OpTiOnS".into()],
                        condition: "context.getMethod() == \"GET\"".into(),
                    },
                )
                .map_err(|e| {
                    ConfigError::new(symfony_config::Class::Error, e.message().to_vec())
                })?;
                collection.add("blog_show", route, 0);
                Ok(Returned::Value(
                    RouteCollectionObject::new(collection).to_value(),
                ))
            }),
        ),
        (
            "validresource.php",
            PhpFile::new(|scope| {
                let collection = scope.loader.file_loader().import(
                    &Value::from("validpattern.php"),
                    None,
                    false,
                    None,
                    &Value::Null,
                )?;
                {
                    let object = RouteCollectionObject::of(&collection).unwrap();
                    let mut routes = object.lock();
                    routes.add_defaults(&php_array!["foo" => 123_i64]).unwrap();
                    routes
                        .add_requirements(&php_array!["foo" => "\\d+"])
                        .unwrap();
                    routes.add_options(&php_array!["foo" => "bar"]);
                    routes.set_condition(b"context.getMethod() == \"POST\"");
                    routes
                        .add_prefix(b"/prefix", &PhpArray::new(), &PhpArray::new())
                        .unwrap();
                }
                Ok(Returned::Value(collection))
            }),
        ),
        (
            "with_define_path_variable.php",
            PhpFile::new(|_| {
                Ok(Returned::Value(
                    RouteCollectionObject::new(RouteCollection::new()).to_value(),
                ))
            }),
        ),
        (
            "defaults.php",
            PhpFile::callable(|routes| {
                routes
                    .add("defaults", "/defaults")?
                    .locale("en")?
                    .format("html")?
                    .stateless(true)?;
                Ok(())
            }),
        ),
        (
            "collection-defaults.php",
            PhpFile::callable(|routes| {
                let collection = routes.collection("")?;
                collection
                    .methods(&["GET"])?
                    .defaults(&php_array!["attribute" => true])?
                    .stateless(true)?;

                collection
                    .add("defaultsA", "/defaultsA")?
                    .locale("en")?
                    .format("html")?;

                collection
                    .add("defaultsB", "/defaultsB")?
                    .methods(&["POST"])?
                    .stateless(false)?
                    .locale("en")?
                    .format("html")?;
                Ok(())
            }),
        ),
        (
            "importer-with-defaults.php",
            PhpFile::callable(|routes| {
                routes
                    .import("imported-with-defaults.php", None, false, &none())?
                    .prefix("/defaults", true)?
                    .locale("g_locale")?
                    .format("g_format")?
                    .stateless(true)?;
                Ok(())
            }),
        ),
        (
            "imported-with-defaults.php",
            PhpFile::callable(|routes| {
                routes
                    .add("one", "/one")?
                    .add("two", "/two")?
                    .defaults(&php_array!["specific" => "imported"])?;
                Ok(())
            }),
        ),
        (
            "localized/utf8.php",
            PhpFile::callable(|routes| {
                routes
                    .add("some_route", "/")?
                    .add("some_utf8_route", "/utf8")?
                    .utf8(true)?;
                Ok(())
            }),
        ),
        (
            "localized/importer-with-utf8.php",
            PhpFile::callable(|routes| {
                routes
                    .import("imported-with-utf8.php", None, false, &none())?
                    .utf8(true)?;
                Ok(())
            }),
        ),
        (
            "localized/imported-with-utf8.php",
            PhpFile::callable(|routes| {
                routes.add("utf8_one", "/one")?.add("utf8_two", "/two")?;
                Ok(())
            }),
        ),
        ("php_dsl.php", PhpFile::callable(php_dsl)),
        ("php_object_dsl.php", PhpFile::callable(php_dsl)),
        (
            "php_dsl_sub.php",
            PhpFile::callable(|routes| {
                let add = routes.collection("c_")?;
                add.prefix("pub", true)?;

                add.invoke("root", "/")?;
                add.invoke("bar", "/bar")?;

                add.collection("pub_")?.host("host").add("buz", "buz")?;
                Ok(())
            }),
        ),
        (
            "php_dsl_sub_root.php",
            PhpFile::callable(|routes| {
                let add = routes.collection("r_")?;

                add.invoke("root", "/")?;
                add.invoke("bar", "/bar/")?;
                Ok(())
            }),
        ),
        (
            "glob/php_dsl.php",
            PhpFile::callable(|routes| {
                routes.import("php_dsl_ba?.php", None, false, &none())?;
                Ok(())
            }),
        ),
        (
            "glob/php_dsl_bar.php",
            PhpFile::callable(|routes| {
                let collection = routes.collection("")?;
                collection
                    .add("bar_route", "/bar")?
                    .defaults(&php_array!["_controller" => "AppBundle:Bar:view"])?;
                Ok(())
            }),
        ),
        (
            "glob/php_dsl_baz.php",
            PhpFile::callable(|routes| {
                let collection = routes.collection("")?;
                collection
                    .add("baz_route", "/baz")?
                    .defaults(&php_array!["_controller" => "AppBundle:Baz:view"])?;
                Ok(())
            }),
        ),
        (
            "php_dsl_i18n.php",
            PhpFile::callable(|routes| {
                routes
                    .collection("")?
                    .prefix(php_array!["en" => "/glish"], true)?
                    .add("foo", "/foo")?
                    .add("bar", php_array!["en" => "/bar"])?;

                let collection = routes.add("baz", php_array!["en" => "/baz"])?;
                collection
                    .add(
                        "with_default_path",
                        php_array!["en" => "/hello", "fr" => "/bonjour", 0 => "/hi"],
                    )?
                    .controller("hello")?;

                routes
                    .import("php_dsl_sub_i18n.php", None, false, &none())?
                    .prefix(php_array!["fr" => "/ench"], true)?;
                Ok(())
            }),
        ),
        (
            "php_dsl_sub_i18n.php",
            PhpFile::callable(|routes| {
                let add = routes.collection("c_")?;
                add.prefix("pub", true)?;

                add.invoke("foo", php_array!["fr" => "/foo"])?;
                add.invoke("bar", php_array!["fr" => "/bar"])?;

                routes.add("non_localized", "/non-localized")?;
                Ok(())
            }),
        ),
        (
            "php_dsl_collection_prefix_no_trailing_slash.php",
            PhpFile::callable(|routes| {
                let sub = routes.collection("c_")?;
                sub.prefix("/categories", false)?;
                sub.add("slash", "/")?;
                sub.add("empty", "")?;
                sub.add("show", "/{id}")?;
                Ok(())
            }),
        ),
        (
            "php_dsl_collection_localized_prefix_no_trailing_slash.php",
            PhpFile::callable(|routes| {
                let sub = routes.collection("c_")?;
                sub.prefix(
                    php_array!["en" => "/categories", "fr" => "/categorias"],
                    false,
                )?;
                sub.add("slash", "/")?;
                sub.add("show", "/{id}")?;
                Ok(())
            }),
        ),
        (
            "locale_and_host/imported.php",
            PhpFile::callable(locale_and_host_imported),
        ),
        (
            "locale_and_host/importer-with-host.php",
            PhpFile::callable(|routes| {
                routes
                    .import("imported.php", None, false, &none())?
                    .host(hosts())?;
                Ok(())
            }),
        ),
        (
            "locale_and_host/importer-with-locale-and-host.php",
            PhpFile::callable(|routes| {
                routes
                    .import("imported.php", None, false, &none())?
                    .host(hosts())?
                    .prefix(php_array!["nl" => "/nl", "en" => "/en"], true)?;
                Ok(())
            }),
        ),
        (
            "locale_and_host/importer-with-single-host.php",
            PhpFile::callable(|routes| {
                routes
                    .import("imported.php", None, false, &none())?
                    .host("www.example.com")?;
                Ok(())
            }),
        ),
        (
            "locale_and_host/importer-without-host.php",
            PhpFile::callable(|routes| {
                routes.import("imported.php", None, false, &none())?;
                Ok(())
            }),
        ),
        (
            "locale_and_host/route-with-hosts.php",
            PhpFile::callable(|routes| {
                routes.add("static", "/example")?.host(hosts())?;
                Ok(())
            }),
        ),
        (
            "alias/alias.php",
            PhpFile::callable(|routes| {
                routes.add("route", "/hello")?;
                routes.add("overrided", "/")?;
                routes.alias("alias", "route")?;
                routes
                    .alias("deprecated", "route")?
                    .deprecate("foo/bar", "1.0.0", "")?;
                routes
                    .alias("deprecated-with-custom-message", "route")?
                    .deprecate("foo/bar", "1.0.0", "foo %alias_id%.")?;
                routes.alias("deep", "alias")?;
                routes.alias("overrided", "route")?;
                Ok(())
            }),
        ),
        (
            "when-env.php",
            PhpFile::callable(|routes| {
                if routes.env() == Some("some-env") {
                    routes.add("b", "/b")?;
                    routes.add("a", "/a2")?;
                } else if routes.env() == Some("some-other-env") {
                    routes.add("a", "/a3")?;
                    routes.add("c", "/c")?;
                }

                routes.add("a", "/a1")?;
                Ok(())
            }),
        ),
        (
            "array_routes.php",
            PhpFile::array(|| {
                RoutesReference::config(php_array![
                    "a" => php_array!["path" => "/a"],
                    "b" => php_array!["path" => "/b", "methods" => PhpArray::list([Value::from("GET")])],
                ])
            }),
        ),
        (
            "array_when_env.php",
            PhpFile::array(|| {
                RoutesReference::config(php_array![
                    "when@some-env" => php_array![
                        "x" => php_array!["path" => "/x"],
                    ],
                    "a" => php_array!["path" => "/a"],
                ])
            }),
        ),
        (
            "array_routes_full.php",
            PhpFile::array(|| {
                RoutesReference::config(php_array![
                    "a" => php_array![
                        "path" => "/a",
                        "host" => "example.com",
                        "controller" => "AppBundle:Blog:show",
                        "locale" => "en",
                        "condition" => "request.headers.get('User-Agent') matches '/firefox/i'",
                        "requirements" => php_array!["slug" => "[a-z]+"],
                    ],
                    "b" => php_array![
                        "path" => php_array!["en" => "/b-en", "fr" => "/b-fr"],
                    ],
                    "c_alias" => php_array![
                        "alias" => "a",
                    ],
                ])
            }),
        ),
        (
            "importer-php-returns-array.php",
            PhpFile::array(|| {
                php_array![
                    "blog_show" => php_array![
                        "resource" => "importer-php-returns-array-with-import.yml",
                    ],
                    "direct" => php_array![
                        "path" => "/direct",
                    ],
                ]
            }),
        ),
        (
            "class-attributes.php",
            PhpFile::callable(|routes| {
                routes
                    .import(
                        "Symfony\\Component\\Routing\\Tests\\Fixtures\\Psr4Controllers\\MyController",
                        Some("attribute"),
                        false,
                        &none(),
                    )?
                    .prefix("/my-prefix", true)?;
                Ok(())
            }),
        ),
        (
            "psr4-attributes.php",
            PhpFile::callable(|routes| {
                routes
                    .import(
                        psr4_resource("./Psr4Controllers"),
                        Some("attribute"),
                        false,
                        &none(),
                    )?
                    .prefix("/my-prefix", true)?;
                Ok(())
            }),
        ),
        (
            "psr4-controllers-redirection.php",
            PhpFile::callable(|routes| {
                routes.import(
                    "psr4-controllers-redirection/psr4-attributes.php",
                    None,
                    false,
                    &none(),
                )?;
                Ok(())
            }),
        ),
        (
            "psr4-controllers-redirection/psr4-attributes.php",
            PhpFile::callable(|routes| {
                routes
                    .import(
                        psr4_resource("../Psr4Controllers"),
                        Some("attribute"),
                        false,
                        &none(),
                    )?
                    .prefix("/my-prefix", true)?;
                Ok(())
            }),
        ),
    ];
    for (name, file) in files {
        loader.register(&format!("{fixtures}/{name}"), file);
    }
}

fn file_resource(path: &str) -> std::sync::Arc<FileResource> {
    std::sync::Arc::new(FileResource::new(path.as_bytes()).unwrap())
}

/// A route of the `locale_and_host` expected collections: its host, and
/// its locale with the canonical route name.
fn host_route(path: &str, host: Option<&str>, locale: Option<(&str, &str)>) -> Route {
    let mut route = Route::new(path).unwrap();
    if let Some(host) = host {
        route.set_host(host).unwrap();
    }
    if let Some((locale, canonical)) = locale {
        route
            .set_requirement(b"_locale", locale.as_bytes())
            .unwrap();
        route.set_default(b"_locale", Value::from(locale)).unwrap();
        route
            .set_default(b"_canonical_route", Value::from(canonical))
            .unwrap();
    }
    route
}

/// A route of an expected collection: name, path, host, and locale with
/// the canonical route name.
type HostRoute<'a> = (
    &'a str,
    &'a str,
    Option<&'a str>,
    Option<(&'a str, &'a str)>,
);

/// The routes of `locale_and_host/imported.*`, with the given paths,
/// hosts and locales.
fn imported_routes(
    dir: &str,
    format: &str,
    importer: &str,
    routes: &[HostRoute<'_>],
) -> RouteCollection {
    let mut expected = RouteCollection::new();
    for (name, path, host, locale) in routes {
        let mut route = host_route(path, *host, *locale);
        route
            .set_default(
                b"_controller",
                Value::from("ImportedController::someAction"),
            )
            .unwrap();
        expected.add(*name, route, 0);
    }
    expected.add_resource(file_resource(&format!("{dir}/imported.{format}")));
    expected.add_resource(file_resource(&format!("{dir}/{importer}.{format}")));
    expected
}

/// `locale_and_host/import-with-host-expected-collection.php`.
pub fn import_with_host_expected(dir: &str, format: &str) -> RouteCollection {
    let com = Some("www.example.com");
    let nl = Some("www.example.nl");
    imported_routes(
        dir,
        format,
        "importer-with-host",
        &[
            ("imported.en", "/example", com, Some(("en", "imported"))),
            ("imported.nl", "/voorbeeld", nl, Some(("nl", "imported"))),
            (
                "imported_not_localized.en",
                "/here",
                com,
                Some(("en", "imported_not_localized")),
            ),
            (
                "imported_not_localized.nl",
                "/here",
                nl,
                Some(("nl", "imported_not_localized")),
            ),
            (
                "imported_single_host.en",
                "/here_again",
                com,
                Some(("en", "imported_single_host")),
            ),
            (
                "imported_single_host.nl",
                "/here_again",
                nl,
                Some(("nl", "imported_single_host")),
            ),
        ],
    )
}

/// `locale_and_host/import-with-locale-and-host-expected-collection.php`.
pub fn import_with_locale_and_host_expected(dir: &str, format: &str) -> RouteCollection {
    let com = Some("www.example.com");
    let nl = Some("www.example.nl");
    imported_routes(
        dir,
        format,
        "importer-with-locale-and-host",
        &[
            ("imported.en", "/en/example", com, Some(("en", "imported"))),
            ("imported.nl", "/nl/voorbeeld", nl, Some(("nl", "imported"))),
            (
                "imported_not_localized.en",
                "/en/here",
                com,
                Some(("en", "imported_not_localized")),
            ),
            (
                "imported_not_localized.nl",
                "/nl/here",
                nl,
                Some(("nl", "imported_not_localized")),
            ),
            (
                "imported_single_host.en",
                "/en/here_again",
                com,
                Some(("en", "imported_single_host")),
            ),
            (
                "imported_single_host.nl",
                "/nl/here_again",
                nl,
                Some(("nl", "imported_single_host")),
            ),
        ],
    )
}

/// `locale_and_host/import-with-single-host-expected-collection.php`.
pub fn import_with_single_host_expected(dir: &str, format: &str) -> RouteCollection {
    let com = Some("www.example.com");
    imported_routes(
        dir,
        format,
        "importer-with-single-host",
        &[
            ("imported.en", "/example", com, Some(("en", "imported"))),
            ("imported.nl", "/voorbeeld", com, Some(("nl", "imported"))),
            ("imported_not_localized", "/here", com, None),
            ("imported_single_host", "/here_again", com, None),
        ],
    )
}

/// `locale_and_host/import-without-host-expected-collection.php`.
pub fn import_without_host_expected(dir: &str, format: &str) -> RouteCollection {
    imported_routes(
        dir,
        format,
        "importer-without-host",
        &[
            (
                "imported.en",
                "/example",
                Some("www.custom.com"),
                Some(("en", "imported")),
            ),
            (
                "imported.nl",
                "/voorbeeld",
                Some("www.custom.nl"),
                Some(("nl", "imported")),
            ),
            ("imported_not_localized", "/here", None, None),
            (
                "imported_single_host",
                "/here_again",
                Some("www.custom.com"),
                None,
            ),
        ],
    )
}

/// `locale_and_host/route-with-hosts-expected-collection.php`.
pub fn route_with_hosts_expected(dir: &str, format: &str) -> RouteCollection {
    let mut expected = RouteCollection::new();
    expected.add(
        "static.en",
        host_route("/example", Some("www.example.com"), Some(("en", "static"))),
        0,
    );
    expected.add(
        "static.nl",
        host_route("/example", Some("www.example.nl"), Some(("nl", "static"))),
        0,
    );
    expected.add_resource(file_resource(&format!("{dir}/route-with-hosts.{format}")));
    expected
}

/// `alias/expected.php`.
pub fn alias_expected(dir: &str, format: &str) -> RouteCollection {
    let mut expected = RouteCollection::new();
    expected.add("route", Route::new("/hello").unwrap(), 0);
    expected.add_alias(b"alias", b"route").unwrap();
    expected
        .add_alias(b"deprecated", b"route")
        .unwrap()
        .set_deprecated("foo/bar", "1.0.0", "")
        .unwrap();
    expected
        .add_alias(b"deprecated-with-custom-message", b"route")
        .unwrap()
        .set_deprecated("foo/bar", "1.0.0", "foo %alias_id%.")
        .unwrap();
    expected.add_alias(b"deep", b"alias").unwrap();
    expected.add_alias(b"overrided", b"route").unwrap();
    expected.add_resource(file_resource(&format!("{dir}/alias.{format}")));
    if format == "yaml" {
        expected.add_resource(file_resource(&format!("{dir}/override.{format}")));
    }
    expected
}
