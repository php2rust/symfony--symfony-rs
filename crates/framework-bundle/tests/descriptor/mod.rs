//! What upstream's descriptor tests share: the routes of
//! `ObjectsProvider`, `RouteStub`, the fixture files and
//! `assertDescription()`. Each format's test class is a file here, with
//! upstream's test names. Only the route tests are ported.
//!
//! The fixture files are upstream's, copied to `tests/data/descriptor`.
//!
//! Upstream: symfony/framework-bundle Tests/Console/Descriptor/AbstractDescriptorTestCase.php Tests/Console/Descriptor/ObjectsProvider.php

mod json_descriptor;
mod markdown_descriptor;
mod text_descriptor;
mod xml_descriptor;

use php_value::{PhpArray, PhpString, Value};
use symfony_console::exception::Result;
use symfony_console::input::input::Input;
use symfony_console::output::output::{BufferedOutput, VERBOSITY_NORMAL};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_framework_bundle::console::descriptor::descriptor::{
    Describable, DescribeOptions, Descriptor, DescriptorOutput, RouteSubclass, describe,
};
use symfony_routing::compiled_route::CompiledRoute;
use symfony_routing::route::{Arguments, Route};
use symfony_routing::route_collection::RouteCollection;

/// `RouteStub`: a route whose `compile()` gives fixed regexes.
pub struct RouteStub;

impl RouteSubclass for RouteStub {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Console\\Descriptor\\RouteStub"
    }

    fn compile(&self, _route: &Route) -> Result<CompiledRoute> {
        Ok(CompiledRoute::new(
            "",
            "#PATH_REGEX#",
            PhpArray::new(),
            PhpArray::new(),
            Some(PhpString::from("#HOST_REGEX#")),
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new(),
        ))
    }
}

fn array(entries: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, Value::from(*value));
    }
    array
}

/// `new RouteStub($path, $defaults, $requirements, $options, $host,
/// $schemes, $methods, $condition)`.
#[expect(clippy::too_many_arguments, reason = "Route's constructor arguments")]
fn route_stub(
    path: &str,
    defaults: PhpArray,
    requirements: PhpArray,
    options: PhpArray,
    host: &str,
    schemes: &[&str],
    methods: &[&str],
    condition: &str,
) -> Route {
    Route::with(
        path,
        Arguments {
            defaults,
            requirements,
            options,
            host: PhpString::from(host),
            schemes: schemes.iter().map(|s| PhpString::from(*s)).collect(),
            methods: methods.iter().map(|s| PhpString::from(*s)).collect(),
            condition: PhpString::from(condition),
        },
    )
    .unwrap()
}

fn options() -> PhpArray {
    array(&[("opt1", "val1"), ("opt2", "val2")])
}

/// `ObjectsProvider::getRoutes()`.
pub fn routes() -> Vec<(&'static str, Route)> {
    vec![
        (
            "route_1",
            route_stub(
                "/hello/{name}",
                array(&[("name", "Joseph")]),
                array(&[("name", "[a-z]+")]),
                options(),
                "localhost",
                &["http", "https"],
                &["get", "head"],
                "",
            ),
        ),
        (
            "route_2",
            route_stub(
                "/name/add",
                PhpArray::new(),
                PhpArray::new(),
                options(),
                "localhost",
                &["http", "https"],
                &["put", "post"],
                "context.getMethod() in ['GET', 'HEAD', 'POST']",
            ),
        ),
    ]
}

fn collection(routes: Vec<(&str, Route)>) -> RouteCollection {
    let mut collection = RouteCollection::new();
    for (name, route) in routes {
        collection.add(name, route, 0);
    }
    collection
}

/// `ObjectsProvider::getRouteCollections()`.
pub fn route_collections() -> Vec<(&'static str, RouteCollection)> {
    vec![
        ("empty_route_collection", RouteCollection::new()),
        ("route_collection_1", collection(routes())),
        (
            "route_with_generic_host",
            collection(vec![(
                "some_route",
                route_stub(
                    "/some-route",
                    array(&[("_controller", "Controller")]),
                    PhpArray::new(),
                    PhpArray::new(),
                    "",
                    &["https"],
                    &[],
                    "",
                ),
            )]),
        ),
        (
            "route_with_generic_scheme",
            collection(vec![(
                "some_route_with_host",
                route_stub(
                    "/some-route",
                    array(&[("_controller", "strpos")]),
                    PhpArray::new(),
                    PhpArray::new(),
                    "symfony.com",
                    &[],
                    &[],
                    "",
                ),
            )]),
        ),
    ]
}

/// `ObjectsProvider::getRouteCollectionsByHttpMethod()`.
pub fn route_collections_by_http_method() -> Vec<(&'static str, &'static str, RouteCollection)> {
    let collection = collection(routes());

    // Clone the original collection and add a route without any specific method restrictions
    let mut collection_with_route_without_method_restriction = collection.clone();
    collection_with_route_without_method_restriction.add(
        "route_3",
        route_stub(
            "/other/route",
            PhpArray::new(),
            PhpArray::new(),
            options(),
            "localhost",
            &["http", "https"],
            &[],
            "",
        ),
        0,
    );

    vec![
        (
            "GET",
            "route_collection_2",
            collection_with_route_without_method_restriction,
        ),
        ("PUT", "route_collection_3", collection),
    ]
}

/// `file_get_contents(__DIR__.'/../../Fixtures/Descriptor/'.$file)`.
pub fn fixture(file: &str) -> String {
    let path = format!(
        "{}/tests/data/descriptor/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// What the descriptor writes for the object in `assertDescription()`:
/// `raw_output` and `raw_text` (unless set) are true, the buffer is
/// decorated, and the `txt` format also gets a `SymfonyStyle` over it as
/// the `output` option.
pub fn describe_with(
    descriptor: &mut dyn Descriptor,
    format: &str,
    object: Describable<'_>,
    options: DescribeOptions<'_>,
) -> String {
    let options = DescribeOptions {
        raw_output: Some(true),
        route_subclass: Some(&RouteStub),
        ..options
    };
    let mut output = BufferedOutput::new(Some(VERBOSITY_NORMAL), true, None);
    if format == "txt" {
        let input = Input::array(PhpArray::new(), None).unwrap();
        let mut io = SymfonyStyle::new(&input, &mut output).unwrap();
        describe(
            descriptor,
            &mut DescriptorOutput::WithStyle(&mut io),
            object,
            &options,
        )
        .unwrap();
    } else {
        describe(
            descriptor,
            &mut DescriptorOutput::Output(&mut output),
            object,
            &options,
        )
        .unwrap();
    }
    output.fetch()
}

/// `trim()`.
pub fn trim(s: &str) -> &str {
    s.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'))
}

/// `assertDescription($expectedDescription, $describedObject, $options)`
/// for the `xml` and `md` formats, which compare the trimmed texts.
pub fn assert_text_description(
    descriptor: &mut dyn Descriptor,
    format: &str,
    expected: &str,
    object: Describable<'_>,
    options: DescribeOptions<'_>,
) {
    let actual = describe_with(descriptor, format, object, options);
    assert_eq!(trim(expected), trim(&actual));
}

/// `getDescriptionTestData()` of route collections, with `raw_text` set.
pub fn raw_text() -> DescribeOptions<'static> {
    DescribeOptions {
        raw_text: true,
        ..DescribeOptions::default()
    }
}
