//! What upstream's descriptor tests share: the routes of
//! `ObjectsProvider`, `RouteStub`, the fixture files and
//! `assertDescription()`. Each format's test class is a file here, with
//! upstream's test names.
//!
//! `CallableClass` is a PHP object with its three methods for the
//! callables, and an event-dispatcher object for the listener.
//!
//! The fixture files are upstream's, copied to `tests/data/descriptor`.
//!
//! Upstream: symfony/framework-bundle Tests/Console/Descriptor/AbstractDescriptorTestCase.php Tests/Console/Descriptor/ObjectsProvider.php

mod json_descriptor;
mod markdown_descriptor;
mod text_descriptor;
mod xml_descriptor;

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_framework_bundle::console::descriptor::descriptor::{
    CONTAINER_INTERFACE, Describable, DescribeOptions, Descriptor, DescriptorOutput, RouteSubclass,
    describe,
};
use symfony_console::exception::Result;
use symfony_console::input::input::Input;
use symfony_console::output::output::{BufferedOutput, VERBOSITY_NORMAL};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::argument::{
    AbstractArgument, EnvClosureArgument, IteratorArgument, LazyProxyArgument,
    ServiceClosureArgument, TaggedClassMapArgument,
};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, with_class_registry,
};
use symfony_dependency_injection::compiler::AS_TAGGED_ITEM;
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_dependency_injection::reference::Reference;
use symfony_dependency_injection::{Alias, ContainerBuilder, Definition};
use symfony_event_dispatcher::{
    Callable, EventDispatcher, EventDispatcherInterface, EventObject, Listener, Throwable,
    UndefinedMethod,
};
use symfony_http_kernel::controller::{Controller, ControllerResult};
use symfony_http_kernel::controller_resolver::ClosureObject;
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
/// the `output` option. As in `setUp()`, `COLUMNS` is 121; the classes
/// are those of `ObjectsProvider.php`.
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
    let columns = symfony_console::env::getenv("COLUMNS");
    symfony_console::env::putenv("COLUMNS", Some("121"));
    let mut output = BufferedOutput::new(Some(VERBOSITY_NORMAL), true, None);
    with_class_registry(&fixture_classes(), || {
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
    });
    symfony_console::env::putenv("COLUMNS", columns.as_deref());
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

/// The namespace of the classes `ObjectsProvider.php` declares.
const NS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Console\\Descriptor\\";

/// `TaggedItemWithPriorityClass::class`.
pub const TAGGED_ITEM_WITH_PRIORITY_CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Console\\Descriptor\\TaggedItemWithPriorityClass";

/// `TaggedItemWithPriorityMethodClass::class`.
pub const TAGGED_ITEM_WITH_PRIORITY_METHOD_CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Console\\Descriptor\\TaggedItemWithPriorityMethodClass";

/// `#[AsTaggedItem(priority: $priority)]`.
fn as_tagged_item(priority: i64) -> AttributeMetadata {
    let mut arguments = PhpArray::new();
    arguments.insert("priority", Value::Int(priority));
    AttributeMetadata {
        class: AS_TAGGED_ITEM.to_owned(),
        arguments,
    }
}

/// The classes `ObjectsProvider.php` declares, as reflection sees them:
/// their doc comments, attributes and `getDefaultPriority()`.
pub fn fixture_classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    // the container's own interface, for the `service_container` service
    registry.add_class(ClassMetadata::interface(CONTAINER_INTERFACE).with_doc_comment(
        "/**\n * ContainerInterface is the interface implemented by service container classes.\n *\n * @author Fabien Potencier <fabien@symfony.com>\n * @author Johannes M. Schmitt <schmittjoh@gmail.com>\n */",
    ));
    registry.add_class(ClassMetadata::class(&format!("{NS}ClassWithoutDocComment")));
    registry.add_class(
        ClassMetadata::class(&format!("{NS}ClassWithDocComment"))
            .with_doc_comment("/**\n * This is a class with a doc comment.\n */"),
    );
    registry.add_class(
        ClassMetadata::class(&format!("{NS}ClassWithDocCommentOnMultipleLines")).with_doc_comment(
            "/**\n * This is the first line of the description.\n * This is the second line.\n *\n * This is the third and shouldn't be shown.\n *\n * @annot should not be parsed\n */",
        ),
    );
    registry.add_class(
        ClassMetadata::class(&format!("{NS}ClassWithDocCommentWithoutInitialSpace"))
            .with_doc_comment("/**\n *Foo.\n *\n * @annot should not be parsed\n */"),
    );
    registry.add_class(
        ClassMetadata::class(&format!("{NS}ClassWithTagOnlyDocComment"))
            .with_doc_comment("/** @template T of object */"),
    );
    registry.add_class(
        ClassMetadata::class(&format!("{NS}ClassWithDocCommentWithInlineTags")).with_doc_comment(
            "/**\n * Decrypts what an {@see EncrypterInterface} produced, as {@link https://example.com/spec the spec} says.\n */",
        ),
    );
    let mut tagged_item = ClassMetadata::class(TAGGED_ITEM_WITH_PRIORITY_CLASS);
    tagged_item.attributes.push(as_tagged_item(30));
    registry.add_class(tagged_item);
    let mut tagged_item_method = ClassMetadata::class(TAGGED_ITEM_WITH_PRIORITY_METHOD_CLASS)
        .with_method(
            MethodMetadata::public("getDefaultPriority")
                .with_static(true)
                .with_return_type("int")
                .with_returns(Value::Int(10)),
        );
    tagged_item_method.attributes.push(as_tagged_item(99));
    registry.add_class(tagged_item_method);
    Arc::new(registry)
}

/// A `ContainerBuilder` that reflects [`fixture_classes()`].
pub fn container_builder() -> ContainerBuilder {
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(fixture_classes());
    builder
}

/// A case of an enum of the bundle's fixtures.
fn enum_case(class: &str, name: &str, value: Option<&str>) -> Value {
    Value::Object(
        EnumCase::new(
            format!("Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\{class}"),
            name,
            value.map(Value::from),
        )
        .object(),
    )
}

/// `FooUnitEnum::$name`.
pub fn foo_unit_enum(name: &str) -> Value {
    enum_case("FooUnitEnum", name, None)
}

/// `Suit::cases()`.
fn suit_cases() -> Vec<Value> {
    [
        ("Hearts", "H"),
        ("Diamonds", "D"),
        ("Clubs", "C"),
        ("Spades", "S"),
    ]
    .into_iter()
    .map(|(name, value)| enum_case("Suit", name, Some(value)))
    .collect()
}

/// An array with string keys.
fn map(entries: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    array
}

/// A list.
fn list(values: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

/// `ObjectsProvider::getContainerParameters()`.
pub fn container_parameters() -> Vec<(&'static str, ParameterBag)> {
    let parameters_1 = ParameterBag::new(&map(vec![
        ("integer", Value::Int(12)),
        ("string", Value::from("Hello world!")),
        ("boolean", Value::Bool(true)),
        (
            "array",
            list(vec![
                Value::Int(12),
                Value::from("Hello world!"),
                Value::Bool(true),
            ]),
        ),
    ]))
    .unwrap();

    let parameters_enums = ParameterBag::new(&map(vec![
        ("unit_enum", foo_unit_enum("BAR")),
        ("backed_enum", suit_cases().remove(0)),
        ("array_of_enums", list(suit_cases())),
        (
            "map",
            Value::Array(map(vec![
                (
                    "mixed",
                    list(vec![suit_cases().remove(0), foo_unit_enum("BAR")]),
                ),
                ("single", foo_unit_enum("BAR")),
            ])),
        ),
    ]))
    .unwrap();

    let mut parameter_bag = ParameterBag::new(&map(vec![
        ("integer", Value::Int(12)),
        ("string", Value::from("Hello world!")),
    ]))
    .unwrap();
    parameter_bag
        .deprecate("string", "symfony/framework-bundle", "6.4", None)
        .unwrap();

    vec![
        ("parameters_1", parameters_1),
        ("parameters_enums", parameters_enums),
        ("deprecated_parameters", parameter_bag),
    ]
}

/// `ObjectsProvider::getContainerParameter()`: the builder, and the
/// fixture names.
pub fn container_parameter() -> ContainerBuilder {
    let mut builder = container_builder();
    builder.set_parameter("database_name", "symfony").unwrap();
    builder
        .set_parameter(
            "twig.form.resources",
            list(
                [
                    "bootstrap_3_horizontal_layout.html.twig",
                    "bootstrap_3_layout.html.twig",
                    "form_div_layout.html.twig",
                    "form_table_layout.html.twig",
                ]
                .into_iter()
                .map(Value::from)
                .collect(),
            ),
        )
        .unwrap();
    builder.set_parameter("deprecated_foo", "bar").unwrap();
    builder
        .deprecate_parameter("deprecated_foo", "symfony/framework-bundle", "6.4", None)
        .unwrap();
    builder
}

/// `ObjectsProvider::getContainerDeprecations()`.
pub fn container_deprecations() -> Vec<(&'static str, ContainerBuilder)> {
    let cache_dir = format!("{}/tests/data/descriptor/cache", env!("CARGO_MANIFEST_DIR"));
    let builder = |container_class: &str| {
        let mut builder = container_builder();
        builder
            .set_parameter("kernel.cache_dir", cache_dir.as_str())
            .unwrap();
        builder
            .set_parameter("kernel.build_dir", cache_dir.as_str())
            .unwrap();
        builder
            .set_parameter("kernel.container_class", container_class)
            .unwrap();
        builder
    };

    vec![
        ("deprecations", builder("KernelContainerWith")),
        ("deprecations_empty", builder("KernelContainerWithout")),
    ]
}

/// `ObjectsProvider::getContainerBuilders()`.
pub fn container_builders() -> Vec<(&'static str, ContainerBuilder)> {
    let mut builder_1 = container_builder();
    builder_1
        .set_definitions(
            container_definitions()
                .into_iter()
                .map(|(id, definition)| (id.to_owned(), definition)),
        )
        .unwrap();
    builder_1
        .set_aliases(
            container_aliases()
                .into_iter()
                .map(|(id, alias)| (id.to_owned(), alias)),
        )
        .unwrap();

    vec![("builder_1", builder_1)]
}

/// `ObjectsProvider::getContainerDefinitionsWithExistingClasses()`.
pub fn container_definitions_with_existing_classes() -> Vec<(&'static str, Definition)> {
    vec![
        (
            "existing_class_def_1",
            Definition::with_class(&format!("{NS}ClassWithDocComment")),
        ),
        (
            "existing_class_def_2",
            Definition::with_class(&format!("{NS}ClassWithoutDocComment")),
        ),
    ]
}

/// `ObjectsProvider::getContainerDefinitionsWithTaggedClassMap()`.
fn container_definitions_with_tagged_class_map() -> Vec<(&'static str, Definition)> {
    let tagged_class_map = TaggedClassMapArgument::new("app.message", Some("format"), Vec::new());
    tagged_class_map.set_values(map(vec![(
        "foo",
        Value::from("Full\\Qualified\\FooMessage"),
    )]));

    let definition = Definition::with_class("Full\\Qualified\\Class1");
    definition
        .set_public(true)
        .add_argument(tagged_class_map.to_value());

    vec![("definition_tagged_class_map", definition)]
}

/// `new Reference($id)`.
fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

/// `$definition->addTag($name, $attributes)`.
fn tag(definition: &Definition, name: &str, attributes: Vec<(&str, Value)>) {
    definition.add_tag(name, map(attributes));
}

/// `new LazyProxyArgument(new Reference('.definition_2'), $interfaces)`.
fn lazy_proxy(interfaces: PhpArray) -> Value {
    LazyProxyArgument::new(Reference::new(".definition_2"), &Value::Array(interfaces))
        .unwrap()
        .to_value()
}

/// `ObjectsProvider::getContainerDefinitions()`.
pub fn container_definitions() -> Vec<(&'static str, Definition)> {
    let definition_1 = Definition::with_class("Full\\Qualified\\Class1");
    let definition_2 = Definition::with_class("Full\\Qualified\\Class2");
    let definition_3 = Definition::with_class("Full\\Qualified\\Class3");

    definition_1
        .set_public(true)
        .set_synthetic(false)
        .set_lazy(true)
        .set_abstract(true)
        .add_argument(reference(".definition_2"))
        .add_argument("%parameter%")
        .add_argument(Definition::new(
            Some("inline_service"),
            PhpArray::list([Value::from("arg1"), Value::from("arg2")]),
        ))
        .add_argument(list(vec![
            Value::from("foo"),
            reference(".definition_2"),
            Value::from(Definition::with_class("inline_service")),
        ]))
        .add_argument(IteratorArgument::new(PhpArray::list([
            reference("definition_1"),
            reference(".definition_2"),
            lazy_proxy(PhpArray::new()),
        ])))
        .add_argument(AbstractArgument::new("placeholder").to_value())
        .add_argument(lazy_proxy(PhpArray::new()))
        .add_argument(lazy_proxy(PhpArray::list([
            Value::from("Full\\Qualified\\Interface1"),
            Value::from("Full\\Qualified\\Interface2"),
        ])))
        .add_argument(EnvClosureArgument::new("%env(FOO)%", Value::Null, false).unwrap())
        .add_argument(EnvClosureArgument::new("%env(BAR)%", Value::from("baz"), true).unwrap())
        .set_factory(list(vec![
            Value::from("Full\\Qualified\\FactoryClass"),
            Value::from("get"),
        ]));

    definition_2
        .set_public(false)
        .set_synthetic(true)
        .set_file(Some("/path/to/file"))
        .set_lazy(false)
        .set_abstract(false);
    tag(
        &definition_2,
        "tag1",
        vec![
            ("attr1", Value::from("val1")),
            ("attr2", Value::from("val2")),
        ],
    );
    tag(&definition_2, "tag1", vec![("attr3", Value::from("val3"))]);
    tag(&definition_2, "tag2", vec![]);
    tag(
        &definition_2,
        "tag3",
        vec![(
            "array_attr",
            list(vec![
                Value::from("foo"),
                Value::from("bar"),
                list(vec![list(vec![list(vec![list(vec![Value::from("ccc")])])])]),
            ]),
        )],
    );
    definition_2
        .add_method_call("setMailer", PhpArray::list([reference("mailer")]), false)
        .unwrap();
    definition_2.set_factory(list(vec![reference("factory.service"), Value::from("get")]));

    definition_3
        .set_file(Some("/path/to/file"))
        .set_factory(list(vec![
            Value::from(Definition::with_class("Full\\Qualified\\FactoryClass")),
            Value::from("get"),
        ]));

    vec![
        ("definition_1", definition_1),
        (".definition_2", definition_2),
        (".definition_3", definition_3),
        (
            "definition_without_class",
            Definition::new(None, PhpArray::new()),
        ),
    ]
}

/// A definition of `ObjectsProvider::getContainerDefinitionsWithPriorityTags()`:
/// public, synthetic, with a file.
fn priority_definition(class: &str) -> Definition {
    let definition = Definition::with_class(class);
    definition
        .set_public(true)
        .set_synthetic(true)
        .set_file(Some("/path/to/file"))
        .set_lazy(false)
        .set_abstract(false);
    definition
}

/// `ObjectsProvider::getContainerBuildersWithPriorityTags()`.
pub fn container_builders_with_priority_tags() -> Vec<(&'static str, ContainerBuilder)> {
    let definition_1 = priority_definition("Full\\Qualified\\Class1");
    tag(
        &definition_1,
        "tag1",
        vec![("attr1", Value::from("val1")), ("priority", Value::Int(30))],
    );
    tag(&definition_1, "tag1", vec![("attr2", Value::from("val2"))]);
    tag(&definition_1, "tag2", vec![]);
    definition_1
        .add_method_call("setMailer", PhpArray::list([reference("mailer")]), false)
        .unwrap();
    definition_1.set_factory(list(vec![reference("factory.service"), Value::from("get")]));

    let definition_2 = priority_definition("Full\\Qualified\\Class2");
    tag(
        &definition_2,
        "tag1",
        vec![
            ("attr1", Value::from("val1")),
            ("attr2", Value::from("val2")),
            ("priority", Value::Int(-20)),
        ],
    );

    let definition_3 = priority_definition("Full\\Qualified\\Class3");
    tag(
        &definition_3,
        "tag1",
        vec![
            ("attr1", Value::from("val1")),
            ("attr2", Value::from("val2")),
            ("priority", Value::Int(0)),
        ],
    );
    tag(
        &definition_3,
        "tag1",
        vec![("attr3", Value::from("val3")), ("priority", Value::Int(40))],
    );

    let definition_4 = priority_definition("Full\\Qualified\\Class4");
    tag(&definition_4, "tag1", vec![("priority", Value::Int(0))]);

    let mut builder = container_builder();
    builder
        .set_definitions([
            ("definition_1".to_owned(), definition_1),
            ("definition_2".to_owned(), definition_2),
            ("definition_3".to_owned(), definition_3),
            ("definition_4".to_owned(), definition_4),
        ])
        .unwrap();
    vec![("builder", builder)]
}

/// `ObjectsProvider::getContainerBuildersWithTaggedItemPriorityTags()`.
pub fn container_builders_with_tagged_item_priority_tags() -> Vec<(&'static str, ContainerBuilder)>
{
    let no_priority = Definition::with_class(TAGGED_ITEM_WITH_PRIORITY_CLASS);
    no_priority.set_public(true);
    tag(&no_priority, "tag1", vec![("attr1", Value::from("val1"))]);

    let attribute_priority = Definition::with_class(TAGGED_ITEM_WITH_PRIORITY_CLASS);
    attribute_priority.set_public(true).set_autoconfigured(true);
    tag(
        &attribute_priority,
        "tag1",
        vec![("attr1", Value::from("val1"))],
    );

    let tag_priority = Definition::with_class("Full\\Qualified\\Class1");
    tag_priority.set_public(true);
    tag(&tag_priority, "tag1", vec![("priority", Value::Int(20))]);

    let method_priority = Definition::with_class(TAGGED_ITEM_WITH_PRIORITY_METHOD_CLASS);
    method_priority.set_public(true).set_autoconfigured(true);
    tag(&method_priority, "tag1", vec![]);
    tag(&method_priority, "tag1", vec![("priority", Value::Int(5))]);

    let mut builder = container_builder();
    builder
        .set_definitions([
            ("definition_no_priority".to_owned(), no_priority),
            (
                "definition_attribute_priority".to_owned(),
                attribute_priority,
            ),
            ("definition_tag_priority".to_owned(), tag_priority),
            ("definition_method_priority".to_owned(), method_priority),
        ])
        .unwrap();
    vec![("builder_tagged_item", builder)]
}

/// `ObjectsProvider::getContainerAliases()`.
pub fn container_aliases() -> Vec<(&'static str, Alias)> {
    vec![
        ("alias_1", Alias::new("service_1", true)),
        (".alias_2", Alias::new(".service_2", false)),
    ]
}

/// The `getDescribeContainerBuilderTestData()` variations.
pub fn container_builder_variations() -> Vec<(&'static str, DescribeOptions<'static>)> {
    let show_hidden = DescribeOptions {
        show_hidden: true,
        ..DescribeOptions::default()
    };
    vec![
        ("services", show_hidden),
        ("public", DescribeOptions::default()),
        (
            "tag1",
            DescribeOptions {
                tag: Some("tag1"),
                ..show_hidden
            },
        ),
        (
            "tags",
            DescribeOptions {
                group_by: Some("tags"),
                ..show_hidden
            },
        ),
        ("arguments", DescribeOptions::default()),
    ]
}

/// `getDescribeContainerDefinitionWithArgumentsShownTestData()`.
pub fn container_definitions_with_arguments() -> Vec<(String, Definition)> {
    let mut definitions: Vec<(String, Definition)> = container_definitions()
        .into_iter()
        .map(|(key, definition)| {
            (
                key.replace("definition_", "definition_arguments_"),
                definition,
            )
        })
        .collect();
    let with_enum = Definition::with_class("definition_with_enum");
    with_enum.set_argument(0, foo_unit_enum("FOO"));
    definitions.push(("definition_arguments_with_enum".to_owned(), with_enum));

    let with_scalars = Definition::with_class("definition_with_scalars");
    with_scalars.set_arguments(php_array![
        true,
        false,
        Value::Null,
        "",
        "foo",
        0,
        php_array![false, Value::Null],
    ]);
    tag(
        &with_scalars,
        "tag1",
        vec![
            ("true", Value::Bool(true)),
            ("false", Value::Bool(false)),
            ("null", Value::Null),
            ("empty", Value::from("")),
            ("string", Value::from("foo")),
            ("int", Value::Int(0)),
        ],
    );
    definitions.push(("definition_arguments_with_scalars".to_owned(), with_scalars));

    let iterator = IteratorArgument::new(php_array![
        reference("service_1"),
        ServiceClosureArgument::new(reference("service_2")).to_value(),
        Value::from(Definition::with_class("inlined_service")),
        "foo",
        php_array!["foo", "bar"],
        IteratorArgument::new(php_array![reference("service_3")]).to_value(),
    ]);
    let with_iterator = Definition::with_class("definition_with_iterator");
    with_iterator.set_arguments(php_array![iterator.to_value()]);
    definitions.push((
        "definition_arguments_with_iterator".to_owned(),
        with_iterator,
    ));
    definitions
}

/// `sprintf('%s.%s', trim($name, '.'), $format)`.
pub fn fixture_name(name: &str, format: &str) -> String {
    format!("{}.{format}", name.trim_matches('.'))
}

/// The classes of `getClassDescriptionTestData()` and their descriptions.
pub fn class_descriptions() -> Vec<(String, &'static str)> {
    vec![
        (
            format!("{NS}ClassWithDocCommentOnMultipleLines"),
            "This is the first line of the description. This is the second line.",
        ),
        (
            format!("{NS}ClassWithDocCommentWithoutInitialSpace"),
            "Foo.",
        ),
        (format!("{NS}ClassWithoutDocComment"), ""),
        (
            format!("{NS}ClassWithDocComment"),
            "This is a class with a doc comment.",
        ),
        (
            format!("{NS}ClassWithDocCommentWithInlineTags"),
            "Decrypts what an EncrypterInterface produced, as the spec says.",
        ),
        (format!("{NS}ClassWithTagOnlyDocComment"), ""),
    ]
}

/// A format's `assertDescription($expected, $object, $options)`.
pub type Assert = fn(&str, Describable<'_>, DescribeOptions<'_>);

/// `testDescribeContainerParameters`.
pub fn describe_container_parameters(format: &str, assert: Assert) {
    for (name, parameters) in container_parameters() {
        assert(
            &fixture(&fixture_name(name, format)),
            Describable::ParameterBag(&parameters),
            raw_text(),
        );
    }
}

/// `testDescribeContainerBuilder`.
pub fn describe_container_builder(format: &str, assert: Assert) {
    for (name, mut builder) in container_builders() {
        for (suffix, options) in container_builder_variations() {
            assert(
                &fixture(&format!("{name}_{suffix}.{format}")),
                Describable::ContainerBuilder(&mut builder),
                DescribeOptions {
                    raw_text: true,
                    ..options
                },
            );
        }
    }
}

/// `testDescribeContainerExistingClassDefinition`.
pub fn describe_container_existing_class_definition(format: &str, assert: Assert) {
    for (name, definition) in container_definitions_with_existing_classes() {
        assert(
            &fixture(&fixture_name(name, format)),
            Describable::Definition(&definition),
            raw_text(),
        );
    }
}

/// `testDescribeContainerDefinitionWithTaggedClassMap`.
pub fn describe_container_definition_with_tagged_class_map(format: &str, assert: Assert) {
    for (name, definition) in container_definitions_with_tagged_class_map() {
        assert(
            &fixture(&fixture_name(name, format)),
            Describable::Definition(&definition),
            raw_text(),
        );
    }
}

/// `testDescribeContainerDefinition`.
pub fn describe_container_definition(format: &str, assert: Assert) {
    for (name, definition) in container_definitions() {
        assert(
            &fixture(&fixture_name(name, format)),
            Describable::Definition(&definition),
            raw_text(),
        );
    }
}

/// `testDescribeContainerDefinitionWithArgumentsShown`.
pub fn describe_container_definition_with_arguments_shown(format: &str, assert: Assert) {
    for (name, definition) in container_definitions_with_arguments() {
        assert(
            &fixture(&fixture_name(&name, format)),
            Describable::Definition(&definition),
            raw_text(),
        );
    }
}

/// `testDescribeContainerAlias`.
pub fn describe_container_alias(format: &str, assert: Assert) {
    for (name, alias) in container_aliases() {
        assert(
            &fixture(&fixture_name(name, format)),
            Describable::Alias(&alias),
            raw_text(),
        );
    }
}

/// `testDescribeContainerDefinitionWhichIsAnAlias`.
pub fn describe_container_definition_which_is_an_alias(format: &str, assert: Assert) {
    let (_, mut builder) = container_builders().remove(0);
    let definition_1 = builder.get_definition("definition_1").unwrap();
    builder.set_definition("service_1", definition_1).unwrap();
    let definition_2 = builder.get_definition(".definition_2").unwrap();
    builder.set_definition(".service_2", definition_2).unwrap();

    for (name, _) in container_aliases() {
        let file = name.replace("alias_", "alias_with_definition_");
        assert(
            &fixture(&fixture_name(&file, format)),
            Describable::ContainerBuilder(&mut builder),
            DescribeOptions {
                id: Some(name),
                ..raw_text()
            },
        );
    }
}

/// `testDescribeContainerParameter`.
pub fn describe_container_parameter(format: &str, assert: Assert) {
    let mut builder = container_parameter();
    for (name, parameter) in [
        ("parameter", "database_name"),
        ("array_parameter", "twig.form.resources"),
        ("deprecated_parameter", "deprecated_foo"),
    ] {
        assert(
            &fixture(&fixture_name(name, format)),
            Describable::ContainerBuilder(&mut builder),
            DescribeOptions {
                parameter: Some(parameter),
                ..raw_text()
            },
        );
    }
}

/// `testDescribeContainerBuilderWithPriorityTags`.
pub fn describe_container_builder_with_priority_tags(format: &str, assert: Assert) {
    for (name, mut builder) in container_builders_with_priority_tags() {
        assert(
            &fixture(&format!("{name}_priority_tag.{format}")),
            Describable::ContainerBuilder(&mut builder),
            DescribeOptions {
                tag: Some("tag1"),
                ..raw_text()
            },
        );
    }
}

/// `testDescribeContainerBuilderWithTaggedItemPriorityTags`.
pub fn describe_container_builder_with_tagged_item_priority_tags(format: &str, assert: Assert) {
    for (name, mut builder) in container_builders_with_tagged_item_priority_tags() {
        assert(
            &fixture(&format!("{name}_priority_tag.{format}")),
            Describable::ContainerBuilder(&mut builder),
            DescribeOptions {
                tag: Some("tag1"),
                ..raw_text()
            },
        );
    }
}

/// `testGetClassDescription`.
pub fn get_class_description() {
    let classes = fixture_classes();
    for (class, expected) in class_descriptions() {
        assert_eq!(
            expected,
            php2rs_rustfony_framework_bundle::console::descriptor::descriptor::get_class_description(
                &class,
                Some(&classes),
            ),
            "{class}"
        );
    }
}

/// `testGetDeprecations`.
pub fn get_deprecations(format: &str, assert: Assert) {
    for (name, mut builder) in container_deprecations() {
        assert(
            &fixture(&fixture_name(name, format)),
            Describable::ContainerBuilder(&mut builder),
            DescribeOptions {
                deprecations: true,
                ..raw_text()
            },
        );
    }
}

/// `CallableClass::class`.
const CALLABLE_CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Console\\Descriptor\\CallableClass";

/// `new CallableClass()`, as a PHP value.
#[derive(Debug)]
struct CallableClass;

impl php2rs_compatibility_tools::value::value::PhpObject for CallableClass {
    fn class(&self) -> &str {
        CALLABLE_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec![
            "__invoke".to_owned(),
            "staticMethod".to_owned(),
            "method".to_owned(),
        ]
    }
}

/// `new CallableClass()`, as an event listener.
struct CallableClassListener;

impl Callable for CallableClassListener {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Console\\Descriptor\\CallableClass"
    }

    fn call(
        &self,
        method: &str,
        _event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), Throwable> {
        if ["__invoke", "staticMethod", "method"]
            .iter()
            .any(|m| m.eq_ignore_ascii_case(method))
        {
            Ok(())
        } else {
            Err(UndefinedMethod::error(Callable::class(self), method))
        }
    }
}

/// `static fn () => 'Closure'`.
fn anonymous_closure() -> Value {
    ClosureObject::anonymous(
        Controller::new(|_| Ok(ControllerResult::Value(Value::from("Closure")))),
        Vec::<String>::new(),
    )
    .object()
}

/// `getEventDispatchers()`.
pub fn event_dispatchers() -> Vec<(&'static str, EventDispatcher)> {
    let event_dispatcher = EventDispatcher::new();

    event_dispatcher
        .add_listener(
            "event1",
            Listener::function("var_dump", |_, _, _| Ok(())),
            255,
        )
        .unwrap();
    event_dispatcher
        .add_listener("event1", Listener::closure(|_, _, _| Ok(())), -1)
        .unwrap();
    event_dispatcher
        .add_listener(
            "event2",
            Listener::Invokable(Arc::new(CallableClassListener)),
            0,
        )
        .unwrap();

    vec![("event_dispatcher_1", event_dispatcher)]
}

/// `getCallables()`.
pub fn callables() -> Vec<(&'static str, Value)> {
    let object = || Value::Object(Arc::new(CallableClass));
    vec![
        ("callable_1", Value::from("array_key_exists")),
        (
            "callable_2",
            Value::Array(PhpArray::list([
                Value::from(CALLABLE_CLASS),
                Value::from("staticMethod"),
            ])),
        ),
        (
            "callable_3",
            Value::Array(PhpArray::list([object(), Value::from("method")])),
        ),
        (
            "callable_4",
            Value::from(format!("{CALLABLE_CLASS}::staticMethod").as_str()),
        ),
        ("callable_6", anonymous_closure()),
        ("callable_7", object()),
        (
            "callable_from_callable",
            ClosureObject::new(
                "__invoke",
                Some(CALLABLE_CLASS.to_owned()),
                false,
                Vec::<String>::new(),
                Controller::new(|_| Ok(ControllerResult::Value(Value::Null))),
            )
            .with_this(object())
            .object(),
        ),
    ]
}

/// `getDeprecatedCallables()`.
pub fn deprecated_callables() -> Vec<(&'static str, Value)> {
    vec![(
        "callable_5",
        Value::Array(PhpArray::list([
            Value::from(
                "Symfony\\Bundle\\FrameworkBundle\\Tests\\Console\\Descriptor\\ExtendedCallableClass",
            ),
            Value::from("parent::staticMethod"),
        ])),
    )]
}

/// `testDescribeEventDispatcher`: each dispatcher with the `events` and
/// `event1` variations.
pub fn describe_event_dispatcher(format: &str, assert: Assert) {
    for (name, event_dispatcher) in event_dispatchers() {
        for (suffix, event) in [("events", None), ("event1", Some("event1"))] {
            assert(
                &fixture(&format!("{name}_{suffix}.{format}")),
                Describable::EventDispatcher(&event_dispatcher),
                DescribeOptions {
                    event,
                    ..raw_text()
                },
            );
        }
    }
}

/// `testDescribeCallable`.
pub fn describe_callable(format: &str, assert: Assert) {
    for (name, callable) in callables() {
        assert(
            &fixture(&fixture_name(name, format)),
            Describable::Callable(&callable),
            raw_text(),
        );
    }
}

/// `testDescribeDeprecatedCallable`.
pub fn describe_deprecated_callable(format: &str, assert: Assert) {
    for (name, callable) in deprecated_callables() {
        assert(
            &fixture(&fixture_name(name, format)),
            Describable::Callable(&callable),
            raw_text(),
        );
    }
}
