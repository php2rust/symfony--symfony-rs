//! `TextDescriptorTest` (route and container tests). The controller links point to
//! `MyController::__invoke()`, registered at the file and line where
//! upstream declares it.
//!
//! Upstream: symfony/framework-bundle Tests/Console/Descriptor/TextDescriptorTest.php

use std::sync::Mutex;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_framework_bundle::console::descriptor::descriptor::{
    Describable, DescribeOptions, DescriptorOutput, describe,
};
use php2rs_rustfony_framework_bundle::console::descriptor::text_descriptor::{
    TextDescriptor, register_method_location,
};
use rstest::rstest;
use symfony_console::input::input::Input;
use symfony_console::output::output::{BufferedOutput, VERBOSITY_NORMAL};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::Definition;
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_error_handler::error_renderer::file_link_formatter::FileLinkFormatter;
use symfony_routing::route::{Arguments, Route};
use symfony_routing::route_collection::RouteCollection;

use super::{
    container_builder, describe_with, fixture, raw_text, route_collections,
    route_collections_by_http_method, routes, trim,
};

const FORMAT: &str = "txt";

/// `MyController::class`.
const MY_CONTROLLER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Console\\Descriptor\\MyController";

/// `__FILE__` of the test class, where `MyController` is declared.
const FILE: &str =
    "upstream/symfony/framework-bundle/Tests/Console/Descriptor/TextDescriptorTest.php";

/// The start line of `MyController::__invoke()`.
const LINE: i64 = 173;

/// `normalizeOutput($output)`: `\e[NX\e[NC` as N spaces.
fn normalize_output(output: &str) -> String {
    let output = output.replace("\r\n", "\n");
    let mut normalized = String::with_capacity(output.len());
    let mut rest = output.as_str();
    while let Some(start) = rest.find("\x1b[") {
        normalized.push_str(&rest[..start]);
        let tail = &rest[start + 2..];
        let erase = tail
            .find('X')
            .filter(|&x| x > 0 && tail[..x].bytes().all(|b| b.is_ascii_digit()))
            .and_then(|x| {
                let after = tail[x + 1..].strip_prefix("\x1b[")?;
                let c = after
                    .find('C')
                    .filter(|&c| c > 0 && after[..c].bytes().all(|b| b.is_ascii_digit()))?;
                Some((tail[..x].parse::<usize>().ok()?, x + 1 + 2 + c + 1))
            });
        if let Some((count, length)) = erase {
            normalized.push_str(&" ".repeat(count));
            rest = &tail[length..];
        } else {
            normalized.push_str("\x1b[");
            rest = tail;
        }
    }
    normalized.push_str(rest);
    normalized
}

/// `assertDescription()` with `getDescriptor()`'s formatter.
fn assert_description(
    file_link_formatter: Option<FileLinkFormatter>,
    expected: &str,
    object: Describable<'_>,
    options: DescribeOptions<'_>,
) {
    let mut descriptor = TextDescriptor::new(file_link_formatter);
    let actual = describe_with(&mut descriptor, FORMAT, object, options);
    assert_eq!(trim(expected), trim(&normalize_output(&actual)));
}

/// `new FileLinkFormatter('myeditor://open?file=%f&line=%l')`.
fn file_link_formatter() -> FileLinkFormatter {
    register_method_location(MY_CONTROLLER, "__invoke", FILE, LINE);
    FileLinkFormatter::new(Some(b"myeditor://open?file=%f&line=%l"))
}

/// `expandFixturePlaceholders($expectedDescription)`.
fn expand_fixture_placeholders(expected: &str) -> String {
    expected
        .replace("[:file:]", FILE)
        .replace("[:line:]", &LINE.to_string())
}

/// `getDescribeRouteWithControllerTestData($suffix)`.
fn routes_with_controller(suffix: &str) -> Vec<(Route, String)> {
    routes()
        .into_iter()
        .map(|(name, mut route)| {
            route
                .set_default(
                    b"_controller",
                    Value::from(format!("{MY_CONTROLLER}::__invoke").as_str()),
                )
                .unwrap();
            (route, fixture(&format!("{name}{suffix}.{FORMAT}")))
        })
        .collect()
}

/// `getRouteCollectionWithControllers()`.
fn route_collection_with_controllers() -> RouteCollection {
    let mut collection = RouteCollection::new();
    for (route, _) in routes_with_controller("") {
        let name = if route.path().as_bytes() == b"/hello/{name}" {
            "route_1"
        } else {
            "route_2"
        };
        collection.add(name, route, 0);
    }
    collection
}

#[test]
fn testDescribeRouteCollection() {
    for (name, routes) in route_collections() {
        assert_description(
            None,
            &fixture(&format!("{name}.{FORMAT}")),
            Describable::RouteCollection(&routes),
            raw_text(),
        );
    }
}

#[test]
fn testDescribeRouteCollectionWithHttpMethodFilter() {
    for (method, name, routes) in route_collections_by_http_method() {
        assert_description(
            None,
            &fixture(&format!("{name}.{FORMAT}")),
            Describable::RouteCollection(&routes),
            DescribeOptions {
                method,
                ..raw_text()
            },
        );
    }
}

#[test]
fn testDescribeRoute() {
    for (name, route) in routes() {
        assert_description(
            None,
            &fixture(&format!("{name}.{FORMAT}")),
            Describable::Route(&route),
            raw_text(),
        );
    }
}

#[test]
fn testDescribeRouteWithControllerLink() {
    for (route, expected) in routes_with_controller("_link") {
        assert_description(
            Some(file_link_formatter()),
            &expand_fixture_placeholders(&expected),
            Describable::Route(&route),
            DescribeOptions::default(),
        );
    }
}

#[test]
fn testDescribeRouteWithControllerLinkInRawMode() {
    for (route, expected) in routes_with_controller("_link_raw") {
        assert_description(
            Some(file_link_formatter()),
            &expected,
            Describable::Route(&route),
            raw_text(),
        );
    }
}

#[test]
fn testDescribeRouteCollectionWithControllerLink() {
    let expected = fixture("route_collection_1_link.txt");
    assert_description(
        Some(file_link_formatter()),
        &expand_fixture_placeholders(&expected),
        Describable::RouteCollection(&route_collection_with_controllers()),
        DescribeOptions {
            show_controllers: true,
            ..DescribeOptions::default()
        },
    );
}

#[test]
fn testDescribeRouteCollectionWithControllerLinkInRawMode() {
    let expected = fixture("route_collection_1_link_raw.txt");
    assert_description(
        Some(file_link_formatter()),
        &expected,
        Describable::RouteCollection(&route_collection_with_controllers()),
        DescribeOptions {
            show_controllers: true,
            ..raw_text()
        },
    );
}

/// `assertDescription()` without a file link formatter.
fn assert_container_description(
    expected: &str,
    object: Describable<'_>,
    options: DescribeOptions<'_>,
) {
    assert_description(None, expected, object, options);
}

#[test]
fn testDescribeContainerParameters() {
    super::describe_container_parameters(FORMAT, assert_container_description);
}

#[test]
fn testDescribeContainerBuilder() {
    super::describe_container_builder(FORMAT, assert_container_description);
}

#[test]
fn testDescribeContainerExistingClassDefinition() {
    super::describe_container_existing_class_definition(FORMAT, assert_container_description);
}

#[test]
fn testDescribeContainerDefinitionWithTaggedClassMap() {
    super::describe_container_definition_with_tagged_class_map(
        FORMAT,
        assert_container_description,
    );
}

#[test]
fn testDescribeContainerDefinition() {
    super::describe_container_definition(FORMAT, assert_container_description);
}

#[test]
fn testDescribeContainerDefinitionWithArgumentsShown() {
    super::describe_container_definition_with_arguments_shown(FORMAT, assert_container_description);
}

#[test]
fn testDescribeContainerAlias() {
    super::describe_container_alias(FORMAT, assert_container_description);
}

#[test]
fn testDescribeContainerDefinitionWhichIsAnAlias() {
    super::describe_container_definition_which_is_an_alias(FORMAT, assert_container_description);
}

#[test]
fn testDescribeContainerParameter() {
    super::describe_container_parameter(FORMAT, assert_container_description);
}

#[test]
fn testDescribeContainerBuilderWithPriorityTags() {
    super::describe_container_builder_with_priority_tags(FORMAT, assert_container_description);
}

#[test]
fn testDescribeContainerBuilderWithTaggedItemPriorityTags() {
    super::describe_container_builder_with_tagged_item_priority_tags(
        FORMAT,
        assert_container_description,
    );
}

#[test]
fn testDescribeTaggedServicesWithScalarAttributes() {
    let mut builder = container_builder();
    builder
        .register("service_1", Some("Full\\Qualified\\Class1"))
        .unwrap()
        .add_tag(
            "tag1",
            php_array!["true" => true, "false" => false, "null" => Value::Null, "int" => 0],
        );
    builder
        .register("service_2", Some("Full\\Qualified\\Class2"))
        .unwrap()
        .add_tag("tag1", php_array!["string" => "foo"]);

    assert_container_description(
        &fixture("builder_scalar_attributes_tag1.txt"),
        Describable::ContainerBuilder(&mut builder),
        DescribeOptions {
            tag: Some("tag1"),
            ..DescribeOptions::default()
        },
    );
}

/// `describeAsText($object, $options)`: a plain buffer under a style.
fn describe_as_text(object: Describable<'_>, options: &DescribeOptions<'_>) -> String {
    let mut output = BufferedOutput::new(Some(VERBOSITY_NORMAL), false, None);
    let input = Input::array(PhpArray::new(), None).unwrap();
    let mut io = SymfonyStyle::new(&input, &mut output).unwrap();
    describe(
        &mut TextDescriptor::new(None),
        &mut DescriptorOutput::WithStyle(&mut io),
        object,
        options,
    )
    .unwrap();
    drop(io);
    output.fetch()
}

#[test]
fn testDescribeRouteKeepsTextThatLooksLikeStyleTags() {
    let route = Route::with(
        "/post/{comment}",
        Arguments {
            defaults: php_array!["title" => "<info>x</info>"],
            requirements: php_array!["comment" => r"\d+"],
            host: PhpString::from("{info}.example.com"),
            condition: PhpString::from(r#"request.getHost() matches "/(?<error>a)/""#),
            ..Arguments::default()
        },
    )
    .unwrap();

    let output = describe_as_text(
        Describable::Route(&route),
        &DescribeOptions {
            name: Some("post_comment"),
            ..DescribeOptions::default()
        },
    );

    assert!(output.contains(r"(?P<comment>\d+)"), "{output}");
    assert!(output.contains(r"(?P<info>[^\.]++)"), "{output}");
    assert!(output.contains("title: <info>x</info>"), "{output}");
    assert!(
        output.contains(r#"request.getHost() matches "/(?<error>a)/""#),
        "{output}"
    );
}

#[test]
fn testDescribeContainerKeepsTextThatLooksLikeStyleTags() {
    let parameters = ParameterBag::new(&php_array!["foo" => "<info>foo</info>"]).unwrap();
    let output = describe_as_text(
        Describable::ParameterBag(&parameters),
        &DescribeOptions::default(),
    );
    assert!(output.contains("<info>foo</info>"), "{output}");

    let definition = Definition::with_class("Foo");
    definition
        .set_arguments(php_array!["<info>argument</info>", "</error>"])
        .add_tag("tag", php_array!["attribute" => "<info>attribute</info>"]);
    let output = describe_as_text(
        Describable::Definition(&definition),
        &DescribeOptions::default(),
    );

    assert!(output.contains("<info>argument</info>"), "{output}");
    assert!(output.contains("</error>"), "{output}");
    assert!(
        output.contains("attribute: <info>attribute</info>"),
        "{output}"
    );
}

#[rstest]
#[case::all(None)]
#[case::name(Some("FOO"))]
fn testDescribeContainerEnvVarsKeepsTextThatLooksLikeStyleTags(#[case] name: Option<&str>) {
    let mut builder = container_builder();
    builder
        .set_parameter(".debug.container.env_vars", php_array!["FOO"])
        .unwrap();
    builder
        .set_parameter("env(FOO)", "<info>foo</info>")
        .unwrap();

    let output = describe_as_text(
        Describable::SharedContainerBuilder(&Mutex::new(builder)),
        &DescribeOptions {
            env_vars: true,
            name,
            ..DescribeOptions::default()
        },
    );
    assert!(output.contains("<info>foo</info>"), "{output}");
}

#[test]
fn testGetDeprecations() {
    super::get_deprecations(FORMAT, assert_container_description);
}

#[test]
fn testGetClassDescription() {
    super::get_class_description();
}

#[test]
fn testDescribeEventDispatcher() {
    super::describe_event_dispatcher(FORMAT, assert_container_description);
}

#[test]
fn testDescribeCallable() {
    super::describe_callable(FORMAT, assert_container_description);
}

#[test]
fn testDescribeDeprecatedCallable() {
    super::describe_deprecated_callable(FORMAT, assert_container_description);
}
