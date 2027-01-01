//! The constructor of the `property_accessor` service
//! ([`php2rs_rustfony_property_access::dependency_injection`]), with the
//! `cache.property_access` (`ArrayAdapter`) and
//! `property_info.reflection_extractor` services `FrameworkBundle` passes
//! it.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::object::ArrayObject;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_property_access::dependency_injection::{self, PropertyAccessorObject};
use php2rs_rustfony_property_access::{PathArg, PropertyAccessorInterface};
use rstest::rstest;
use symfony_cache::array_adapter::ArrayAdapterObject;
use symfony_cache::{ArrayAdapter, dependency_injection as cache_dependency_injection};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_property_info::dependency_injection as property_info_dependency_injection;

fn registry() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    cache_dependency_injection::register_classes(&mut registry);
    property_info_dependency_injection::register_classes(&mut registry);
    dependency_injection::register_classes(&mut registry);
    registry
}

fn construct(registry: &ClassRegistry, class: &str, arguments: &PhpArray) -> Result<Value, String> {
    registry
        .class(class)
        .unwrap()
        .constructor
        .as_ref()
        .unwrap()
        .call(arguments)
        .map_err(|e| e.to_string())
}

/// `FrameworkBundle`'s `property_accessor` service, as the ux-icons test
/// kernel defines it: `new PropertyAccessor(3, 2, $arrayAdapter,
/// $reflectionExtractor, $reflectionExtractor)`.
#[test]
fn the_service_reads_and_writes_arrays() {
    let registry = registry();
    let pool = construct(
        &registry,
        ArrayAdapter::CLASS,
        &php_array![0 => 0, 1 => false],
    )
    .unwrap();
    let extractor = construct(
        &registry,
        "Symfony\\Component\\PropertyInfo\\Extractor\\ReflectionExtractor",
        &PhpArray::new(),
    )
    .unwrap();
    let accessor = construct(
        &registry,
        dependency_injection::CLASS,
        &php_array![0 => 3, 1 => 2, 2 => pool.clone(), 3 => extractor.clone(), 4 => extractor],
    )
    .unwrap();
    let accessor = PropertyAccessorObject::of(&accessor).unwrap();

    let mut array = Value::Array(php_array!["name" => "user"]);
    accessor
        .set_value(&mut array, PathArg::String("[size]"), Value::Int(24))
        .unwrap();
    let read = accessor
        .get_value(&array, PathArg::String("[name]"))
        .unwrap();
    // `throw` 2 is THROW_ON_INVALID_PROPERTY_PATH only: a missing index is null
    let missing = accessor
        .get_value(&array, PathArg::String("[color]"))
        .unwrap();
    assert_eq!(
        (
            Value::Array(php_array!["name" => "user", "size" => 24]),
            Value::from("user"),
            Value::Null,
            true,
        ),
        (
            array,
            read,
            missing,
            ArrayAdapterObject::adapter(&pool).is_some()
        )
    );
}

#[test]
fn the_service_refuses_what_is_not_ported() {
    let registry = registry();
    let refused = [
        construct(
            &registry,
            dependency_injection::CLASS,
            &php_array![2 => "pool"],
        )
        .err(),
        construct(&registry, ArrayAdapter::CLASS, &php_array![4 => "clock"]).err(),
        construct(
            &registry,
            "Symfony\\Component\\PropertyInfo\\Extractor\\ReflectionExtractor",
            &php_array![5 => "inflector"],
        )
        .err(),
    ];
    assert_eq!(
        [
            Some("Symfony\\Component\\DependencyInjection\\Exception\\LogicException: PropertyAccessor takes no string as $cacheItemPool in this port.".to_owned()),
            Some("Symfony\\Component\\DependencyInjection\\Exception\\LogicException: A clock service is not ported: ArrayAdapter takes only null.".to_owned()),
            Some("Symfony\\Component\\DependencyInjection\\Exception\\LogicException: An inflector service is not ported: ReflectionExtractor takes only null.".to_owned()),
        ],
        refused
    );
}

/// `cache.property_access` of a kernel that is not in debug:
/// `PropertyAccessor::createCache('', 0, $version, $logger)` gives a
/// `NullAdapter` (PHP without `APCu`), and an accessor over it works as
/// without a pool.
#[test]
fn create_cache_gives_a_null_adapter() {
    let registry = registry();
    let create_cache = registry
        .class(dependency_injection::CLASS)
        .unwrap()
        .methods
        .iter()
        .find(|m| m.name == "createCache")
        .unwrap()
        .implementation
        .clone()
        .unwrap();
    let pool = create_cache
        .call(&php_array![0 => "", 1 => 0, 2 => "v1", 3 => Value::Null])
        .unwrap();
    let object = pool.as_object().unwrap();
    assert_eq!(
        "Symfony\\Component\\Cache\\Adapter\\NullAdapter",
        object.class()
    );
    assert!(object.instance_of("Psr\\Cache\\CacheItemPoolInterface"));

    let accessor = construct(
        &registry,
        dependency_injection::CLASS,
        &php_array![0 => 3, 1 => 2, 2 => pool],
    )
    .unwrap();
    let accessor = PropertyAccessorObject::of(&accessor).unwrap();
    let array = Value::Array(php_array!["key" => "value"]);
    assert_eq!(
        Value::from("value"),
        accessor
            .get_value(&array, PathArg::String("[key]"))
            .unwrap()
    );
}

/// The service, and a value that PHP code would give it.
fn call(method: &str, arguments: &[Value]) -> Result<Value, String> {
    let accessor = construct(&registry(), dependency_injection::CLASS, &PhpArray::new()).unwrap();
    accessor
        .as_object()
        .unwrap()
        .call_method(method, arguments)
        .expect("the method is there")
        .map_err(|thrown| format!("{}: {}", thrown.class, thrown.message))
}

/// The methods by their names, as `$propertyAccessor->getValue()` calls
/// them in PHP.
#[rstest]
#[case::get_value("getValue", "[name]", Ok("user".into()))]
#[case::names_ignore_the_case("GETVALUE", "[name]", Ok("user".into()))]
#[case::is_readable("isReadable", "[name]", Ok(true.into()))]
#[case::is_not_readable("isReadable", "name", Ok(false.into()))]
#[case::is_writable("isWritable", "[name]", Ok(true.into()))]
#[case::an_error(
    "getValue",
    "name",
    Err("Symfony\\Component\\PropertyAccess\\Exception\\NoSuchPropertyException: Cannot read property \"name\" from an array. Maybe you intended to write the property path as \"[name]\" instead.".to_owned()),
)]
fn a_method_by_its_name(
    #[case] method: &str,
    #[case] path: &str,
    #[case] expected: Result<Value, String>,
) {
    let array = Value::Array(php_array!["name" => "user"]);
    assert_eq!(expected, call(method, &[array, path.into()]));
}

#[test]
fn set_value_by_its_name_changes_an_object() {
    let object = Value::new_object(ArrayObject::new(PhpArray::new()));
    call(
        "setValue",
        &[object.clone(), "[name]".into(), "user".into()],
    )
    .unwrap();
    assert_eq!(
        Ok(Value::from("user")),
        call("getValue", &[object, "[name]".into()])
    );
}

#[test]
fn set_value_by_its_name_refuses_an_array() {
    let array = Value::Array(PhpArray::new());
    assert!(call("setValue", &[array, "[name]".into(), 1.into()]).is_err());
}
