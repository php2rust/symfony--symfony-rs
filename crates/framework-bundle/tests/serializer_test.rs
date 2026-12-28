//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\SerializerTest.php.
//!
//! The kernel is `SerializerKernel`: upstream's functional `AppKernel`
//! (`functional_app`) that is also a compiler pass (`build()` adds it as
//! `Kernel::prepareContainer()` does, before optimization with priority
//! -10000); its classes are in `functional_serializer`. What the tests
//! read is also compared with PHP's (`data/functional/Serializer.json`).
//! `ReflectionProperty::getValue()` of a normalizer's or encoder's
//! `defaultContext` is the component's `default_context()`.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/SerializerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use rstest::rstest;
use serde_json::Value as Json;
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_serializer::component_object::ComponentObject;
use symfony_serializer::php::enum_cases;

use super::functional_app::{Case, KernelBuild, data, with_kernel_test_case};
use super::functional_serializer::{
    BAR, FOO, SERIALIZER_KERNEL, SerializerKernelPass, TRANSLATABLE_BACKED_ENUM, declare,
    nested_normalizer, plain,
};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\SerializerTest";

/// `SerializerKernel`'s `build()` addition: itself as a compiler pass.
fn build() -> KernelBuild {
    Arc::new(|container| {
        container.add_compiler_pass(
            Pass::new(SerializerKernelPass),
            PassType::BeforeOptimization,
            -10000,
        )?;
        Ok(())
    })
}

/// The test with `getKernelClass()` = `SerializerKernel`.
fn test(name: &str, body: impl FnOnce(&Case)) {
    declare();
    with_kernel_test_case(CLASS, name, SERIALIZER_KERNEL, |_| Some(build()), body);
}

/// What PHP read for the root config `root_config`.
fn recorded(root_config: &str) -> &'static Json {
    &data("Serializer").expect("recorded")["kernels"][root_config]["serializer"]
}

/// `static::getContainer()->$method(...$arguments)`.
fn container(case: &Case, method: &str, arguments: &[Value]) -> Value {
    let Value::Object(container) = case.get_container().expect("getContainer") else {
        panic!("the test container is an object");
    };
    container
        .call_method(method, arguments)
        .expect(method)
        .unwrap_or_else(|e| panic!("{method}(): {e:?}"))
}

/// `static::getContainer()->get($id)`.
fn get(case: &Case, id: &str) -> Value {
    container(case, "get", &[Value::from(id)])
}

/// `(new \ReflectionProperty($object, 'defaultContext'))->getValue($object)`.
fn default_context(service: &Value) -> PhpArray {
    ComponentObject::of(service)
        .and_then(|component| component.default_context())
        .expect("a defaultContext property")
}

/// The JSON of a PHP value, as the recorder's `json_encode()` gives it.
fn json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::from(*i),
        Value::Float(f) => Json::from(*f),
        Value::String(s) => Json::from(s.to_string_lossy().into_owned()),
        Value::Array(array) => {
            let is_list = array.keys().enumerate().all(|(i, key)| {
                *key == php2rs_compatibility_tools::value::Key::Int(i64::try_from(i).unwrap_or(-1))
            });
            if is_list {
                Json::from(array.values().map(json).collect::<Vec<_>>())
            } else {
                Json::Object(
                    array
                        .iter()
                        .map(|(key, value)| {
                            let key = match key {
                                php2rs_compatibility_tools::value::Key::Int(i) => i.to_string(),
                                php2rs_compatibility_tools::value::Key::Str(s) => {
                                    s.to_string_lossy().into_owned()
                                }
                            };
                            (key, json(value))
                        })
                        .collect(),
                )
            }
        }
        other => panic!("no JSON for {other:?}"),
    }
}

#[test]
fn testDeserializeArrayOfObject() {
    test("deserialize", |case| {
        case.boot_kernel(&php_array!["test_case" => "Serializer"])
            .expect("bootKernel");

        let serializer = symfony_serializer::component_object::ComponentObject::of(&get(
            case,
            "serializer.alias",
        ))
        .expect("a serializer");
        let result = serializer
            .as_serializer()
            .expect("SerializerInterface")
            .deserialize(
                &Value::string(r#"{"bars": [{"id": 1}, {"id": 2}]}"#),
                FOO,
                "json",
                &PhpArray::new(),
            )
            .expect("deserialize");

        let bar1 = plain(BAR, php_array!["id" => 1]);
        let bar2 = plain(BAR, php_array!["id" => 2]);

        let expected = plain(FOO, php_array!["bars" => php_array![bar1, bar2]]);

        assert!(
            php2rs_compatibility_tools::value::compare::loose_equals(&expected, &result),
            "{result:?}"
        );
        assert_eq!(
            recorded("config.yml")["deserialize"]["value"],
            Json::from(
                php2rs_compatibility_tools::value::serialize::serialize(&result)
                    .to_string_lossy()
                    .into_owned()
            )
        );
    });
}

#[test]
fn testNormalizersAndEncodersUseDefaultContextConfigOption() {
    test("default_context", |case| {
        case.boot_kernel(&php_array![
            "test_case" => "Serializer",
            "root_config" => "default_context.yaml",
        ])
        .expect("bootKernel");

        let ids = container(
            case,
            "getParameter",
            &[Value::from("serializer_test.normalizers_and_encoders")],
        );
        let mut read = Vec::new();
        for normalizer_or_encoder_id in ids.as_array().expect("an array").values() {
            let id = normalizer_or_encoder_id
                .to_php_string()
                .expect("an id")
                .to_string_lossy()
                .into_owned();
            if !container(case, "has", &[Value::from(id.as_str())]).is_truthy() {
                read.push(Json::from(vec![Json::from(id), Json::Null]));
                continue;
            }

            let default_context = default_context(&get(case, &id));

            assert!(
                default_context.contains_key(&php2rs_compatibility_tools::value::Key::from(
                    "fake_context_option"
                )),
                "{id}"
            );
            assert!(
                php2rs_compatibility_tools::value::compare::loose_equals(
                    &Value::from("foo"),
                    default_context
                        .get(&php2rs_compatibility_tools::value::Key::from(
                            "fake_context_option"
                        ))
                        .expect("fake_context_option")
                ),
                "{id}"
            );
            read.push(Json::from(vec![
                Json::from(id),
                serde_json::json!({ "value": json(&Value::Array(default_context)) }),
            ]));
        }
        assert_eq!(
            recorded("default_context.yaml")["default_contexts"],
            Json::from(read)
        );
    });
}

#[test]
fn testSerializeTranslatableBackedEnum() {
    test("translatable_enum", |case| {
        case.boot_kernel(&php_array!["test_case" => "Serializer"])
            .expect("bootKernel");

        let serializer = ComponentObject::of(&get(case, "serializer.alias")).expect("a serializer");
        let get_case = enum_cases(TRANSLATABLE_BACKED_ENUM)
            .and_then(|cases| cases.into_iter().next())
            .expect("TranslatableBackedEnum::Get");

        let yaml = serializer
            .as_serializer()
            .expect("SerializerInterface")
            .serialize(&Value::Object(get_case), "yaml", &PhpArray::new())
            .expect("serialize");
        assert_eq!("GET", yaml.to_string_lossy());
        assert_eq!(
            recorded("config.yml")["translatable_enum_yaml"]["value"],
            Json::from("GET")
        );
    });
}

#[test]
fn testPropertyNormalizerOfNamedSerializerUsesItsDefaultContextConfigOption() {
    test("property_tagged", |case| {
        case.boot_kernel(&php_array![
            "test_case" => "Serializer",
            "root_config" => "default_context.yaml",
        ])
        .expect("bootKernel");

        let normalizer = get(case, "serializer.normalizer.property.tagged.api.alias");

        let default_context = default_context(&normalizer);

        assert!(
            default_context.contains_key(&php2rs_compatibility_tools::value::Key::from(
                "fake_context_option"
            ))
        );
        assert_eq!(
            Some(&Value::from("bar")),
            default_context.get(&php2rs_compatibility_tools::value::Key::from(
                "fake_context_option"
            ))
        );
        assert_eq!(
            recorded("default_context.yaml")["property_tagged_api"]["value"],
            json(&Value::Array(default_context))
        );
    });
}

#[rstest]
#[case::api("api", "bar")]
#[case::minimal("minimal", "baz")]
fn testAutowiredNestedNormalizerOfNamedSerializerUsesItsDefaultContextConfigOption(
    #[case] serializer_name: &str,
    #[case] expected: &str,
) {
    test(&format!("nested_{serializer_name}"), |case| {
        case.boot_kernel(&php_array![
            "test_case" => "Serializer",
            "root_config" => "default_context.yaml",
        ])
        .expect("bootKernel");

        let normalizer = nested_normalizer(&get(
            case,
            &format!("serializer.normalizer.autowired_nested.{serializer_name}.alias"),
        ))
        .expect("->normalizer");

        let default_context = default_context(&normalizer);

        assert_eq!(
            Some(&Value::from(expected)),
            default_context.get(&php2rs_compatibility_tools::value::Key::from(
                "fake_context_option"
            ))
        );
        let class = ComponentObject::of(&normalizer)
            .expect("a normalizer")
            .debug_type();
        assert_eq!(
            recorded("default_context.yaml")["autowired_nested"][serializer_name]["value"],
            Json::from(vec![
                Json::from(class),
                json(&Value::Array(default_context))
            ])
        );
    });
}
