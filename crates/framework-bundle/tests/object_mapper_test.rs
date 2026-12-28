//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ObjectMapperTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `ObjectMapper` test case (`functional_app`). The fixtures
//! (`Tests/Fixtures/ObjectMapper`) are declared in the object mapper's
//! class runtime, as PHP declares them; the container makes
//! `TransformCallable` with [`register_services`]. PHP's results are
//! recorded too (`data/functional/ObjectMapper.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ObjectMapperTest.php
#![allow(non_snake_case)]

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, Visibility, engine,
};
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::test::WebTestCase;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_object_mapper::object_mapper_interface::mapper_of;
use symfony_object_mapper::php::{self, Attribute, Attributes, Body, Expr, Stmt, UserClass};
use symfony_object_mapper::{ObjectMapperInterface, Target};

use super::functional_app::{AbstractWebTestCase, data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ObjectMapperTest";

/// The namespace of `Tests/Fixtures/ObjectMapper`.
const FIXTURES: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\ObjectMapper\\";

const MAP: &str = "Symfony\\Component\\ObjectMapper\\Attribute\\Map";

fn fixture(name: &str) -> String {
    format!("{FIXTURES}{name}")
}

fn map_attribute(arguments: PhpArray) -> Attribute {
    Attribute::new(MAP, arguments)
}

fn attributes(class: Vec<Attribute>, properties: Vec<(&str, Vec<Attribute>)>) -> Attributes {
    Attributes {
        class,
        properties: properties
            .into_iter()
            .map(|(p, a)| (p.to_owned(), a))
            .collect(),
        methods: Vec::new(),
    }
}

fn getter(name: &str) -> (MethodInfo, Body) {
    (
        MethodInfo::new("getName").returns("string"),
        Body::Statements(vec![Stmt::Return(Some(Expr::This(name.to_owned())))]),
    )
}

/// Declares the fixtures once, as PHP reflects them.
fn declare_fixtures() {
    static DECLARED: LazyLock<()> = LazyLock::new(|| {
        // #[Map(target: ObjectMapped::class)] final class ObjectToBeMapped
        php::declare(
            UserClass::new(
                ClassInfo::new(&fixture("ObjectToBeMapped")).property(
                    PropertyInfo::new("a")
                        .typed("string")
                        .default_value(Value::from("nottransformed")),
                ),
            )
            .attributes(attributes(
                vec![map_attribute(
                    php_array!["target" => fixture("ObjectMapped")],
                )],
                vec![(
                    "a",
                    vec![map_attribute(
                        php_array!["transform" => fixture("TransformCallable")],
                    )],
                )],
            )),
        );
        php::declare(UserClass::new(
            ClassInfo::new(&fixture("ObjectMapped"))
                .property(PropertyInfo::new("a").typed("string")),
        ));
        // final class TransformCallable implements TransformCallableInterface
        php::declare(
            UserClass::new(
                ClassInfo::new(&fixture("TransformCallable"))
                    .implements(symfony_object_mapper::transform_callable_interface::INTERFACE)
                    .method(
                        MethodInfo::new("__invoke")
                            .parameter(ParameterInfo::new("value").typed("mixed"))
                            .parameter(ParameterInfo::new("source").typed("object"))
                            .parameter(ParameterInfo::new("target").typed("?object"))
                            .returns("mixed"),
                    ),
            )
            .body(
                "__invoke",
                Body::Statements(vec![Stmt::Return(Some(Expr::Value(Value::from(
                    "transformed",
                ))))]),
            ),
        );
        declare_collection_fixtures();
        declare_nested_fixtures();
    });
    LazyLock::force(&DECLARED);
}

/// The fixtures of `testMapCollectionUsesContainerObjectMapper()`.
fn declare_collection_fixtures() {
    // #[Map(target: CollectionTarget::class)] final class CollectionSource
    php::declare(
        UserClass::new(
            ClassInfo::new(&fixture("CollectionSource"))
                .property(PropertyInfo::new("items").typed("array"))
                .method(
                    MethodInfo::new("__construct")
                        .parameter(ParameterInfo::new("items").typed("array")),
                ),
        )
        .promoted(&["items"])
        .body("__construct", Body::Statements(Vec::new()))
        .attributes(attributes(
            vec![map_attribute(
                php_array!["target" => fixture("CollectionTarget")],
            )],
            vec![(
                "items",
                vec![map_attribute(php_array![
                    "transform" => symfony_object_mapper::transform::map_collection::CLASS
                ])],
            )],
        )),
    );
    // #[Map(target: CollectionTargetItem::class)] final class CollectionSourceItem
    let (get_name, get_name_body) = getter("name");
    php::declare(
        UserClass::new(
            ClassInfo::new(&fixture("CollectionSourceItem"))
                .property(
                    PropertyInfo::new("name")
                        .typed("string")
                        .visibility(Visibility::Private),
                )
                .method(
                    MethodInfo::new("__construct")
                        .parameter(ParameterInfo::new("name").typed("string")),
                )
                .method(get_name),
        )
        .promoted(&["name"])
        .body("__construct", Body::Statements(Vec::new()))
        .body("getName", get_name_body)
        .attributes(attributes(
            vec![map_attribute(
                php_array!["target" => fixture("CollectionTargetItem")],
            )],
            Vec::new(),
        )),
    );
    php::declare(UserClass::new(
        ClassInfo::new(&fixture("CollectionTarget"))
            .property(PropertyInfo::new("items").typed("array")),
    ));
    let (get_name, get_name_body) = getter("name");
    php::declare(
        UserClass::new(
            ClassInfo::new(&fixture("CollectionTargetItem"))
                .property(
                    PropertyInfo::new("name")
                        .typed("string")
                        .visibility(Visibility::Private),
                )
                .method(
                    MethodInfo::new("setName")
                        .parameter(ParameterInfo::new("name").typed("string"))
                        .returns("void"),
                )
                .method(get_name),
        )
        .body(
            "setName",
            Body::Statements(vec![Stmt::Assign(
                "name".to_owned(),
                Expr::Var("name".to_owned()),
            )]),
        )
        .body("getName", get_name_body),
    );
}

/// The fixtures of `testMapNestedObjectWhoseClassDeclaresNoMapping()`.
fn declare_nested_fixtures() {
    // final class NestedEntity, final class ParentEntity
    for (class, properties) in [
        ("NestedEntity", vec![("name", "string".to_owned())]),
        (
            "ParentEntity",
            vec![
                ("name", "string".to_owned()),
                ("nested", fixture("NestedEntity")),
            ],
        ),
    ] {
        let mut info = ClassInfo::new(&fixture(class));
        let mut constructor = MethodInfo::new("__construct");
        let names: Vec<&str> = properties.iter().map(|(name, _)| *name).collect();
        for (name, ty) in &properties {
            info = info.property(PropertyInfo::new(name).typed(ty));
            constructor = constructor.parameter(ParameterInfo::new(name).typed(ty));
        }
        php::declare(
            UserClass::new(info.method(constructor))
                .promoted(&names)
                .body("__construct", Body::Statements(Vec::new())),
        );
    }
    // #[Map(source: NestedEntity::class)] final class NestedEntityResource,
    // #[Map(source: ParentEntity::class)] final class ParentEntityResource
    for (class, source, nested) in [
        ("NestedEntityResource", "NestedEntity", None),
        (
            "ParentEntityResource",
            "ParentEntity",
            Some(format!("?{}", fixture("NestedEntityResource"))),
        ),
    ] {
        let mut info =
            ClassInfo::new(&fixture(class)).property(PropertyInfo::new("name").typed("string"));
        let mut constructor = MethodInfo::new("__construct").parameter(
            ParameterInfo::new("name")
                .typed("string")
                .optional(Value::from("")),
        );
        let mut names = vec!["name"];
        if let Some(ty) = nested {
            info = info.property(PropertyInfo::new("nested").typed(&ty));
            constructor = constructor.parameter(
                ParameterInfo::new("nested")
                    .typed(&ty)
                    .optional(Value::Null),
            );
            names.push("nested");
        }
        php::declare(
            UserClass::new(info.method(constructor))
                .promoted(&names)
                .body("__construct", Body::Statements(Vec::new()))
                .attributes(attributes(
                    vec![map_attribute(php_array!["source" => fixture(source)])],
                    Vec::new(),
                )),
        );
    }
}

/// `new $class(...$arguments)` of a fixture.
fn new(class: &str, arguments: &[Value]) -> Value {
    declare_fixtures();
    let object = php::new_instance_without_constructor(&fixture(class)).expect("a fixture");
    if object
        .class_info()
        .is_some_and(|i| i.constructor().is_some())
    {
        engine::call(&object, "__construct", arguments).expect("__construct");
    }
    Value::Object(object)
}

/// The container's constructor of the `TransformCallable` service.
pub fn register_services(registry: &mut ClassRegistry) {
    let class = fixture("TransformCallable");
    let metadata = registry
        .class(&class)
        .map_or_else(
            || {
                ClassMetadata::class(&class).with_interfaces(&[
                    symfony_object_mapper::transform_callable_interface::INTERFACE,
                ])
            },
            |c| (*c).clone(),
        )
        .with_constructor(|_| Ok(new("TransformCallable", &[])));
    registry.add_implementation(metadata);
}

/// `static::getContainer()->get('object_mapper.alias')`.
fn object_mapper(case: &WebTestCase<AbstractWebTestCase>) -> Arc<dyn ObjectMapperInterface> {
    case.boot_kernel(&php_array!["test_case" => "ObjectMapper"])
        .expect("bootKernel");
    case.with_test_container(|container| {
        container.get("object_mapper.alias", InvalidBehavior::Exception)
    })
    .expect("getContainer")
    .as_ref()
    .and_then(mapper_of)
    .expect("object_mapper.alias")
}

fn recorded() -> &'static serde_json::Value {
    &data("ObjectMapper").expect("recorded")["kernels"]["config.yml"]["object_mapper_runs"]
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

#[test]
fn testObjectMapper() {
    with_test_case(CLASS, "testObjectMapper", |case| {
        let object_mapper = object_mapper(case);
        let source = new("ObjectToBeMapped", &[]);
        let mapped = object_mapper
            .map(source.as_object().expect("an object"), Target::None)
            .expect("map");
        let a = engine::read_property(&mapped, "a").expect("a");
        assert_eq!("transformed", text(&a));
        assert_eq!(recorded()["a"].as_str(), Some(text(&a).as_str()));
    });
}

#[test]
fn testMapCollectionUsesContainerObjectMapper() {
    with_test_case(
        CLASS,
        "testMapCollectionUsesContainerObjectMapper",
        |case| {
            let object_mapper = object_mapper(case);
            let items = PhpArray::list([
                new("CollectionSourceItem", &[Value::from("foo")]),
                new("CollectionSourceItem", &[Value::from("bar")]),
            ]);
            let source = new("CollectionSource", &[Value::Array(items)]);

            let mapped = object_mapper
                .map(source.as_object().expect("an object"), Target::None)
                .expect("map");
            assert_eq!(recorded()["class"].as_str(), Some(mapped.class()));

            let Value::Array(items) = engine::read_property(&mapped, "items").expect("items")
            else {
                panic!("an array");
            };
            assert_eq!(2, items.len());
            let names: Vec<(String, String)> = items
                .values()
                .map(|item| {
                    let item = item.as_object().expect("an object");
                    (
                        item.class().to_owned(),
                        text(&engine::call(item, "getName", &[]).expect("getName")),
                    )
                })
                .collect();
            assert_eq!("foo", names[0].1);
            assert_eq!("bar", names[1].1);
            let expected: Vec<(String, String)> = recorded()["items"]
                .as_array()
                .expect("items")
                .iter()
                .map(|pair| {
                    (
                        pair[0].as_str().unwrap_or_default().to_owned(),
                        pair[1].as_str().unwrap_or_default().to_owned(),
                    )
                })
                .collect();
            assert_eq!(expected, names);
        },
    );
}

#[test]
fn testMapNestedObjectWhoseClassDeclaresNoMapping() {
    with_test_case(CLASS, "testMapNestedObject", |case| {
        let object_mapper = object_mapper(case);
        let nested = new("NestedEntity", &[Value::from("Electronics")]);
        let source = new("ParentEntity", &[Value::from("Laptop"), nested]);

        let mapped = object_mapper
            .map(
                source.as_object().expect("an object"),
                Target::Class(fixture("ParentEntityResource")),
            )
            .expect("map");

        let name = engine::read_property(&mapped, "name").expect("name");
        assert_eq!("Laptop", text(&name));
        let nested = engine::read_property(&mapped, "nested").expect("nested");
        let nested = nested.as_object().expect("an object");
        assert_eq!(fixture("NestedEntityResource"), nested.class());
        let name = engine::read_property(nested, "name").expect("name");
        assert_eq!("Electronics", text(&name));
    });
}
