//! Upstream: symfony/object-mapper Tests/ObjectMapperTest.php

use std::collections::HashMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, Hooks, PropertyInfo, PropertyKind, Type as ReflectionType, Visibility, engine,
};
use php2rs_compatibility_tools::value::value::same_object;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};
use php2rs_rustfony_object_mapper::attribute::map;
use php2rs_rustfony_object_mapper::condition::{ClassRule, ClassRuleList};
use php2rs_rustfony_object_mapper::exception::{Error, Result};
use php2rs_rustfony_object_mapper::metadata::{
    Mapping, ObjectMapperMetadataFactoryInterface, ReflectionObjectMapperMetadataFactory,
    ReverseClassObjectMapperMetadataFactory,
};
use php2rs_rustfony_object_mapper::object_mapper::{Config, PropertyAccessor};
use php2rs_rustfony_object_mapper::object_mapper_interface::mapper_value;
use php2rs_rustfony_object_mapper::php::{self, Attribute, Attributes, Body, Callback, UserClass};
use php2rs_rustfony_object_mapper::{ObjectMapper, ObjectMapperInterface, Target};
use psr_container::{ContainerInterface, Throwable};
use rstest::rstest;
use symfony_property_access::PropertyAccess;

use crate::bodies::{READS, TRANSFORMS, date, date_text};
use crate::declared::{
    anonymous, assert_equals, call, case, declare, define, fixture, get, get_value, method_info,
    new, new_named, parameter_info, property_info, set, std_object, value,
};

// --- Helpers ---

/// A metadata factory as a PHP value (`ServiceLoadedValueTransformer`
/// holds one).
pub struct FactoryObject(pub Arc<dyn ObjectMapperMetadataFactoryInterface>);

impl std::fmt::Debug for FactoryObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ReflectionObjectMapperMetadataFactory")
    }
}

impl php2rs_compatibility_tools::value::PhpObject for FactoryObject {
    #[expect(clippy::unnecessary_literal_bound, reason = "the trait's signature")]
    fn class(&self) -> &str {
        "Symfony\\Component\\ObjectMapper\\Metadata\\ReflectionObjectMapperMetadataFactory"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case(self.class())
            || class.eq_ignore_ascii_case(
                "Symfony\\Component\\ObjectMapper\\Metadata\\ObjectMapperMetadataFactoryInterface",
            )
    }
}

fn factory_value(factory: Arc<dyn ObjectMapperMetadataFactoryInterface>) -> Value {
    Value::Object(php2rs_compatibility_tools::value::value::new_object(
        FactoryObject(factory),
    ))
}

/// `getServiceLocator($factories)`: an anonymous container over an array.
struct ServiceLocator(HashMap<String, Value>);

impl ContainerInterface for ServiceLocator {
    fn get(&self, id: &[u8]) -> std::result::Result<Value, Throwable> {
        let id = String::from_utf8_lossy(id);
        self.0.get(id.as_ref()).cloned().ok_or_else(|| {
            Arc::new(Thrown::new(
                "Error",
                format!("Undefined array key \"{id}\""),
                0,
            )) as Throwable
        })
    }

    fn has(&self, id: &[u8]) -> bool {
        self.0.contains_key(String::from_utf8_lossy(id).as_ref())
    }
}

fn service_locator(factories: &[(&str, Value)]) -> Arc<dyn ContainerInterface> {
    Arc::new(ServiceLocator(
        factories
            .iter()
            .map(|(id, v)| ((*id).to_owned(), v.clone()))
            .collect(),
    ))
}

/// `$this->createStub(ObjectMapperMetadataFactoryInterface::class)` whose
/// `create()` returns `mappings`.
struct StubFactory(Vec<Mapping>);

impl ObjectMapperMetadataFactoryInterface for StubFactory {
    fn create(&self, _: &Object, _: Option<&str>, _: &PhpArray) -> Result<Vec<Mapping>> {
        Ok(self.0.clone())
    }
}

pub fn accessor() -> PropertyAccessor {
    Arc::new(PropertyAccess::create_property_accessor())
}

/// `new ObjectMapper(new ReflectionObjectMapperMetadataFactory(), PropertyAccess::createPropertyAccessor())`.
fn mapper_with_accessor() -> Arc<ObjectMapper> {
    ObjectMapper::with_config(Config {
        metadata_factory: Some(Arc::new(ReflectionObjectMapperMetadataFactory::new())),
        property_accessor: Some(accessor()),
        ..Config::default()
    })
}

pub fn class_target(name: &str) -> Target {
    Target::Class(name.to_owned())
}

#[track_caller]
pub fn map(mapper: &dyn ObjectMapperInterface, source: &Object, target: Target) -> Object {
    mapper
        .map(source, target)
        .unwrap_or_else(|e| panic!("map {}: {} {}", source.class(), e.class_name(), e.message()))
}

#[track_caller]
pub fn expect_error<T>(result: Result<T>, class: &str, message: &str) {
    match result {
        Ok(_) => panic!("expected {class}: {message}"),
        Err(e) => {
            assert!(
                e.is_a(class),
                "{} is a {class}: {}",
                e.class_name(),
                e.message()
            );
            assert!(
                e.message().contains(message),
                "message {:?} contains {message:?}",
                e.message()
            );
        }
    }
}

const MAPPING_EXCEPTION: &str = "Symfony\\Component\\ObjectMapper\\Exception\\MappingException";
pub const MAPPING_TRANSFORM_EXCEPTION: &str =
    "Symfony\\Component\\ObjectMapper\\Exception\\MappingTransformException";
const NO_SUCH_CALLABLE_EXCEPTION: &str =
    "Symfony\\Component\\ObjectMapper\\Exception\\NoSuchCallableException";
const NO_SUCH_PROPERTY_EXCEPTION: &str =
    "Symfony\\Component\\ObjectMapper\\Exception\\NoSuchPropertyException";
const LOGIC_EXCEPTION: &str = "Symfony\\Component\\ObjectMapper\\Exception\\LogicException";
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\ObjectMapper\\Exception\\InvalidArgumentException";

pub fn s(text: &str) -> Value {
    Value::string(text)
}

pub fn obj(value: &Value) -> Object {
    value.as_object().expect("an object").clone()
}

#[track_caller]
pub fn assert_instance_of(object: &Object, class: &str) {
    assert!(
        php::instance_of(object, class),
        "{} is a {class}",
        object.class()
    );
}

#[track_caller]
pub fn assert_same(expected: &Value, actual: &Value) {
    let same = match (expected, actual) {
        (Value::Object(e), Value::Object(a)) => same_object(e, a),
        _ => {
            php2rs_compatibility_tools::value::vectors::phpunit_equals(expected, actual)
                && std::mem::discriminant(expected) == std::mem::discriminant(actual)
        }
    };
    assert!(
        same,
        "assertSame failed\nexpected: {expected:?}\n  actual: {actual:?}"
    );
}

// --- Tests ---

/// `mapProvider()`: [expected, source, target, dependencies].
fn map_provider() -> Vec<(Object, Object, Target, Option<Arc<ObjectMapper>>)> {
    let d = new_named(&fixture("D"), &[("baz", s("foo")), ("bat", s("bar"))]);
    let c = new_named(&fixture("C"), &[("foo", s("foo")), ("bar", s("bar"))]);
    let a = new(&fixture("A"), &[]);
    set(&a, "foo", "test");
    set(&a, "transform", "test");
    set(&a, "baz", "me");
    set(&a, "notinb", "test");
    set(&a, "relation", Value::Object(c));
    set(&a, "relationNotMapped", Value::Object(d.clone()));

    let b = new(&fixture("B"), &[s("test")]);
    set(&b, "transform", "TEST");
    set(&b, "baz", "me");
    set(&b, "nomap", true);
    set(&b, "concat", "testme");
    set(&b, "relation", Value::Object(d.clone()));
    set(&b, "relationNotMapped", Value::Object(d));
    let mut cases = vec![(b.clone(), a.clone(), Target::None, None)];

    let c = php::clone_object(&b).unwrap();
    set(&c, "id", 1);
    cases.push((c.clone(), a.clone(), Target::Object(c), None));

    let d = php::clone_object(&b).unwrap();
    // with propertyAccessor we call the getter
    set(&d, "concat", "shouldtestme");
    cases.push((d, a, Target::None, Some(mapper_with_accessor())));

    let class = fixture("MapExistingObject\\ExistingObjectWithSetter");
    cases.push((
        new(&class, &[s("bar")]),
        std_object(&[("name", s("bar"))]),
        Target::Object(new(&class, &[s("foo")])),
        Some(mapper_with_accessor()),
    ));

    let class = fixture("MapExistingObject\\ExistingObjectWithPublicProperty");
    cases.push((
        new(&class, &[s("bar")]),
        std_object(&[("name", s("bar"))]),
        Target::Object(new(&class, &[s("foo")])),
        Some(mapper_with_accessor()),
    ));

    cases.push((
        new_named(&fixture("MultipleTargets\\C"), &[("foo", s("bar"))]),
        new(&fixture("MultipleTargets\\A"), &[]),
        Target::None,
        None,
    ));
    cases
}

#[test]
fn testMap() {
    for (index, (expect, source, target, mapper)) in map_provider().into_iter().enumerate() {
        let mapper = mapper.unwrap_or_else(ObjectMapper::new);
        let mapped = mapper
            .map(&source, target)
            .unwrap_or_else(|e| panic!("data set #{index}: {} {}", e.class_name(), e.message()));
        if engine::isset_property(&mapped, "relation").unwrap_or(false) {
            let relation = get(&mapped, "relation");
            if relation
                .as_object()
                .is_some_and(|r| php::instance_of(r, &fixture("D")))
            {
                get_value(&relation, "baz");
            }
        }
        assert_equals(&Value::Object(expect), &Value::Object(mapped));
    }
}

#[test]
fn testHasNothingToMapTo() {
    let name = anonymous(294);
    define(UserClass::new(ClassInfo::new(&name)));
    let source = new(&name, &[]);
    expect_error(
        ObjectMapper::new().map(&source, Target::None),
        MAPPING_EXCEPTION,
        "Mapping target not found for source \"class@anonymous\".",
    );
}

#[test]
fn testHasNothingToMapToWithNamedClass() {
    let class = fixture("ClassWithoutTarget");
    expect_error(
        ObjectMapper::new().map(&new(&class, &[]), Target::None),
        MAPPING_EXCEPTION,
        &format!("Mapping target not found for source \"{class}\"."),
    );
}

#[test]
fn testTargetNotFound() {
    let class = fixture("ClassWithoutTarget");
    expect_error(
        ObjectMapper::new().map(&new(&class, &[]), class_target("InexistantClass")),
        MAPPING_EXCEPTION,
        &format!("Mapping target class \"InexistantClass\" does not exist for source \"{class}\"."),
    );
}

#[test]
fn testRecursion() {
    let ab = new(&fixture("Recursion\\AB"), &[]);
    set(&ab, "ab", Value::Object(ab.clone()));
    let mapper = ObjectMapper::new();
    let mapped = map(&*mapper, &ab, Target::None);
    assert_instance_of(&mapped, &fixture("Recursion\\Dto"));
    assert_same(&Value::Object(mapped.clone()), &get(&mapped, "dto"));
}

#[test]
fn testNestedMapCallDoesNotReconstructExistingTarget() {
    let existing_tag = new(&fixture("MapExistingObject\\Tag"), &[s("original name")]);
    assert_same(&Value::Int(1), &get(&existing_tag, "constructorCalls"));

    let transformer = fixture("MapExistingObject\\NestedExistingTagTransformer");
    let mapper = ObjectMapper::with_config(Config {
        transform_callable_locator: Some(service_locator(&[(
            &transformer,
            value(&transformer, &[Value::Object(existing_tag.clone())]),
        )])),
        ..Config::default()
    });

    let post = map(
        &*mapper,
        &new(&fixture("MapExistingObject\\PostDto"), &[]),
        class_target(&fixture("MapExistingObject\\Post")),
    );

    assert_instance_of(&post, &fixture("MapExistingObject\\Post"));
    assert_same(&Value::Object(existing_tag.clone()), &get(&post, "tag"));
    assert_same(&s("updated name"), &get(&existing_tag, "name"));
    assert_same(&Value::Int(1), &get(&existing_tag, "constructorCalls"));
}

#[test]
fn testDeeperRecursion() {
    let recursive = new(&fixture("DeeperRecursion\\Recursive"), &[]);
    set(&recursive, "name", "hi");
    let relation = new(&fixture("DeeperRecursion\\Relation"), &[]);
    set(&recursive, "relation", Value::Object(relation.clone()));
    set(&relation, "recursion", Value::Object(recursive.clone()));
    let mapper = ObjectMapper::new();
    let mapped = map(&*mapper, &recursive, Target::None);
    let mapped_relation = get(&mapped, "relation");
    assert_same(
        &get_value(&mapped_relation, "recursion"),
        &Value::Object(mapped.clone()),
    );
    assert_instance_of(&mapped, &fixture("DeeperRecursion\\RecursiveDto"));
    assert_instance_of(
        &obj(&mapped_relation),
        &fixture("DeeperRecursion\\RelationDto"),
    );
}

#[test]
fn testMapWithInitializedConstructor() {
    let a = new(&fixture("InitializedConstructor\\A"), &[]);
    let mapper = mapper_with_accessor();
    let b = map(
        &*mapper,
        &a,
        class_target(&fixture("InitializedConstructor\\B")),
    );
    assert_instance_of(&b, &fixture("InitializedConstructor\\B"));
    assert_equals(
        &get(&b, "tags"),
        &Value::Array(PhpArray::list(vec![s("foo"), s("bar")])),
    );
}

#[test]
fn testMapReliesOnConstructorsOwnInitialization() {
    let mapper = mapper_with_accessor();
    let source = std_object(&[("bar", s("bar"))]);
    let c = map(
        &*mapper,
        &source,
        class_target(&fixture("InitializedConstructor\\C")),
    );
    assert_instance_of(&c, &fixture("InitializedConstructor\\C"));
    assert_equals(&s("bar"), &get(&c, "bar"));
}

#[test]
fn testMapConstructorArgumentsDifferFromClassFields() {
    let mapper = mapper_with_accessor();
    let source = std_object(&[("bar", s("bar"))]);
    let actual = map(
        &*mapper,
        &source,
        class_target(&fixture("InitializedConstructor\\D")),
    );
    assert_instance_of(&actual, &fixture("InitializedConstructor\\D"));
    let upper = get(&actual, "barUpperCase")
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .to_lowercase();
    assert!(upper.contains("bar"), "{upper}");
}

#[test]
fn testMapToWithInstanceHook() {
    let a = new(&fixture("InstanceCallback\\A"), &[]);
    let mapper = ObjectMapper::new();
    let b = map(&*mapper, &a, class_target(&fixture("InstanceCallback\\B")));
    assert_instance_of(&b, &fixture("InstanceCallback\\B"));
    assert_same(&call(&b, "getId", &[]), &Value::Int(1));
    assert_same(&get(&b, "name"), &s("test"));
}

#[test]
fn testMapToWithInstanceHookWithArguments() {
    let a = new(&fixture("InstanceCallbackWithArguments\\A"), &[]);
    let mapper = ObjectMapper::new();
    let b = map(&*mapper, &a, Target::None);
    assert_instance_of(&b, &fixture("InstanceCallbackWithArguments\\B"));
    assert_same(&Value::Object(a), &get(&b, "transformSource"));
    assert_instance_of(
        &obj(&get(&b, "transformValue")),
        &fixture("InstanceCallbackWithArguments\\B"),
    );
}

/// `Fixtures\MapStruct\MapStructMapperMetadataFactory`: maps as the
/// `#[Map]` attributes of a mapper class say.
struct MapStructMapperMetadataFactory {
    mapper: String,
}

impl MapStructMapperMetadataFactory {
    fn new(mapper: &str) -> Self {
        assert!(
            php::is_a(
                mapper,
                php2rs_rustfony_object_mapper::object_mapper_interface::INTERFACE
            ),
            "Mapper should implement \"Symfony\\Component\\ObjectMapper\\ObjectMapperInterface\"."
        );
        Self {
            mapper: mapper.to_owned(),
        }
    }
}

impl ObjectMapperMetadataFactoryInterface for MapStructMapperMetadataFactory {
    fn create(
        &self,
        object: &Object,
        property: Option<&str>,
        _: &PhpArray,
    ) -> Result<Vec<Mapping>> {
        let source = property.map_or_else(|| object.class().to_owned(), str::to_owned);
        let attributes = match property {
            Some(_) => php::method_attributes(&self.mapper, "map"),
            None => php::class_attributes(&self.mapper),
        };
        let mut map_to = Vec::new();
        for attribute in attributes
            .iter()
            .filter(|a| a.name == fixture("MapStruct\\Map"))
        {
            let map = php2rs_rustfony_object_mapper::attribute::Map::from_attribute(attribute)?;
            if map.source.as_deref() == Some(source.as_str()) {
                map_to.push(Mapping::new(
                    map.target.as_deref(),
                    map.source.as_deref(),
                    map.if_.clone(),
                    map.transform.clone(),
                    None,
                ));
            }
        }
        // Default is to map properties to a property of the same name
        if let (true, Some(property)) = (map_to.is_empty(), property) {
            map_to.push(Mapping::new(
                Some(property),
                Some(property),
                Value::Null,
                Value::Null,
                None,
            ));
        }
        Ok(map_to)
    }
}

#[test]
fn testMapStruct() {
    let a = new(&fixture("MapStruct\\Source"), &[s("a"), s("b"), s("c")]);
    let metadata = MapStructMapperMetadataFactory::new(&fixture("MapStruct\\AToBMapper"));
    let mapper = ObjectMapper::with_config(Config {
        metadata_factory: Some(Arc::new(metadata)),
        ..Config::default()
    });
    let a_to_b_mapper = new(&fixture("MapStruct\\AToBMapper"), &[mapper_value(mapper)]);
    let b = obj(&call(&a_to_b_mapper, "map", &[Value::Object(a)]));
    assert_instance_of(&b, &fixture("MapStruct\\Target"));
    assert_same(&get(&b, "propertyD"), &s("a"));
    assert_same(&get(&b, "propertyC"), &s("c"));
}

#[test]
fn testMultipleMapProperty() {
    let profile = new_named(
        &fixture("Flatten\\UserProfile"),
        &[("firstName", s("soyuka")), ("lastName", s("arakusa"))],
    );
    let u = new_named(
        &fixture("Flatten\\User"),
        &[
            ("email", s("hello@example.com")),
            ("profile", Value::Object(profile)),
        ],
    );
    let mapper = ObjectMapper::new();
    let b = map(&*mapper, &u, Target::None);
    assert_instance_of(&b, &fixture("Flatten\\TargetUser"));
    assert_same(&get(&b, "firstName"), &s("soyuka"));
    assert_same(&get(&b, "lastName"), &s("arakusa"));
}

#[test]
fn testServiceLocator() {
    let a = new(&fixture("ServiceLocator\\A"), &[]);
    set(&a, "foo", "nok");

    let condition = fixture("ServiceLocator\\ConditionCallable");
    let transform = fixture("ServiceLocator\\TransformCallable");
    let mapper = ObjectMapper::with_config(Config {
        condition_callable_locator: Some(service_locator(&[(&condition, value(&condition, &[]))])),
        transform_callable_locator: Some(service_locator(&[(&transform, value(&transform, &[]))])),
        ..Config::default()
    });

    let b = map(&*mapper, &a, Target::None);
    assert_same(&get(&b, "bar"), &s("notmapped"));
    assert_instance_of(&b, &fixture("ServiceLocator\\B"));

    set(&a, "foo", "ok");
    let b = map(&*mapper, &a, Target::None);
    assert_instance_of(&b, &fixture("ServiceLocator\\B"));
    assert_same(&get(&b, "bar"), &s("transformedok"));
}

#[test]
fn testSourceOnly() {
    let a = std_object(&[("name", s("test"))]);
    let mapper = ObjectMapper::new();
    let mapped = map(
        &*mapper,
        &a,
        class_target(&fixture("HydrateObject\\SourceOnly")),
    );
    assert_instance_of(&mapped, &fixture("HydrateObject\\SourceOnly"));
    assert_same(&s("test"), &get(&mapped, "mappedName"));
}

#[test]
fn testSourceOnlyWithMagicMethods() {
    let mapper = ObjectMapper::new();
    let name = anonymous(486);
    let mut info = ClassInfo::new(&name);
    info.methods = vec![
        method_info(&name, "__isset", vec![parameter_info("key", None)]),
        method_info(&name, "__get", vec![parameter_info("key", Some("string"))]),
    ];
    define(
        UserClass::new(info)
            .body(
                "__isset",
                Body::rust(|_, args| {
                    Ok(Value::Bool(
                        args.first()
                            .and_then(Value::to_php_string)
                            .is_some_and(|k| k.as_bytes() == b"name"),
                    ))
                }),
            )
            .body(
                "__get",
                Body::rust(|_, args| {
                    let key = args
                        .first()
                        .and_then(Value::to_php_string)
                        .map(|k| k.to_string_lossy().into_owned());
                    match key.as_deref() {
                        Some("name") => Ok(s("test")),
                        other => Err(Thrown::new("LogicException", other.unwrap_or_default(), 0)),
                    }
                }),
            ),
    );
    let a = new(&name, &[]);

    let mapped = map(
        &*mapper,
        &a,
        class_target(&fixture("HydrateObject\\SourceOnly")),
    );
    assert_instance_of(&mapped, &fixture("HydrateObject\\SourceOnly"));
    assert_same(&s("test"), &get(&mapped, "mappedName"));
}

#[test]
fn testTransformToWrongValueType() {
    let u = std_object(&[("foo", s("bar"))]);
    let metadata = StubFactory(vec![Mapping::new(
        Some("stdClass"),
        None,
        Value::Null,
        value(&fixture("Transform\\TransformToString"), &[]),
        None,
    )]);
    let mapper = ObjectMapper::with_config(Config {
        metadata_factory: Some(Arc::new(metadata)),
        ..Config::default()
    });
    expect_error(
        mapper.map(&u, Target::None),
        MAPPING_TRANSFORM_EXCEPTION,
        "Cannot map \"stdClass\" to a non-object target of type \"string\".",
    );
}

#[test]
fn testHasInvalidTransformValue() {
    let source = new(&fixture("InvalidConfiguration"), &[s("foo"), s("bar")]);
    expect_error(
        ObjectMapper::new().map(&source, Target::None),
        NO_SUCH_CALLABLE_EXCEPTION,
        "\"wrongMethod\" is not a valid callable. If you use a class, make sure it implements \"Symfony\\Component\\ObjectMapper\\TransformCallableInterface\".",
    );
}

#[test]
fn testTransformToWrongObject() {
    let class = fixture("ClassWithoutTarget");
    let u = std_object(&[("foo", s("bar"))]);
    let metadata = StubFactory(vec![Mapping::new(
        Some(&class),
        None,
        Value::Null,
        value(&fixture("Transform\\TransformToStdClass"), &[]),
        None,
    )]);
    let mapper = ObjectMapper::with_config(Config {
        metadata_factory: Some(Arc::new(metadata)),
        ..Config::default()
    });
    expect_error(
        mapper.map(&u, Target::None),
        MAPPING_EXCEPTION,
        &format!(
            "Expected the mapped object to be an instance of \"{class}\" but got \"stdClass\"."
        ),
    );
}

#[test]
fn testMapTargetToSource() {
    let a = new(&fixture("MapTargetToSource\\A"), &[s("str")]);
    let b = map(
        &*ObjectMapper::new(),
        &a,
        class_target(&fixture("MapTargetToSource\\B")),
    );
    assert_instance_of(&b, &fixture("MapTargetToSource\\B"));
    assert_same(&s("str"), &get(&b, "target"));
}

#[test]
fn testMapTargetToSourceIsIgnoredWhenMappingFromTheSource() {
    let b = new(&fixture("MapTargetToSource\\B"), &[s("str")]);
    let c = map(
        &*ObjectMapper::new(),
        &b,
        class_target(&fixture("MapTargetToSource\\C")),
    );
    assert_instance_of(&c, &fixture("MapTargetToSource\\C"));
    assert_same(&s("str"), &get(&c, "target"));
}

#[test]
fn testExplicitSourceTakesPrecedenceOverSameNamedProperty() {
    let target = map(
        &*ObjectMapper::new(),
        &new(&fixture("ExplicitSource\\Source"), &[]),
        class_target(&fixture("ExplicitSource\\Target")),
    );
    assert_same(&s("from-reasonText"), &get(&target, "reason"));
}

#[test]
fn testExplicitSourceSupportsPropertyPath() {
    let target = map(
        &*mapper_with_accessor(),
        &new(&fixture("ExplicitSource\\NestedSource"), &[]),
        class_target(&fixture("ExplicitSource\\NestedTarget")),
    );
    assert_same(&s("from-nested-description"), &get(&target, "reason"));
}

#[test]
fn testMultipleTargetMapProperty() {
    let u = new(&fixture("MultipleTargetProperty\\A"), &[]);
    let mapper = ObjectMapper::new();
    let b = map(
        &*mapper,
        &u,
        class_target(&fixture("MultipleTargetProperty\\B")),
    );
    assert_instance_of(&b, &fixture("MultipleTargetProperty\\B"));
    assert_equals(&s("TEST"), &get(&b, "foo"));
    assert_equals(&s("testother"), &get(&b, "otherFoo"));

    let c = map(
        &*mapper,
        &u,
        class_target(&fixture("MultipleTargetProperty\\C")),
    );
    assert_instance_of(&c, &fixture("MultipleTargetProperty\\C"));
    assert_equals(&s("test"), &get(&c, "bar"));
    assert_equals(&s("donotmap"), &get(&c, "foo"));
    assert_equals(&s("testother"), &get(&c, "otherFoo"));
    assert_equals(&s("foo"), &get(&c, "doesNotExistInTargetB"));
}

#[test]
fn testMultipleSourceMapProperty() {
    let b = new(&fixture("MultipleSourceProperty\\B"), &[]);
    let c = new(&fixture("MultipleSourceProperty\\C"), &[]);
    let mapper = ObjectMapper::new();
    let class = fixture("MultipleSourceProperty\\A");

    let a1 = map(&*mapper, &b, class_target(&class));
    assert_instance_of(&a1, &class);
    assert_equals(&s("test"), &get(&a1, "something"));
    assert_equals(&s("TEST"), &get(&a1, "somethingOther"));

    let a2 = map(&*mapper, &c, class_target(&class));
    assert_instance_of(&a2, &class);
    assert_equals(&s("TEST"), &get(&a2, "something"));
    assert_equals(&s("DONOTMAP"), &get(&a2, "somethingOther"));
    assert_equals(&s("foo"), &get(&a2, "doesNotExistInSourceB"));
}

#[test]
fn testMultipleClassRuleMapProperty() {
    let a = new(&fixture("ClassRule\\A"), &[]);
    let mapper = ObjectMapper::new();
    let b = map(&*mapper, &a, class_target(&fixture("ClassRule\\B")));
    assert_instance_of(&b, &fixture("ClassRule\\B"));
    assert_equals(&s("TESTTARGETED"), &get(&b, "foo"));

    let c = map(&*mapper, &a, class_target(&fixture("ClassRule\\C")));
    assert_instance_of(&c, &fixture("ClassRule\\C"));
    assert_equals(&s("testTargeted"), &get(&c, "bar"));
    assert_equals(&s("donotmap"), &get(&c, "foo"));

    let b = new(&fixture("ClassRule\\B"), &[]);
    let c = new(&fixture("ClassRule\\C"), &[]);
    let mapper = ObjectMapper::new();

    let a1 = map(&*mapper, &b, class_target(&fixture("ClassRule\\A")));
    assert_instance_of(&a1, &fixture("ClassRule\\A"));
    assert_equals(&s("testsourced"), &get(&a1, "somethingSourced"));
    assert_equals(&s("testTargeted"), &get(&a1, "somethingTargeted"));

    let a2 = map(&*mapper, &c, class_target(&fixture("ClassRule\\A")));
    assert_instance_of(&a2, &fixture("ClassRule\\A"));
    assert_equals(&s("TESTSOURCED"), &get(&a2, "somethingSourced"));
    assert_equals(&s("testTargeted"), &get(&a2, "somethingTargeted"));
}

#[test]
fn testDefaultValueStdClass() {
    let u = std_object(&[("id", s("abc"))]);
    expect_error(
        ObjectMapper::new().map(
            &u,
            class_target(&fixture("DefaultValueStdClass\\TargetDto")),
        ),
        NO_SUCH_PROPERTY_EXCEPTION,
        "",
    );
}

#[test]
fn testDefaultValueStdClassWithPropertyInfo() {
    let u = std_object(&[("id", s("abc"))]);
    let accessor: PropertyAccessor = Arc::new(
        PropertyAccess::create_property_accessor_builder()
            .disable_exception_on_invalid_property_path()
            .get_property_accessor(),
    );
    let mapper = ObjectMapper::with_config(Config {
        metadata_factory: Some(Arc::new(ReflectionObjectMapperMetadataFactory::new())),
        property_accessor: Some(accessor),
        ..Config::default()
    });
    let b = map(
        &*mapper,
        &u,
        class_target(&fixture("DefaultValueStdClass\\TargetDto")),
    );
    assert_instance_of(&b, &fixture("DefaultValueStdClass\\TargetDto"));
    assert_same(&s("abc"), &get(&b, "id"));
    assert_same(&Value::Null, &get(&b, "optional"));
}

/// `objectMapperProvider()`.
fn object_mapper_provider() -> Vec<Arc<ObjectMapper>> {
    vec![ObjectMapper::new(), mapper_with_accessor()]
}

#[test]
fn testUpdateObjectWithConstructorPromotedProperties() {
    for mapper in object_mapper_provider() {
        let a = new(
            &fixture("PromotedConstructor\\Source"),
            &[Value::Int(1), s("foo")],
        );
        let b = new(
            &fixture("PromotedConstructor\\Target"),
            &[Value::Int(1), s("bar")],
        );
        let v = map(&*mapper, &a, Target::Object(b));
        assert_same(&get(&v, "name"), &s("foo"));
    }
}

#[test]
fn testUpdateMappedObjectWithAdditionalConstructorPromotedProperties() {
    for mapper in object_mapper_provider() {
        let a = new(
            &fixture("PromotedConstructorWithMetadata\\Source"),
            &[Value::Int(3), s("foo-will-get-updated")],
        );
        let b = new(
            &fixture("PromotedConstructorWithMetadata\\Target"),
            &[s("notOnSourceButRequired"), Value::Int(1), s("bar")],
        );
        let v = map(&*mapper, &a, Target::Object(b));
        assert_same(&get(&v, "name"), &get(&a, "name"));
        assert_same(&get(&v, "number"), &get(&a, "number"));
    }
}

#[test]
fn testMapInitializesLazyObject() {
    let lazy = new(&fixture("LazyFoo"), &[]);
    map(&*ObjectMapper::new(), &lazy, class_target("stdClass"));
    assert_same(
        &Value::Bool(true),
        &call(&lazy, "isLazyObjectInitialized", &[]),
    );
}

#[test]
fn testMapInitializesNativePhp84LazyObject() {
    let initialized = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = initialized.clone();
    let lazy_obj = php::new_lazy_proxy(
        &fixture("MyProxy"),
        Box::new(move |_| {
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
            let p = new(&fixture("MyProxy"), &[]);
            set(&p, "name", "test");
            Ok(p)
        }),
    )
    .unwrap();
    assert!(!initialized.load(std::sync::atomic::Ordering::SeqCst));
    let d = map(
        &*ObjectMapper::new(),
        &lazy_obj,
        class_target(&fixture("MyProxy")),
    );
    assert_same(&s("test"), &get(&d, "name"));
    assert!(initialized.load(std::sync::atomic::Ordering::SeqCst));
}

/// The anonymous `ObjectMapperInterface` of `testDecorateObjectMapper()`.
struct DecoratingMapper {
    mapper: Arc<dyn ObjectMapperInterface>,
}

impl DecoratingMapper {
    fn new(mapper: &Arc<ObjectMapper>) -> Arc<Self> {
        Arc::new_cyclic(|me: &std::sync::Weak<Self>| {
            let me: std::sync::Weak<dyn ObjectMapperInterface> = me.clone();
            Self {
                mapper: mapper.with_object_mapper(Arc::new(WeakMapper(me))),
            }
        })
    }
}

impl ObjectMapperInterface for DecoratingMapper {
    fn map(&self, source: &Object, target: Target) -> Result<Object> {
        let mapped = self.mapper.map(source, target)?;
        if php::instance_of(source, &fixture("C")) {
            engine::write_property(&mapped, "baz", s("got decorated"))?;
        }
        Ok(mapped)
    }
}

/// A mapper reached through a weak reference (`$this` handed to the inner
/// mapper while the decorator is built).
struct WeakMapper(std::sync::Weak<dyn ObjectMapperInterface>);

impl ObjectMapperInterface for WeakMapper {
    fn map(&self, source: &Object, target: Target) -> Result<Object> {
        self.0
            .upgrade()
            .ok_or_else(|| Error::from(Thrown::new("Error", "the mapper is gone", 0)))?
            .map(source, target)
    }
}

#[test]
fn testDecorateObjectMapper() {
    let mapper = ObjectMapper::new();
    let my_mapper = DecoratingMapper::new(&mapper);

    let d = new_named(&fixture("D"), &[("baz", s("foo")), ("bat", s("bar"))]);
    let c = new_named(&fixture("C"), &[("foo", s("foo")), ("bar", s("bar"))]);
    let my_new_d = my_mapper.map(&c, Target::None).unwrap();
    assert_same(&s("got decorated"), &get(&my_new_d, "baz"));

    let a = new(&fixture("A"), &[]);
    set(&a, "foo", "test");
    set(&a, "transform", "test");
    set(&a, "baz", "me");
    set(&a, "notinb", "test");
    set(&a, "relation", Value::Object(c));
    set(&a, "relationNotMapped", Value::Object(d));

    let b = my_mapper.map(&a, Target::None).unwrap();
    assert_same(&s("got decorated"), &get_value(&get(&b, "relation"), "baz"));
}

/// A mapper whose locator has the `MappingAwareTransformer`.
fn mapping_aware_mapper() -> Arc<ObjectMapper> {
    let transformer = fixture("MappingAware\\MappingAwareTransformer");
    ObjectMapper::with_config(Config {
        transform_callable_locator: Some(service_locator(&[(
            &transformer,
            value(&transformer, &[]),
        )])),
        ..Config::default()
    })
}

#[test]
fn testMappingAwareTransformCallable() {
    let b = map(
        &*mapping_aware_mapper(),
        &fx("MappingAware\\A", &[]),
        Target::None,
    );
    assert_instance_of(&b, &fixture("MappingAware\\B"));
    assert_property("foo->bar", &b, "bar");
    assert_property("baz->baz", &b, "baz");
}

#[test]
fn testMappingAwareTransformCallableWithTargetSideMapping() {
    let d = map(
        &*mapping_aware_mapper(),
        &fx("MappingAware\\C", &[]),
        Target::None,
    );
    assert_instance_of(&d, &fixture("MappingAware\\D"));
    assert_property("foo->foo", &d, "foo");
}

#[test]
fn testMappingAwareTransformCallableWithMetadataReadFromTarget() {
    let f = map(
        &*mapping_aware_mapper(),
        &fx("MappingAware\\E", &[]),
        to("MappingAware\\F"),
    );
    assert_property("foo->bar", &f, "bar");
    assert_property("baz->baz", &f, "baz");
}

/// `validPartialInputProvider()`.
fn valid_partial_input_provider() -> Vec<(Object, Object)> {
    let uuid = s("6a9eb6dd-c4dc-4746-bb99-f6bad716acb2");
    let partial = || new(&fixture("PartialInput\\PartialInput"), &[]);
    let final_input = || new(&fixture("PartialInput\\FinalInput"), &[]);
    let mut cases = Vec::new();

    let p = partial();
    set(&p, "uuid", uuid.clone());
    set(&p, "website", "https://updated.website.com");
    let f = final_input();
    set(&f, "uuid", get(&p, "uuid"));
    set(&f, "website", get(&p, "website"));
    cases.push((p, f));

    let p = partial();
    set(&p, "uuid", uuid.clone());
    set(&p, "website", Value::Null);
    let f = final_input();
    set(&f, "uuid", get(&p, "uuid"));
    cases.push((p, f));

    let p = partial();
    set(&p, "uuid", uuid);
    set(&p, "website", "https://updated.website.com");
    set(&p, "email", "updated@email.com");
    let f = final_input();
    set(&f, "uuid", get(&p, "uuid"));
    set(&f, "website", get(&p, "website"));
    set(&f, "email", get(&p, "email"));
    cases.push((p, f));
    cases
}

#[test]
fn testMapPartially() {
    for (actual, expected) in valid_partial_input_provider() {
        let mapped = map(&*ObjectMapper::new(), &actual, Target::None);
        assert_equals(&Value::Object(expected), &Value::Object(mapped));
    }
}

#[test]
fn testMapWithSourceTransform() {
    let source = new(&fixture("TargetTransform\\SourceEntity"), &[]);
    set(&source, "name", "test");
    let target = map(
        &*ObjectMapper::new(),
        &source,
        class_target(&fixture("TargetTransform\\TargetDto")),
    );
    assert_instance_of(&target, &fixture("TargetTransform\\TargetDto"));
    assert_same(&Value::Bool(true), &get(&target, "transformed"));
    assert_same(&s("test"), &get(&target, "name"));
}

#[test]
fn testTransformCollection() {
    let u = new(&fixture("TransformCollection\\TransformCollectionA"), &[]);
    let c = fixture("TransformCollection\\TransformCollectionC");
    set(
        &u,
        "foo",
        Value::Array(PhpArray::list([value(&c, &[s("a")]), value(&c, &[s("b")])])),
    );
    let transformed = map(
        &*ObjectMapper::new(),
        &u,
        class_target(&fixture("TransformCollection\\TransformCollectionB")),
    );
    let d = fixture("TransformCollection\\TransformCollectionD");
    assert_equals(
        &Value::Array(PhpArray::list([value(&d, &[s("a")]), value(&d, &[s("b")])])),
        &get(&transformed, "foo"),
    );
}

#[test]
fn testMapCollectionWithTargetClass() {
    let source = new(&fixture("NestedCollectionMapping\\OrderSource"), &[]);
    let item = fixture("NestedCollectionMapping\\LineItemSource");
    set(
        &source,
        "items",
        Value::Array(PhpArray::list([
            value(&item, &[s("Product A"), Value::Int(2), Value::Float(19.99)]),
            value(&item, &[s("Product B"), Value::Int(1), Value::Float(49.99)]),
        ])),
    );
    let target = map(&*ObjectMapper::new(), &source, Target::None);
    assert_instance_of(&target, &fixture("NestedCollectionMapping\\OrderTarget"));
    let Value::Array(items) = get(&target, "items") else {
        panic!("an array")
    };
    assert_eq!(2, items.len());
    let items: Vec<Object> = items.values().map(obj).collect();
    let line = fixture("NestedCollectionMapping\\LineItemTarget");
    assert_instance_of(&items[0], &line);
    assert_instance_of(&items[1], &line);
    assert_same(&s("Product A"), &get(&items[0], "productName"));
    assert_same(&Value::Int(2), &get(&items[0], "quantity"));
    assert_same(&Value::Float(19.99), &get(&items[0], "amount"));
    assert_same(&s("Product B"), &get(&items[1], "productName"));
    assert_same(&Value::Int(1), &get(&items[1], "quantity"));
    assert_same(&Value::Float(49.99), &get(&items[1], "amount"));
}

#[test]
fn testEmbedsAreLazyLoadedByDefault() {
    let source = new(&fixture("DefaultLazy\\OrderSource"), &[]);
    set(&source, "id", 123);
    let user = new(&fixture("DefaultLazy\\UserSource"), &[]);
    set(&user, "name", "Test User");
    set(&source, "user", Value::Object(user));
    let target = map(
        &*ObjectMapper::new(),
        &source,
        class_target(&fixture("DefaultLazy\\OrderTarget")),
    );
    assert_instance_of(&target, &fixture("DefaultLazy\\OrderTarget"));
    assert_same(&Value::Int(123), &get(&target, "id"));
    let user = obj(&get(&target, "user"));
    assert_instance_of(&user, &fixture("DefaultLazy\\UserTarget"));
    assert!(php::is_uninitialized_lazy_object(&user));
    assert_same(&s("Test User"), &get(&user, "name"));
    assert!(!php::is_uninitialized_lazy_object(&user));
}

#[test]
fn testSkipLazyGhostWithClassTransform() {
    let service = new(&fixture("ServiceLoadedValue\\LoadedValueService"), &[]);
    call(&service, "load", &[]);

    let metadata_factory: Arc<dyn ObjectMapperMetadataFactoryInterface> =
        Arc::new(ReflectionObjectMapperMetadataFactory::new());
    let transformer = fixture("ServiceLoadedValue\\ServiceLoadedValueTransformer");
    let mapper = ObjectMapper::with_config(Config {
        metadata_factory: Some(metadata_factory.clone()),
        transform_callable_locator: Some(service_locator(&[(
            &transformer,
            value(
                &transformer,
                &[
                    Value::Object(service.clone()),
                    factory_value(metadata_factory),
                ],
            ),
        )])),
        ..Config::default()
    });

    let value_to_map = new(&fixture("ServiceLoadedValue\\ValueToMap"), &[]);
    set(
        &value_to_map,
        "relation",
        value(
            &fixture("ServiceLoadedValue\\ValueToMapRelation"),
            &[s("test")],
        ),
    );

    let result = map(&*mapper, &value_to_map, Target::None);
    let relation = obj(&get(&result, "relation"));
    assert!(!php::is_uninitialized_lazy_object(&relation));
    assert_same(
        &Value::Object(relation.clone()),
        &call(&service, "get", &[]),
    );
    assert_same(&get(&relation, "name"), &s("loaded"));
}

#[test]
fn testMapEmbeddedProperties() {
    let dto = new_named(
        &fixture("EmbeddedMapping\\UserDto"),
        &[
            ("userAddressZipcode", s("12345")),
            ("userAddressCity", s("Test City")),
            ("name", s("John Doe")),
        ],
    );
    let user = map(
        &*mapper_with_accessor(),
        &dto,
        class_target(&fixture("EmbeddedMapping\\User")),
    );
    assert_instance_of(&user, &fixture("EmbeddedMapping\\User"));
    assert_same(&s("John Doe"), &get(&user, "name"));
    let address = obj(&get(&user, "address"));
    assert_instance_of(&address, &fixture("EmbeddedMapping\\Address"));
    assert_same(&s("12345"), &get(&address, "zipcode"));
    assert_same(&s("Test City"), &get(&address, "city"));
}

#[test]
fn testConditionalMapSource() {
    let dto = new_named(
        &fixture("ConditionalSourceMap\\UserDto"),
        &[
            ("userAddressZipcode", s("12345")),
            ("userAddressCity", s("Test City")),
            ("name", s("John Doe")),
        ],
    );
    let mapper = mapper_with_accessor();
    let mapped_user = map(
        &*mapper,
        &dto,
        class_target(&fixture("ConditionalSourceMap\\User")),
    );
    let reverse = map(&*mapper, &mapped_user, Target::Object(dto));

    assert_instance_of(&mapped_user, &fixture("ConditionalSourceMap\\User"));
    assert_same(&s("John Doe"), &get(&mapped_user, "name"));

    let address = obj(&get(&mapped_user, "address"));
    assert_instance_of(&address, &fixture("ConditionalSourceMap\\Address"));
    assert_same(&s("12345"), &get(&address, "zipcode"));
    assert_same(&s("Test City"), &get(&address, "city"));

    assert_instance_of(&reverse, &fixture("ConditionalSourceMap\\UserDto"));
    assert_same(&s("John Doe"), &get(&reverse, "name"));
    assert_same(&s("12345"), &get(&reverse, "userAddressZipcode"));
    assert_same(&s("Test City"), &get(&reverse, "userAddressCity"));
}

#[test]
fn testBugReportLazyLoadingPromotedReadonlyProperty() {
    let b = new_named(
        &fixture("ReadOnlyPromotedProperty\\ReadOnlyPromotedPropertyB"),
        &[("var2", s("bar"))],
    );
    let source = new_named(
        &fixture("ReadOnlyPromotedProperty\\ReadOnlyPromotedPropertyA"),
        &[("b", Value::Object(b)), ("var1", s("foo"))],
    );
    let out = map(&*ObjectMapper::new(), &source, Target::None);
    assert_instance_of(
        &out,
        &fixture("ReadOnlyPromotedProperty\\ReadOnlyPromotedPropertyAMapped"),
    );
    let out_b = obj(&get(&out, "b"));
    assert_instance_of(
        &out_b,
        &fixture("ReadOnlyPromotedProperty\\ReadOnlyPromotedPropertyBMapped"),
    );
    assert_same(&s("foo"), &get(&out, "var1"));
    assert_same(&s("bar"), &get(&out_b, "var2"));
}

/// `new ObjectMapper(new ReverseClassObjectMapperMetadataFactory(new ReflectionObjectMapperMetadataFactory(), $classMap), $accessor)`.
fn class_map_mapper(
    class_map: &[(&str, &[&str])],
    accessor: Option<PropertyAccessor>,
) -> Arc<ObjectMapper> {
    let class_map = class_map
        .iter()
        .map(|(source, targets)| {
            (
                fixture(source),
                targets.iter().map(|t| fixture(t)).collect(),
            )
        })
        .collect();
    ObjectMapper::with_config(Config {
        metadata_factory: Some(Arc::new(ReverseClassObjectMapperMetadataFactory::new(
            Arc::new(ReflectionObjectMapperMetadataFactory::new()),
            class_map,
        ))),
        property_accessor: accessor,
        ..Config::default()
    })
}

#[test]
fn testClassMap() {
    let mapper = class_map_mapper(
        &[
            ("ClassMap\\Quote", &["ClassMap\\QuoteRequestView"]),
            ("ClassMap\\Cost", &["ClassMap\\CostRequestView"]),
        ],
        None,
    );
    let quote = new(
        &fixture("ClassMap\\Quote"),
        &[
            s("foo"),
            value(
                &fixture("ClassMap\\Cost"),
                &[Value::Int(10), Value::Int(20)],
            ),
        ],
    );
    let view = map(&*mapper, &quote, Target::None);
    assert_instance_of(&view, &fixture("ClassMap\\QuoteRequestView"));
    let cost = obj(&get(&view, "cost"));
    assert_instance_of(&cost, &fixture("ClassMap\\CostRequestView"));
    assert_equals(&Value::Int(10), &get(&cost, "amount"));
    assert_equals(&Value::Int(20), &get(&cost, "tax"));
}

fn cost() -> Object {
    new(
        &fixture("ClassMap\\Cost"),
        &[Value::Int(10), Value::Int(20), s("bar")],
    )
}

#[test]
fn testClassMapWithSourceAttribute() {
    let mapper = class_map_mapper(
        &[("ClassMap\\Cost", &["ClassMap\\CostRequestWithSourceView"])],
        None,
    );
    let view = map(&*mapper, &cost(), Target::None);
    assert_instance_of(&view, &fixture("ClassMap\\CostRequestWithSourceView"));
    assert_equals(&s("bar"), &get(&view, "foo"));
}

#[test]
fn testClassMapWithSourceAttributeOnPrivateParentProperty() {
    let mapper = class_map_mapper(
        &[("ClassMap\\Cost", &["ClassMap\\PrivateMappedChildView"])],
        Some(accessor()),
    );
    let view = map(&*mapper, &cost(), Target::None);
    // The "#[Map(source: 'bar')]" attribute sits on a private property
    // inherited from the parent class and must still be discovered.
    assert_instance_of(&view, &fixture("ClassMap\\PrivateMappedChildView"));
    assert_same(&s("bar"), &call(&view, "getFoo", &[]));
}

#[test]
fn testClassMapWithSourceAttributeDoesNotBreakAutoMapping() {
    let mapper = class_map_mapper(
        &[(
            "ClassMap\\Cost",
            &["ClassMap\\CostRequestWithSourceAndAutoMappedView"],
        )],
        None,
    );
    let view = map(&*mapper, &cost(), Target::None);
    assert_instance_of(
        &view,
        &fixture("ClassMap\\CostRequestWithSourceAndAutoMappedView"),
    );
    assert_equals(&s("bar"), &get(&view, "foo"));
    assert_equals(&Value::Int(10), &get(&view, "amount"));
    assert_equals(&Value::Int(20), &get(&view, "tax"));
}

/// `provideAccessor()`.
fn provide_accessor() -> Vec<(&'static str, Option<PropertyAccessor>)> {
    vec![
        ("with property accessor", Some(accessor())),
        ("without property accessor", None),
    ]
}

fn reflection_mapper(accessor: Option<PropertyAccessor>) -> Arc<ObjectMapper> {
    ObjectMapper::with_config(Config {
        metadata_factory: Some(Arc::new(ReflectionObjectMapperMetadataFactory::new())),
        property_accessor: accessor,
        ..Config::default()
    })
}

#[test]
fn testClassMapIgnoresUnreadableSourcePropertyAbsentFromTarget() {
    for (_, accessor) in provide_accessor() {
        let mapper = class_map_mapper(
            &[(
                "ClassMap\\RichDomainUser",
                &["ClassMap\\RichDomainUserView"],
            )],
            accessor,
        );
        let view = map(
            &*mapper,
            &new(&fixture("ClassMap\\RichDomainUser"), &[]),
            Target::None,
        );
        assert_instance_of(&view, &fixture("ClassMap\\RichDomainUserView"));
        assert_same(&Value::Int(1), &get(&view, "id"));
        assert_same(&s("john"), &get(&view, "username"));
    }
}

#[test]
fn testNonPublicSourcePropertyWithoutMagicGetIsIgnored() {
    for (_, accessor) in provide_accessor() {
        let view = map(
            &*reflection_mapper(accessor),
            &new(&fixture("Unreadable\\Order"), &[]),
            Target::None,
        );
        assert_instance_of(&view, &fixture("Unreadable\\OrderView"));
        assert_same(&s("o1"), &get(&view, "ref"));
        assert_same(&Value::Null, &get(&view, "auditTrail"));
    }
}

#[test]
fn testNonPublicSourcePropertyExposedByMagicGetIsMapped() {
    for (_, accessor) in provide_accessor() {
        let view = map(
            &*reflection_mapper(accessor),
            &new(&fixture("MagicGet\\MagicGetUser"), &[]),
            Target::None,
        );
        assert_instance_of(&view, &fixture("MagicGet\\MagicGetUserView"));
        assert_same(&Value::Int(1), &get(&view, "id"));
        assert_same(&s("magic-value"), &get(&view, "name"));
    }
}

#[test]
fn testUninitializedSourcePropertyAbsentFromTargetIsIgnored() {
    for (_, accessor) in provide_accessor() {
        let view = map(
            &*reflection_mapper(accessor),
            &new(&fixture("Uninitialized\\Draft"), &[]),
            Target::None,
        );
        assert_instance_of(&view, &fixture("Uninitialized\\DraftView"));
        assert_same(&s("hello"), &get(&view, "title"));
    }
}

#[test]
fn testUninitializedSourcePropertyFallsBackToConstructorDefault() {
    for (_, accessor) in provide_accessor() {
        let view = map(
            &*reflection_mapper(accessor),
            &new(&fixture("Uninitialized\\Post"), &[]),
            Target::None,
        );
        assert_instance_of(&view, &fixture("Uninitialized\\PostView"));
        assert_same(&s("hello"), &get(&view, "title"));
        assert_same(&s("none"), &get(&view, "summary"));
    }
}

const SHARED: &[(&str, &[&str])] = &[(
    "ClassMap\\SharedSource",
    &[
        "ClassMap\\SharedTargetWithTransform",
        "ClassMap\\SharedTargetWithoutTransform",
    ],
)];

#[test]
fn testClassMapWithMultipleTargetsSharingOneSourceAppliesEachTargetsTransform() {
    let mapper = class_map_mapper(SHARED, None);
    let shared = || new(&fixture("ClassMap\\SharedSource"), &[]);

    let with = map(
        &*mapper,
        &shared(),
        class_target(&fixture("ClassMap\\SharedTargetWithTransform")),
    );
    assert_instance_of(&with, &fixture("ClassMap\\SharedTargetWithTransform"));
    assert_same(&Value::Int(42), &get(&with, "value"));

    let without = map(
        &*mapper,
        &shared(),
        class_target(&fixture("ClassMap\\SharedTargetWithoutTransform")),
    );
    assert_instance_of(&without, &fixture("ClassMap\\SharedTargetWithoutTransform"));
    assert_same(&Value::Int(21), &get(&without, "value"));
}

fn payment(class: &str, cents: i64) -> Object {
    new(
        &fixture(class),
        &[value(&fixture("ClassMap\\Amount"), &[Value::Int(cents)])],
    )
}

#[test]
fn testClassMapKeepsClassLevelTransformDeclaredOnTarget() {
    let mapper = class_map_mapper(&[("ClassMap\\Payment", &["ClassMap\\PaymentView"])], None);

    let view = map(&*mapper, &payment("ClassMap\\Payment", 4200), Target::None);
    assert_instance_of(&view, &fixture("ClassMap\\PaymentView"));
    assert_same(&Value::Int(4200), &get(&view, "amountCents"));

    let view = map(
        &*mapper,
        &payment("ClassMap\\Payment", 100),
        class_target(&fixture("ClassMap\\PaymentView")),
    );
    assert_instance_of(&view, &fixture("ClassMap\\PaymentView"));
    assert_same(&Value::Int(100), &get(&view, "amountCents"));
}

#[test]
fn testClassMapKeepsClassLevelTransformDeclaredForAParentSourceClass() {
    let mapper = class_map_mapper(
        &[("ClassMap\\RefundPayment", &["ClassMap\\BasePaymentView"])],
        None,
    );
    let view = map(
        &*mapper,
        &payment("ClassMap\\RefundPayment", 500),
        Target::None,
    );
    assert_instance_of(&view, &fixture("ClassMap\\BasePaymentView"));
    assert_same(&Value::Int(500), &get(&view, "amountCents"));
}

#[test]
fn testClassMapKeepsEveryConditionalClassLevelMapDeclaredOnTarget() {
    let mapper = class_map_mapper(&[("ClassMap\\Invoice", &["ClassMap\\InvoiceView"])], None);

    let view = map(
        &*mapper,
        &new(&fixture("ClassMap\\Invoice"), &[Value::Int(100), s("EUR")]),
        Target::None,
    );
    assert_instance_of(&view, &fixture("ClassMap\\InvoiceView"));
    assert_same(&s("100 EUR"), &get(&view, "label"));

    let view = map(
        &*mapper,
        &new(&fixture("ClassMap\\Invoice"), &[Value::Int(50), s("USD")]),
        Target::None,
    );
    assert_instance_of(&view, &fixture("ClassMap\\InvoiceView"));
    assert_same(&s("50 USD"), &get(&view, "label"));
}

#[test]
fn testClassMapWithMultipleTargetsSharingOneSourceRequiresAnExplicitTarget() {
    let mapper = class_map_mapper(SHARED, None);
    expect_error(
        mapper.map(&new(&fixture("ClassMap\\SharedSource"), &[]), Target::None),
        MAPPING_EXCEPTION,
        &format!(
            "Ambiguous mapping for \"{}\".",
            fixture("ClassMap\\SharedSource")
        ),
    );
}

#[test]
fn testClassMapEntryDuplicatingSourceTargetAttributeDoesNotRaiseAmbiguity() {
    let mapper = class_map_mapper(
        &[("ClassMap\\PreMappedSource", &["ClassMap\\PreMappedTarget"])],
        None,
    );
    let result = map(
        &*mapper,
        &new(&fixture("ClassMap\\PreMappedSource"), &[]),
        Target::None,
    );
    assert_instance_of(&result, &fixture("ClassMap\\PreMappedTarget"));
    assert_same(&Value::Int(1), &get(&result, "value"));
}

#[test]
fn testClassMapFilterAcceptsSubclassTarget() {
    let mapper = class_map_mapper(
        &[(
            "ClassMap\\SharedSource",
            &["ClassMap\\ExtensibleTargetParent"],
        )],
        None,
    );
    let result = map(
        &*mapper,
        &new(&fixture("ClassMap\\SharedSource"), &[]),
        class_target(&fixture("ClassMap\\ExtensibleTargetChild")),
    );
    assert_instance_of(&result, &fixture("ClassMap\\ExtensibleTargetChild"));
    assert_same(&Value::Int(42), &get(&result, "value"));
}

#[test]
fn testNestedAutoMapPicksMatchingTargetFromMultiTargetClassMap() {
    let mapper = class_map_mapper(
        &[(
            "ClassMap\\AutoNestedInnerSource",
            &[
                "ClassMap\\AutoNestedFlatTarget",
                "ClassMap\\AutoNestedOtherTarget",
            ],
        )],
        None,
    );
    let result = map(
        &*mapper,
        &new(&fixture("ClassMap\\AutoNestedOuterSource"), &[]),
        class_target(&fixture("ClassMap\\AutoNestedFlatTarget")),
    );
    assert_instance_of(&result, &fixture("ClassMap\\AutoNestedFlatTarget"));
    assert_same(&s("from outer"), &get(&result, "outer"));
    assert_same(&s("from inner"), &get(&result, "inner"));
}

/// `provideTalkMappers()`.
fn provide_talk_mappers() -> Vec<(&'static str, Arc<ObjectMapper>)> {
    vec![
        ("metadata read from the target", ObjectMapper::new()),
        (
            "class map",
            class_map_mapper(&[("ClassMap\\Talk", &["ClassMap\\TalkView"])], None),
        ),
    ]
}

fn alice_and_bob() -> PhpArray {
    PhpArray::list([s("Alice"), s("Bob")])
}

#[test]
fn testTargetPropertyMapWithoutSourceAppliesItsTransform() {
    for (_, mapper) in provide_talk_mappers() {
        let speakers = Value::new_object(
            php2rs_compatibility_tools::value::object::ArrayIterator::new(alice_and_bob()),
        );
        let talk = new(
            &fixture("ClassMap\\Talk"),
            &[s("Symfony"), speakers, s("draft")],
        );
        let view = map(
            &*mapper,
            &talk,
            class_target(&fixture("ClassMap\\TalkView")),
        );
        assert_same(&s("Symfony"), &get(&view, "title"));
        assert_equals(&Value::Array(alice_and_bob()), &get(&view, "speakers"));
    }
}

#[test]
fn testTargetPropertyMapWithoutSourceAppliesItsCondition() {
    for (_, mapper) in provide_talk_mappers() {
        let talk = new(
            &fixture("ClassMap\\Talk"),
            &[s("Symfony"), Value::Array(alice_and_bob()), s("draft")],
        );
        let view = map(
            &*mapper,
            &talk,
            class_target(&fixture("ClassMap\\TalkView")),
        );
        assert_equals(&Value::Array(alice_and_bob()), &get(&view, "speakers"));
        assert_same(&Value::Null, &get(&view, "notes"));
    }
}

/// Defines an anonymous class of the test file at `line` with public
/// properties (name, type, default).
fn anonymous_with_properties(line: u32, properties: &[(&str, &str, Option<Value>)]) -> String {
    let name = anonymous(line);
    let mut info = ClassInfo::new(&name);
    info.properties = properties
        .iter()
        .map(|(p, ty, default)| {
            property_info(&name, p, Visibility::Public, Some(ty), default.clone())
        })
        .collect();
    define(UserClass::new(info));
    name
}

#[test]
fn testMissingSourcePropertiesAreIgnored() {
    let mapper = ObjectMapper::new();
    let source = new(
        &anonymous_with_properties(1242, &[("name", "string", Some(s("test")))]),
        &[],
    );
    let target_class = anonymous_with_properties(
        1245,
        &[
            ("name", "string", None),
            ("withDefault", "bool", Some(Value::Bool(true))),
            ("withoutDefault", "string", None),
        ],
    );
    let target = map(&*mapper, &source, Target::Object(new(&target_class, &[])));

    assert_same(&s("test"), &get(&target, "name"));
    assert_same(&Value::Bool(true), &get(&target, "withDefault"));
    assert!(
        !php::is_initialized(&target, "withoutDefault"),
        "Property without default value should remain uninitialized"
    );
}

#[test]
fn testMultipleTargetsWithoutConditionThrowsExceptionWhenNoTargetProvided() {
    let source = new(&fixture("MultipleTargetProperty\\A"), &[]);
    expect_error(
        ObjectMapper::new().map(&source, Target::None),
        MAPPING_EXCEPTION,
        "Ambiguous mapping",
    );
}

#[test]
fn testExplicitTargetIsNotMappedWithTheTransformOfAnotherTarget() {
    let target = map(
        &*ObjectMapper::new(),
        &new(&fixture("MultipleTargetsWithTransform\\Source"), &[]),
        class_target(&fixture("MultipleTargetsWithTransform\\PlainTarget")),
    );
    assert_instance_of(
        &target,
        &fixture("MultipleTargetsWithTransform\\PlainTarget"),
    );
    assert_same(&s("test"), &get(&target, "name"));
    assert_same(&s("constructed"), &get(&target, "label"));
}

#[test]
fn testExplicitTargetIsMappedWithTheTransformOfOneOfItsSubclasses() {
    let target = map(
        &*ObjectMapper::new(),
        &new(&fixture("SubclassTargetWithTransform\\Source"), &[]),
        class_target(&fixture("SubclassTargetWithTransform\\ParentTarget")),
    );
    assert_instance_of(
        &target,
        &fixture("SubclassTargetWithTransform\\ChildTarget"),
    );
    assert_same(&s("test"), &get(&target, "name"));
}

#[test]
fn testNestedPropertyWithSeveralMapTargetsIsResolvedByItsDeclaredType() {
    let target = map(
        &*ObjectMapper::new(),
        &new(&fixture("NestedMultiTarget\\OuterSource"), &[]),
        class_target(&fixture("NestedMultiTarget\\OuterTarget")),
    );
    let inner = obj(&get(&target, "inner"));
    assert_instance_of(&inner, &fixture("NestedMultiTarget\\InnerTargetA"));
    assert_same(&s("inner-value"), &get(&inner, "value"));
}

#[test]
fn testNestedRenamedPropertyWithSeveralMapTargetsIsResolvedByItsDeclaredType() {
    let target = map(
        &*ObjectMapper::new(),
        &new(
            &fixture("NestedMultiTarget\\OuterSourceWithRenamedProperty"),
            &[],
        ),
        Target::None,
    );
    assert_instance_of(
        &target,
        &fixture("NestedMultiTarget\\OuterTargetWithRenamedProperty"),
    );
    let nested = obj(&get(&target, "nested"));
    assert_instance_of(&nested, &fixture("NestedMultiTarget\\InnerTargetA"));
    assert_same(&s("inner-value"), &get(&nested, "value"));
}

#[test]
fn testNestedPropertyWithSeveralMapTargetsThrowsWhenUntyped() {
    expect_error(
        ObjectMapper::new().map(
            &new(&fixture("NestedMultiTarget\\OuterSource"), &[]),
            class_target(&fixture(
                "NestedMultiTarget\\OuterTargetWithUntypedProperty",
            )),
        ),
        MAPPING_EXCEPTION,
        "Ambiguous mapping",
    );
}

#[test]
fn testNestedPropertyWithSeveralMapTargetsThrowsWhenTypedWithAnInterfaceBothTargetsImplement() {
    expect_error(
        ObjectMapper::new().map(
            &new(&fixture("NestedMultiTarget\\OuterSource"), &[]),
            class_target(&fixture(
                "NestedMultiTarget\\OuterTargetWithInterfaceProperty",
            )),
        ),
        MAPPING_EXCEPTION,
        "Ambiguous mapping",
    );
}

#[test]
fn testNestedPropertyWithSeveralMapTargetsIsLeftAloneWhenNoneMatchesItsDeclaredType() {
    let source = new(&fixture("NestedMultiTarget\\OuterSource"), &[]);
    let target = map(
        &*ObjectMapper::new(),
        &source,
        class_target(&fixture(
            "NestedMultiTarget\\OuterTargetWithInnerSourceProperty",
        )),
    );
    assert_same(&get(&source, "inner"), &get(&target, "inner"));
}

#[test]
fn testNestedPropertyWithASingleMapTargetIsLeftAloneWhenItDoesNotMatchItsDeclaredType() {
    let source = new(&fixture("NestedValueOfPropertyType\\OuterSource"), &[]);
    let target = map(
        &*ObjectMapper::new(),
        &source,
        class_target(&fixture("NestedValueOfPropertyType\\OuterTarget")),
    );
    assert_same(&get(&source, "inner"), &get(&target, "inner"));
}

#[test]
fn testNestedPropertyWithAClassTransformIsMappedWhenOnlyTheTransformMatchesItsDeclaredType() {
    let target = map(
        &*ObjectMapper::new(),
        &new(&fixture("NestedClassTransform\\KennelSource"), &[]),
        class_target(&fixture("NestedClassTransform\\KennelTarget")),
    );
    let pet = obj(&get(&target, "pet"));
    assert_instance_of(&pet, &fixture("NestedClassTransform\\Dog"));
    assert_same(&s("rex"), &get(&pet, "name"));
}

fn email_of(source: &str) -> Value {
    let target = map(
        &*ObjectMapper::new(),
        &new(&fixture(source), &[]),
        Target::None,
    );
    get(&target, "email")
}

/// `Fixtures\\ConstructorParameterType\\$name`.
fn parameter_type(name: &str) -> String {
    format!("ConstructorParameterType\\{name}")
}

/// `provideSourcesOfANestedConstructorArgumentTypedWithItsOwnClass()`.
#[rstest]
#[case::declared_property("ShipmentInput", "Shipment", None)]
#[case::declared_property_with_a_property_accessor("ShipmentInput", "Shipment", Some(accessor()))]
#[case::explicit_mapping("ShipmentRenamedInput", "Shipment", None)]
#[case::metadata_read_from_the_target("ShipmentPlainInput", "Shipment", None)]
#[case::untyped_property("ShipmentInput", "ShipmentWithUntypedAddress", None)]
fn testNestedConstructorArgumentIsLeftAloneWhenItsParameterIsTypedWithItsOwnClass(
    #[case] source: &str,
    #[case] target: &str,
    #[case] accessor: Option<PropertyAccessor>,
) {
    let source = fx(&parameter_type(source), &[]);
    let target = to(&parameter_type(target));
    let shipment = map(&*reflection_mapper(accessor), &source, target);
    assert_property("PARIS", &child(&shipment, "address"), "city");
}

#[test]
fn testNestedConstructorArgumentWithoutASameNamePropertyIsLeftAloneWhenItsParameterIsTypedWithItsOwnClass()
 {
    let source = fx(&parameter_type("DeliveryInput"), &[]);
    let delivery = map(&*ObjectMapper::new(), &source, Target::None);
    assert_property("PARIS", &child(&delivery, "destination"), "city");
}

#[test]
fn testNestedConstructorArgumentIsOnlyMappedToATargetThatFitsBothItsParameterAndItsProperty() {
    let source = fx(&parameter_type("PinInput"), &[]);
    let pin = map(&*ObjectMapper::new(), &source, Target::None);
    assert_instance_of(
        &child(&pin, "coordinates"),
        &fixture(&parameter_type("CoordinatesInput")),
    );
}

#[test]
fn testNestedConstructorArgumentReadFromAGetterIsMappedToItsParameterType() {
    let source = fx(&parameter_type("ParcelInput"), &[]);
    let parcel = map(&*mapper_with_accessor(), &source, Target::None);

    let address = child(&parcel, "address");
    assert_instance_of(&address, &fixture(&parameter_type("Address")));
    assert_property("Paris", &address, "city");
}

/// `new #[Map(target: $target)] class { public function getAddress():
/// $returned { return new $returned(); } }` at `line`.
fn source_with_address_getter(line: u32, target: &str, returned: &str) -> Object {
    let (target, returned) = (fixture(target), fixture(returned));
    let name = anonymous(line);
    let mut info = ClassInfo::new(&name);
    let mut getter = method_info(&name, "getAddress", vec![]);
    getter.return_type = Some(ReflectionType::Named(returned.clone()));
    info.methods = vec![getter];
    let arguments = [(Key::from("target"), Value::from(target))];
    define(
        UserClass::new(info)
            .attributes(Attributes {
                class: vec![Attribute::new(map::CLASS, arguments.into_iter().collect())],
                ..Attributes::default()
            })
            .body(
                "getAddress",
                Body::rust(move |_, _| Ok(value(&returned, &[]))),
            ),
    );
    new(&name, &[])
}

/// `provideGetterSourcesOfANestedConstructorArgumentThatFitsItsDeclaredTypes()`.
#[rstest]
#[case::untyped_one_target(
    fx(&parameter_type("ParcelInput"), &[]),
    "ConstructorParameterType\\UntypedParcel",
    "ConstructorParameterType\\AddressInput"
)]
#[case::untyped_two_targets(
    source_with_address_getter(
        2346,
        "ConstructorParameterType\\UntypedParcel",
        "NestedMultiTarget\\InnerSource"
    ),
    "ConstructorParameterType\\UntypedParcel",
    "NestedMultiTarget\\InnerSource"
)]
#[case::interface_implemented_by_the_value(
    source_with_address_getter(
        2352,
        "ConstructorParameterType\\LocatableParcel",
        "ConstructorParameterType\\CoordinatesInput"
    ),
    "ConstructorParameterType\\LocatableParcel",
    "ConstructorParameterType\\CoordinatesInput"
)]
fn testNestedConstructorArgumentReadFromAGetterIsPassedAsIsWhenItFitsItsDeclaredTypes(
    #[case] source: Object,
    #[case] target: &str,
    #[case] expected: &str,
) {
    let target = map(&*mapper_with_accessor(), &source, to(target));
    assert_instance_of(&child(&target, "address"), &fixture(expected));
}

#[test]
fn testNestedConstructorArgumentReadFromAGetterIgnoresTheTransformOfAPropertyOfAnotherType() {
    let source = fx(&parameter_type("ParcelInput"), &[]);
    let target = to(&parameter_type("ShipmentWithAddressTransform"));
    let shipment = map(&*mapper_with_accessor(), &source, target);
    assert_property("PARIS", &child(&shipment, "address"), "city");
}

#[test]
fn testExplicitMappingTakesPriorityOverImplicitSameNameProperty() {
    assert_same(
        &s("from-customerEmail"),
        &email_of("ExplicitTargetPriority\\Source"),
    );
}

#[test]
fn testExplicitMappingTakesPriorityRegardlessOfDeclarationOrder() {
    assert_same(
        &s("from-customerEmail"),
        &email_of("ExplicitTargetPriority\\ReversedSource"),
    );
}

#[test]
fn testSkippedConditionalMappingKeepsImplicitValue() {
    assert_same(
        &s("from-email"),
        &email_of("ExplicitTargetPriority\\ConditionalSource"),
    );
}

#[test]
fn testExplicitMappingTakesPriorityOverInheritedImplicitProperty() {
    assert_same(
        &s("from-customerEmail"),
        &email_of("ExplicitTargetPriority\\ChildSource"),
    );
}

#[test]
fn testConditionalMappingAppliedToConstructorArguments() {
    let mapper = ObjectMapper::new();
    let class = fixture("ConditionalConstructorArgument\\InputSource");

    let target_with_null = map(&*mapper, &new(&class, &[]), Target::None);
    assert!(!php::is_initialized(&target_with_null, "name"));

    let source_with_value = new(&class, &[]);
    set(&source_with_value, "name", "test");
    let target_with_value = map(&*mapper, &source_with_value, Target::None);
    assert_same(&s("test"), &get(&target_with_value, "name"));
}

#[test]
fn testNestedBankDataMapping() {
    let bank_dto = new(&fixture("NestedMapping\\NestedBankDto"), &[]);
    set(&bank_dto, "bic", "BIC123");
    set(&bank_dto, "code", "BANK001");
    set(&bank_dto, "name", "Test Bank");

    let bank_data_dto = new(&fixture("NestedMapping\\NestedBankDataDto"), &[]);
    set(&bank_data_dto, "iban", "IBAN12345");
    set(&bank_data_dto, "bank", Value::Object(bank_dto));

    let resource = map(
        &*ObjectMapper::new(),
        &bank_data_dto,
        class_target(&fixture("NestedMapping\\NestedBankDataResource")),
    );
    assert_instance_of(&resource, &fixture("NestedMapping\\NestedBankDataResource"));
    assert_same(&s("IBAN12345"), &get(&resource, "iban"));
    assert_same(&s("BIC123"), &get(&resource, "bic"));
    assert_same(&s("BANK001"), &get(&resource, "bankCode"));
    assert_same(&s("Test Bank"), &get(&resource, "bankName"));
}

#[test]
fn testNestedMergeWithCyclicSource() {
    let source = new(&fixture("NestedMergeRecursion\\Source"), &[]);
    set(&source, "name", "root");
    set(&source, "child", Value::Object(source.clone()));
    let mapped = map(&*ObjectMapper::new(), &source, Target::None);
    assert_instance_of(&mapped, &fixture("NestedMergeRecursion\\Target"));
    assert_same(&s("root"), &get(&mapped, "name"));
}

fn parent_target() -> Object {
    map(
        &*ObjectMapper::new(),
        &new(
            &fixture("NestedMappingWithClassTransformer\\ParentSource"),
            &[],
        ),
        Target::None,
    )
}

#[test]
fn testNestedMappingWithClassTransform() {
    let target = parent_target();
    assert_instance_of(
        &target,
        &fixture("NestedMappingWithClassTransformer\\ParentTarget"),
    );
    assert_same(&Value::Bool(true), &get(&target, "transformed"));
    let child = obj(&get(&target, "childWithClassTransformer"));
    assert_instance_of(
        &child,
        &fixture("NestedMappingWithClassTransformer\\ChildWithClassTransformTarget"),
    );
    assert_same(&s("ChildWithClassTransformSource"), &get(&child, "name"));
    assert_same(&Value::Bool(true), &get(&child, "classTransformed"));
}

#[test]
fn testNestedMappingWithPropertyTransform() {
    let target = parent_target();
    let child = obj(&get(&target, "childWithoutClassTransformer"));
    assert_instance_of(
        &child,
        &fixture("NestedMappingWithClassTransformer\\ChildWithoutClassTransformerTarget"),
    );
    assert_same(&s("child"), &get(&child, "name"));
    assert_same(&Value::Bool(true), &get(&child, "propertyTransformed"));
}

#[test]
fn testNestedMappingWithBothPropertyAndClassTransforms() {
    let target = parent_target();
    let child = obj(&get(&target, "childWithBothTransformers"));
    assert_instance_of(
        &child,
        &fixture("NestedMappingWithClassTransformer\\ChildWithClassTransformTarget"),
    );
    assert_same(&s("both"), &get(&child, "name"));
    assert_same(&Value::Bool(true), &get(&child, "classTransformed"));
}

#[test]
fn testIsNotNullConditionSkipsNullProperties() {
    let source = new_named(
        &fixture("IsNotNullCondition\\IsNotNullSource"),
        &[("name", s("Alice"))],
    );
    let target = map(&*ObjectMapper::new(), &source, Target::None);
    assert_instance_of(&target, &fixture("IsNotNullCondition\\IsNotNullTarget"));
    assert_same(&s("Alice"), &get(&target, "name"));
    assert_same(&Value::Null, &get(&target, "age"));
}

#[test]
fn testIsNotNullConditionPreservesExistingTargetValues() {
    let source = new_named(
        &fixture("IsNotNullCondition\\IsNotNullSource"),
        &[("name", s("Bob"))],
    );
    let target = new(&fixture("IsNotNullCondition\\IsNotNullTarget"), &[]);
    set(&target, "age", 30);
    let mapped = map(&*ObjectMapper::new(), &source, Target::Object(target));
    assert_same(&s("Bob"), &get(&mapped, "name"));
    assert_same(&Value::Int(30), &get(&mapped, "age"));
}

#[test]
fn testIsNotNullConditionMapsAllNonNullValues() {
    let source = new_named(
        &fixture("IsNotNullCondition\\IsNotNullSource"),
        &[("name", s("Charlie")), ("age", Value::Int(25))],
    );
    let target = map(&*ObjectMapper::new(), &source, Target::None);
    assert_same(&s("Charlie"), &get(&target, "name"));
    assert_same(&Value::Int(25), &get(&target, "age"));
}

fn target_mapping() -> Object {
    new(&fixture("IsNotNullCondition\\IsNotNullTargetMapping"), &[])
}

#[test]
fn testIsNotNullConditionWithSourceMappingSkipsNullProperties() {
    let source = new_named(
        &fixture("IsNotNullCondition\\IsNotNullSourceMapping"),
        &[("firstName", s("Alice"))],
    );
    let target = map(
        &*ObjectMapper::new(),
        &source,
        Target::Object(target_mapping()),
    );
    assert_same(&s("Alice"), &get(&target, "name"));
    assert_same(&Value::Null, &get(&target, "points"));
}

#[test]
fn testIsNotNullConditionWithSourceMappingPreservesExistingTargetValues() {
    let source = new_named(
        &fixture("IsNotNullCondition\\IsNotNullSourceMapping"),
        &[("firstName", s("Bob"))],
    );
    let target = target_mapping();
    set(&target, "points", 100);
    let mapped = map(&*ObjectMapper::new(), &source, Target::Object(target));
    assert_same(&s("Bob"), &get(&mapped, "name"));
    assert_same(&Value::Int(100), &get(&mapped, "points"));
}

#[test]
fn testIsNotNullConditionWithSourceMappingMapsAllNonNullValues() {
    let source = new_named(
        &fixture("IsNotNullCondition\\IsNotNullSourceMapping"),
        &[("firstName", s("Charlie")), ("score", Value::Int(42))],
    );
    let target = map(
        &*ObjectMapper::new(),
        &source,
        Target::Object(target_mapping()),
    );
    assert_same(&s("Charlie"), &get(&target, "name"));
    assert_same(&Value::Int(42), &get(&target, "points"));
}

#[test]
fn testClassRuleListRejectsEmptyArray() {
    expect_error(
        ClassRuleList::new(Vec::new()),
        INVALID_ARGUMENT_EXCEPTION,
        "A ClassRuleList needs at least one rule.",
    );
}

#[test]
fn testClassRuleWithBothSourcesAndTargets() {
    let rule =
        ClassRule::new(vec![fixture("ClassRule\\B")], vec![fixture("ClassRule\\A")]).unwrap();
    let a = || new(&fixture("ClassRule\\A"), &[]);
    let b = || new(&fixture("ClassRule\\B"), &[]);
    let c = || new(&fixture("ClassRule\\C"), &[]);

    assert!(rule.invoke(&b(), Some(&a())));
    assert!(!rule.invoke(&c(), Some(&a())), "wrong source rejects");
    assert!(!rule.invoke(&b(), Some(&c())), "wrong target rejects");
}

/// The `createStub(ObjectMapperMetadataFactoryInterface::class)` of
/// `testClassRuleConditionInvokedOnce()`.
struct RuleFactory {
    source: Object,
    rule_class: String,
}

impl ObjectMapperMetadataFactoryInterface for RuleFactory {
    fn create(
        &self,
        object: &Object,
        property: Option<&str>,
        _: &PhpArray,
    ) -> Result<Vec<Mapping>> {
        if same_object(object, &self.source) && property == Some("foo") {
            return Ok(vec![Mapping::new(
                Some("foo"),
                None,
                s(&self.rule_class),
                Value::Null,
                None,
            )]);
        }
        Ok(Vec::new())
    }
}

#[test]
fn testClassRuleConditionInvokedOnce() {
    let calls = Arc::new(std::sync::atomic::AtomicI64::new(0));
    let rule_class = anonymous(1559);
    let mut info = ClassInfo::new(&rule_class);
    // PHP lists the interface and the interface it extends.
    info.interfaces = vec![
        php2rs_rustfony_object_mapper::condition::class_rule_condition_callable_interface::INTERFACE
            .to_owned(),
        php2rs_rustfony_object_mapper::condition_callable_interface::INTERFACE.to_owned(),
    ];
    info.methods = vec![method_info(
        &rule_class,
        "__invoke",
        vec![
            parameter_info("value", Some("mixed")),
            parameter_info("source", Some("object")),
            parameter_info("target", Some("?object")),
        ],
    )];
    let counter = calls.clone();
    define(UserClass::new(info).body(
        "__invoke",
        Body::rust(move |_, _| {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(Value::Bool(true))
        }),
    ));
    let rule = value(&rule_class, &[]);

    let source = new(
        &anonymous_with_properties(1572, &[("foo", "string", Some(s("bar")))]),
        &[],
    );
    let target = new(
        &anonymous_with_properties(1575, &[("foo", "string", Some(s("")))]),
        &[],
    );

    let factory = RuleFactory {
        source: source.clone(),
        rule_class: rule_class.clone(),
    };
    let mapper = ObjectMapper::with_config(Config {
        metadata_factory: Some(Arc::new(factory)),
        condition_callable_locator: Some(service_locator(&[(&rule_class, rule)])),
        ..Config::default()
    });
    map(&*mapper, &source, Target::Object(target));

    assert_eq!(1, calls.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn testReverseClassObjectMapperMetadataFactoryWithMissingTargetClass() {
    let factory = ReverseClassObjectMapperMetadataFactory::new(
        Arc::new(ReflectionObjectMapperMetadataFactory::new()),
        vec![(
            fixture("ClassMap\\Cost"),
            vec!["Nonexistent\\Class\\ForReverseFactoryTest".to_owned()],
        )],
    );
    let result = factory.create(&cost(), Some("amount"), &PhpArray::new());
    expect_error(result, "ReflectionException", "");
}

#[test]
fn testSelfReferencingPropertyIsNotMergedIntoTarget() {
    let class = fixture("SelfReferencing\\Category");
    let root = new(&class, &[Value::Int(1), s("root")]);
    let child = new(&class, &[Value::Int(2), s("child")]);
    set(&child, "parent", Value::Object(root));
    let dto = map(&*ObjectMapper::new(), &child, Target::None);
    assert_instance_of(&dto, &fixture("SelfReferencing\\CategoryDto"));
    assert_same(&Value::Int(2), &get(&dto, "id"));
    assert_same(&s("child"), &get(&dto, "name"));
}

/// `new ObjectMapper(propertyAccessor: PropertyAccess::createPropertyAccessor())`.
fn accessor_only_mapper() -> Arc<ObjectMapper> {
    ObjectMapper::with_config(Config {
        property_accessor: Some(accessor()),
        ..Config::default()
    })
}

fn child_entity() -> Object {
    new_named(
        &fixture("PrivateParentProperty\\ChildEntity"),
        &[("id", Value::Int(42)), ("name", s("Test"))],
    )
}

#[test]
fn testMapsPrivatePropertyFromParentClassWithPropertyAccessor() {
    let target = map(&*accessor_only_mapper(), &child_entity(), Target::None);
    assert_instance_of(&target, &fixture("PrivateParentProperty\\ChildEntityDto"));
    assert_same(&Value::Int(42), &get(&target, "id"));
    assert_same(&s("Test"), &get(&target, "name"));
}

#[test]
fn testPrivatePropertyFromParentClassIsIgnoredWithoutPropertyAccessor() {
    let target = map(&*ObjectMapper::new(), &child_entity(), Target::None);
    assert_instance_of(&target, &fixture("PrivateParentProperty\\ChildEntityDto"));
    // without a property accessor, getId() is not discoverable and a non-public property is only readable through magic __get()
    assert_same(&Value::Null, &get(&target, "id"));
    assert_same(&s("Test"), &get(&target, "name"));
}

#[test]
fn testRedeclaredPrivateParentPropertyResolvesToChildVersion() {
    let source = new_named(
        &fixture("PrivateParentProperty\\RedeclaredChildEntity"),
        &[("tag", s("overridden"))],
    );
    let target = map(&*ObjectMapper::new(), &source, Target::None);
    assert_instance_of(
        &target,
        &fixture("PrivateParentProperty\\RedeclaredChildEntityDto"),
    );
    assert_same(&s("overridden"), &get(&target, "tag"));
}

#[test]
fn testMapsPrivateParentPropertyToConstructorlessTarget() {
    let target = map(
        &*accessor_only_mapper(),
        &child_entity(),
        class_target(&fixture(
            "PrivateParentProperty\\ConstructorlessChildEntityDto",
        )),
    );
    // the target has no constructor, so the value cannot come through the constructor-arguments path:
    // the private parent $id is mapped only because it is now discovered as a source property
    assert_same(&Value::Int(42), &get(&target, "id"));
    assert_same(&s("Test"), &get(&target, "name"));
}

#[test]
fn testMappedPrivateParentPropertyWithoutAccessorIsSkippedWithoutWarning() {
    let source = new_named(
        &fixture("PrivateParentProperty\\MappedChildEntity"),
        &[("name", s("Test"))],
    );
    let target = map(&*ObjectMapper::new(), &source, Target::None);
    // the parent's private property carries a #[Map] but is unreadable without an accessor or magic __get(),
    // so it is skipped rather than read (which would emit an "Undefined property" warning)
    assert_instance_of(
        &target,
        &fixture("PrivateParentProperty\\MappedChildEntityDto"),
    );
    assert_same(&s("Test"), &get(&target, "name"));
    assert_same(&Value::Null, &get(&target, "secret"));
}

#[test]
fn testTransformReceivesMappedSourceValueWithNonThrowingPropertyAccessor() {
    let accessor: PropertyAccessor = Arc::new(
        PropertyAccess::create_property_accessor_builder()
            .disable_exception_on_invalid_property_path()
            .get_property_accessor(),
    );
    let mapper = ObjectMapper::with_config(Config {
        property_accessor: Some(accessor),
        ..Config::default()
    });
    let target = map(
        &*mapper,
        &new(&fixture("TransformSourceProperty\\Source"), &[]),
        class_target(&fixture("TransformSourceProperty\\Target")),
    );
    // a non-throwing property accessor must not make the unrelated target property name look readable on the
    // source, otherwise the #[Map(source: ...)] property is read as null and the transform receives null
    assert_instance_of(&target, &fixture("TransformSourceProperty\\Target"));
    assert_same(&s("ABC"), &get(&target, "targetProperty"));
}

fn outer() -> Object {
    new(
        &fixture("NestedConstructedTarget\\Outer"),
        &[value(
            &fixture("NestedConstructedTarget\\Inner"),
            &[s("bar")],
        )],
    )
}

#[track_caller]
fn assert_inner_constructed(mapped: &Object) {
    let inner = obj(&get(mapped, "inner"));
    assert_instance_of(&inner, &fixture("NestedConstructedTarget\\InnerMapped"));
    assert_same(&s("bar"), &get(&inner, "name"));
    // computed by the constructor, so it can only be set if the constructor ran
    assert_same(&s("slug-of-bar"), &get(&inner, "slug"));
}

#[test]
fn testNestedTargetIsConstructed() {
    let mapped = map(&*ObjectMapper::new(), &outer(), Target::None);
    assert_inner_constructed(&mapped);
}

/// The anonymous pass-through `ObjectMapperInterface` of
/// `testNestedTargetIsConstructedWithDecoratedMapper()`.
struct PassThroughMapper {
    mapper: Arc<dyn ObjectMapperInterface>,
}

impl ObjectMapperInterface for PassThroughMapper {
    fn map(&self, source: &Object, target: Target) -> Result<Object> {
        self.mapper.map(source, target)
    }
}

#[test]
fn testNestedTargetIsConstructedWithDecoratedMapper() {
    let inner = ObjectMapper::new();
    let mapper = Arc::new_cyclic(|me: &std::sync::Weak<PassThroughMapper>| {
        let me: std::sync::Weak<dyn ObjectMapperInterface> = me.clone();
        PassThroughMapper {
            mapper: inner.with_object_mapper(Arc::new(WeakMapper(me))),
        }
    });
    let mapped = mapper.map(&outer(), Target::None).unwrap();
    assert_inner_constructed(&mapped);
}

#[test]
fn testSameNameTargetPropertyMappingIsHonoredWhenSourceCarriesMetadata() {
    // Lead carries a class-level #[Map] to an unrelated view, so ObjectMapper reads metadata from
    // the source side. The #[Map(transform)] declared on LeadDto::$type must still be applied to the
    // same-name copy; otherwise the raw Type reaches the typed constructor argument and throws.
    let dto = map(
        &*ObjectMapper::new(),
        &new(&fixture("SourceCarriesMetadata\\Lead"), &[]),
        class_target(&fixture("SourceCarriesMetadata\\LeadDto")),
    );
    let ty = obj(&get(&dto, "type"));
    assert_instance_of(&ty, &fixture("SourceCarriesMetadata\\TypeDto"));
    assert_same(&Value::Int(7), &get(&ty, "id"));
    assert_same(&s("moving"), &get(&ty, "name"));
}

#[test]
fn testSameNameCopyIgnoresAMappingSynthesizedForAnotherTarget() {
    // Target is itself a source in the class map, so the reverse factory synthesizes a mapping
    // for its "label" property carrying OtherView as its target class. That transform belongs to
    // the Target to OtherView direction and must not be applied when mapping Source to Target.
    let mapper = class_map_mapper(
        &[("TargetInClassMap\\Target", &["TargetInClassMap\\OtherView"])],
        None,
    );
    let mapped = map(
        &*mapper,
        &new(&fixture("TargetInClassMap\\Source"), &[]),
        class_target(&fixture("TargetInClassMap\\Target")),
    );
    assert_same(&s("lower"), &get(&mapped, "label"));
}

#[test]
fn testRecursionCacheIsNotReusedForADifferentTarget() {
    // mapping to ItemSummaryTarget caches it for $item, while the back-reference
    // ChildTarget::$item resolves to the other target ItemSource declares
    let item = new(&fixture("RecursionCacheMultiTarget\\ItemSource"), &[]);
    let child = new(&fixture("RecursionCacheMultiTarget\\ChildSource"), &[]);
    set(&child, "label", "child");
    set(&child, "item", Value::Object(item.clone()));
    set(
        &item,
        "children",
        Value::Array(PhpArray::list([Value::Object(child)])),
    );

    let mapped = map(
        &*ObjectMapper::new(),
        &item,
        class_target(&fixture("RecursionCacheMultiTarget\\ItemSummaryTarget")),
    );
    let Value::Array(children) = get(&mapped, "children") else {
        panic!("an array")
    };
    let first = children.values().next().expect("a child").clone();
    assert_instance_of(
        &obj(&get_value(&first, "item")),
        &fixture("RecursionCacheMultiTarget\\ItemTarget"),
    );
}

#[test]
fn testSelfReferenceIsNotReusedForADifferentTarget() {
    let source = new(&fixture("RecursionCacheMultiTarget\\SelfSource"), &[]);
    set(&source, "self", Value::Object(source.clone()));
    let mapped = map(
        &*ObjectMapper::new(),
        &source,
        class_target(&fixture("RecursionCacheMultiTarget\\SelfTarget")),
    );
    let self_ = obj(&get(&mapped, "self"));
    assert_instance_of(
        &self_,
        &fixture("RecursionCacheMultiTarget\\SelfSummaryTarget"),
    );
    assert_same(&Value::Int(1), &get(&self_, "id"));
}

#[test]
fn testDirectionlessTargetTransformIsNotAppliedToTheSameNameCopy() {
    let product = map(
        &*ObjectMapper::new(),
        &new(&fixture("DirectionlessTargetTransform\\ProductInput"), &[]),
        class_target(&fixture("DirectionlessTargetTransform\\Product")),
    );
    assert_same(&s("sf-1"), &get(&product, "reference"));
}

#[test]
fn testDirectionlessTransformIsAppliedWhenItsOwnClassIsTheSource() {
    let input = map(
        &*ObjectMapper::new(),
        &new(&fixture("DirectionlessTargetTransform\\Product"), &[]),
        class_target(&fixture("DirectionlessTargetTransform\\ProductInput")),
    );
    assert_same(&s("SF-1"), &get(&input, "reference"));
}

// --- The tests of 8.1.10 to 8.1.15 ---

/// `new $name(...$arguments)` for a fixture class.
#[track_caller]
pub fn fx(name: &str, arguments: &[Value]) -> Object {
    new(&fixture(name), arguments)
}

/// `$name::class` as the target.
pub fn to(name: &str) -> Target {
    declare();
    class_target(&fixture(name))
}

/// `$this->assertSame($expected, $object->$name)`.
#[track_caller]
pub fn assert_property(expected: impl Into<Value>, object: &Object, name: &str) {
    assert_same(&expected.into(), &get(object, name));
}

/// The object in `$object->$name`.
#[track_caller]
pub fn child(object: &Object, name: &str) -> Object {
    obj(&get(object, name))
}

pub fn is_same(a: &Object, b: &Object) -> bool {
    same_object(a, b)
}

/// A property of an anonymous class: name, type, default and the arguments
/// of its `#[Map]`.
pub type MappedProperty<'a> = (&'a str, &'a str, Option<Value>, &'a [(&'a str, Value)]);

/// `new class { ... }` at `line` of the test file, with public properties.
fn anonymous_object(line: u32, properties: &[MappedProperty<'_>]) -> Object {
    let name = anonymous(line);
    new(&declare_mapped(&name, &[], properties), &[])
}

/// Declares a class whose class and public properties have `#[Map]`
/// attributes.
pub fn declare_mapped(
    name: &str,
    class_map: &[(&str, Value)],
    properties: &[MappedProperty<'_>],
) -> String {
    let attributes = |arguments: &[(&str, Value)]| {
        if arguments.is_empty() {
            return Vec::new();
        }
        let mut array = PhpArray::new();
        for (key, value) in arguments {
            array.insert(*key, value.clone());
        }
        vec![Attribute::new(map::CLASS, array)]
    };
    let mut info = ClassInfo::new(name);
    info.properties = properties
        .iter()
        .map(|(p, ty, default, _)| {
            property_info(name, p, Visibility::Public, Some(ty), default.clone())
        })
        .collect();
    define(
        UserClass::new(info).attributes(Attributes {
            class: attributes(class_map),
            properties: properties
                .iter()
                .map(|(p, _, _, arguments)| ((*p).to_owned(), attributes(arguments)))
                .collect(),
            methods: Vec::new(),
        }),
    );
    name.to_owned()
}

pub fn strings(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::string(*v))))
}

const VARIADIC: &str = "InitializedConstructor\\VariadicTarget";

#[test]
fn testMissingVariadicConstructorArgument() {
    let source = std_object(&[("name", s("first"))]);
    let target = map(&*ObjectMapper::new(), &source, to(VARIADIC));
    assert_property("first", &target, "name");
    assert_property(PhpArray::new(), &target, "values");
}

#[test]
fn testExplicitMappingToVariadicConstructorArgument() {
    let source = anonymous_object(
        567,
        &[
            ("name", "string", Some(s("first")), &[]),
            (
                "category",
                "string",
                Some(s("ignored")),
                &[("if", Value::Bool(false))],
            ),
            (
                "labels",
                "array",
                Some(strings(&["a", "b"])),
                &[("target", s("tags"))],
            ),
        ],
    );
    let target = map(&*ObjectMapper::new(), &source, to(VARIADIC));
    assert_property("default", &target, "category");
    assert_property(strings(&["a", "b"]), &target, "values");
}

#[test]
fn testMappedVariadicConstructorArgumentPreservesNamedArguments() {
    let mut tags = PhpArray::list([s("a")]);
    tags.insert("second", s("b"));
    let source = std_object(&[("name", s("first")), ("tags", Value::Array(tags.clone()))]);
    let target = map(&*ObjectMapper::new(), &source, to(VARIADIC));
    assert_property("first", &target, "name");
    assert_property(tags, &target, "values");
}

#[rstest]
#[case(s("a"), "string")]
#[case(Value::Null, "null")]
fn testNonArrayVariadicConstructorArgument(#[case] tags: Value, #[case] debug_type: &str) {
    let source = std_object(&[("name", s("first")), ("tags", tags)]);
    expect_error(
        ObjectMapper::new().map(&source, to(VARIADIC)),
        MAPPING_EXCEPTION,
        &format!(
            "The variadic parameter \"$tags\" of \"{}::__construct()\" expects an array, \"{debug_type}\" given.",
            fixture(VARIADIC)
        ),
    );
}

#[test]
fn testVariadicConstructorArgumentsCannotFillASkippedRequiredParameter() {
    let source = anonymous_object(
        608,
        &[
            (
                "name",
                "string",
                Some(s("ignored")),
                &[("if", Value::Bool(false))],
            ),
            ("tags", "array", Some(strings(&["a", "b"])), &[]),
        ],
    );
    expect_error(
        ObjectMapper::new().map(&source, to(VARIADIC)),
        MAPPING_EXCEPTION,
        &format!(
            "Cannot pass variadic arguments to \"{}::__construct()\" because the required parameter \"$name\" is missing.",
            fixture(VARIADIC)
        ),
    );
}

#[rstest]
fn testPromotedPropertiesAreMappedOnATargetCreatedByAClassTransform(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let class = "PromotedPropertiesWithInstanceHook\\Target";
    let source = fx("PromotedPropertiesWithInstanceHook\\Source", &[]);
    let target = map(&*reflection_mapper(accessor), &source, to(class));
    assert_instance_of(&target, &fixture(class));
    assert_property("factory-id", &target, "id");
    assert_property("Ana", &target, "name");
    assert_property("ana@example.com", &target, "email");
}

#[rstest]
fn testPromotedPropertiesAreMappedOnATargetCreatedByItsOwnClassTransform(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let target = map(
        &*reflection_mapper(accessor),
        &fx("PromotedPropertiesWithInstanceHook\\PlainSource", &[]),
        to("PromotedPropertiesWithInstanceHook\\TargetWithOwnTransform"),
    );
    assert_property("Ana", &target, "name");
    assert_property("ana@example.com", &target, "email");
}

#[rstest]
fn testPromotedPropertyRejectedByTheSourceKeepsTheValueOfTheClassTransform(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let target = map(
        &*reflection_mapper(accessor),
        &fx("PromotedPropertiesWithInstanceHook\\Source", &[]),
        to("PromotedPropertiesWithInstanceHook\\Target"),
    );
    assert_property("factory-role", &target, "role");
}

#[rstest]
fn testConstructorParameterOfAnotherTypeThanItsPropertyIsLeftToTheClassTransform(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let source = fx("PromotedPropertiesWithInstanceHook\\EventSource", &[]);
    let event = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_instance_of(
        &event,
        &fixture("PromotedPropertiesWithInstanceHook\\Event"),
    );
    assert_eq!("2026-01-01", date_text(&get(&event, "startsAt")));
    assert_property("Launch", &event, "title");
}

#[rstest]
fn testConstructorParameterOfTheSameTypeAsItsPropertyIsMappedOnATargetCreatedByAClassTransform(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let source = fx("PromotedPropertiesWithInstanceHook\\ProfileSource", &[]);
    let profile = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_instance_of(
        &profile,
        &fixture("PromotedPropertiesWithInstanceHook\\Profile"),
    );
    assert_property("Ana", &profile, "fullName");
}

#[rstest]
fn testNullableConstructorParameterOfANonNullablePropertyIsLeftToTheClassTransform(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let source = fx("PromotedPropertiesWithInstanceHook\\ProfileSource", &[]);
    let profile = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_property("none", &profile, "nickname");
}

#[test]
fn testPromotedPropertyWithASetterIsMappedOnATargetCreatedByAClassTransform() {
    let target = map(
        &*mapper_with_accessor(),
        &fx("PromotedPropertiesWithInstanceHook\\Source", &[]),
        to("PromotedPropertiesWithInstanceHook\\TargetWithSetter"),
    );
    assert_same(&s("ana"), &call(&target, "getNickname", &[]));
}

#[test]
fn testPromotedPropertyGetsAGetterValueOfTheSourceOnATargetCreatedByAClassTransform() {
    let source = fx("GetterOnlySource\\Person", &[]);
    let contact = map(&*mapper_with_accessor(), &source, Target::None);
    assert_property("Ana Novak", &contact, "fullName");
}

#[test]
fn testPrivatePromotedPropertyOfAParentClassGetsAGetterValueOfTheSourceOnATargetCreatedByAClassTransform()
 {
    let source = fx("GetterOnlySource\\ChildPerson", &[]);
    let contact = map(&*mapper_with_accessor(), &source, Target::None);
    assert_same(&s("Ana Novak"), &call(&contact, "getFullName", &[]));
}

#[test]
fn testPromotedPropertyGetsAGetterValueOfAnUninitializedPropertyOfTheSourceOnATargetCreatedByAClassTransform()
 {
    let source = fx("GetterOnlySource\\UninitializedPerson", &[]);
    let contact = map(&*mapper_with_accessor(), &source, Target::None);
    assert_property("Ana Novak", &contact, "fullName");
}

#[test]
fn testGetterOfTheSourceIsNotReadWithoutAPropertyAccessorOnATargetCreatedByAClassTransform() {
    let source = fx("GetterOnlySource\\Person", &[]);
    let contact = map(&*reflection_mapper(None), &source, Target::None);
    assert_property("unknown", &contact, "fullName");
}

#[test]
fn testMappingOfAPromotedPropertyWinsOverAGetterValueOfTheSourceOnATargetCreatedByAClassTransform()
{
    let mapper = mapper_with_accessor();
    for (source, target, expected) in [
        ("NamedPerson", Target::None, "Ana Smith"),
        ("AnonymousPerson", Target::None, "unknown"),
        (
            "SecretPerson",
            to("GetterOnlySource\\SecretContact"),
            "unknown",
        ),
    ] {
        let source = fx(&format!("GetterOnlySource\\{source}"), &[]);
        assert_property(expected, &map(&*mapper, &source, target), "fullName");
    }
}

#[test]
fn testGetterOfTheSourceIsNotCalledForAPromotedPropertyThatCannotBeWrittenOnATargetCreatedByAClassTransform()
 {
    let source = fx("GetterOnlySource\\UnsavedAccount", &[]);
    let account = map(&*mapper_with_accessor(), &source, Target::None);
    assert_property(42, &account, "id");
    assert_same(&s("ACC-42"), &call(&account, "getReference", &[]));
    assert_property("Ana", &account, "name");
}

#[test]
fn testMagicPropertyOfTheSourceIsNotReadForAPromotedPropertyThatCannotBeWrittenWithoutAPropertyAccessor()
 {
    let source = fx("GetterOnlySource\\MagicAccount", &[]);
    let account = map(&*reflection_mapper(None), &source, Target::None);
    assert_same(&s("ACC-42"), &call(&account, "getReference", &[]));
    assert_property("Ana", &account, "name");
}

#[test]
fn testNestedGetterValueOfTheSourceKeepsItsMappingOnATargetDeclaringAClassTransform() {
    let card = map(
        &*mapper_with_accessor(),
        &fx("GetterOnlySource\\Owner", &[]),
        to("GetterOnlySource\\Card"),
    );
    assert_instance_of(
        &child(&card, "contact"),
        &fixture("GetterOnlySource\\Contact"),
    );
}

/// `provideSourcesWithGetterValues()`.
#[rstest]
#[case::constructor("Shopper")]
#[case::class_transform("ShopperWithTransform")]
#[case::non_promoted_constructor_parameters("NonPromotedShopper")]
fn testGetterValueOfTheSourceIsMappedLikeADeclaredProperty(#[case] source: &str) {
    let source = fx(&format!("GetterOnlySource\\{source}"), &[]);
    let customer = map(&*mapper_with_accessor(), &source, Target::None);

    let address = child(&customer, "address");
    assert_instance_of(&address, &fixture("GetterOnlySource\\Address"));
    assert_property("Paris", &address, "city");
    assert_property("ANA", &customer, "name");
}

#[test]
fn testGetterValueOfTheSourceIsPassedAsIsToAConstructorParameterOfAnotherTypeThanItsProperty() {
    let source = fx("GetterOnlySource\\DeliverySource", &[]);
    let delivery = map(&*mapper_with_accessor(), &source, Target::None);
    assert_property("Paris", &child(&delivery, "address"), "city");
}

#[rstest]
fn testPromotedPropertiesAreMappedOnTheInstanceAClassTransformReturnsAsIs(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let target = map(
        &*reflection_mapper(accessor),
        &fx("PromotedPropertiesWithInstanceHook\\Source", &[]),
        to("PromotedPropertiesWithInstanceHook\\TargetReturnedAsIs"),
    );
    assert_property("Ana", &target, "name");
}

#[rstest]
fn testPromotedPropertiesGetTheirConstructorValuesWhenAClassTransformReturnsTheTargetAsIs(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let mapper = reflection_mapper(accessor);
    let order = "PassThroughTransform\\Order";
    for (source, target) in [("OrderInput", Target::None), ("PlainOrderInput", to(order))] {
        let source = fx(&format!("PassThroughTransform\\{source}"), &[]);
        let mapped = map(&*mapper, &source, target);
        assert_instance_of(&mapped, &fixture(order));
        assert_property("Ana", &mapped, "customer");
        assert_property(1, &mapped, "quantity");
        assert_property("new", &mapped, "status");
        assert_property("FR", &mapped, "country");
    }
}

#[rstest]
fn testConstructorRunsWhenAClassTransformReturnsTheTargetAsIs(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let source = fx("PassThroughTransform\\EventInput", &[]);
    let event = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_instance_of(&event, &fixture("PassThroughTransform\\Event"));
    assert_eq!("2026-12-24", date_text(&get(&event, "startsAt")));
}

#[rstest]
fn testConstructorIsNotCalledWhenAClassTransformChangesTheTargetItReceives(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let source = fx("PassThroughTransform\\PreparedOrderInput", &[]);
    let order = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_property("Ana", &order, "customer");
    assert_property(5, &order, "quantity");
}

#[rstest]
fn testPrivateConstructorIsNotCalledWhenAClassTransformReturnsTheTargetAsIs(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let source = fx("PassThroughTransform\\InvoiceInput", &[]);
    let invoice = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_property("INV-1", &invoice, "number");
    assert_property(false, &invoice, "paid");
}

#[test]
fn testInvokableWithoutTransformCallableInterfaceIsRejected() {
    let name = anonymous(915);
    let mut info = ClassInfo::new(&name);
    let value_parameter = parameter_info("value", Some("mixed"));
    info.methods = vec![method_info(&name, "__invoke", vec![value_parameter])];
    define(UserClass::new(info).body("__invoke", Body::rust(|_, args| Ok(args[0].clone()))));
    let mapper = ObjectMapper::with_config(Config {
        metadata_factory: Some(Arc::new(StubFactory(vec![Mapping::new(
            Some("stdClass"),
            None,
            Value::Null,
            value(&name, &[]),
            None,
        )]))),
        ..Config::default()
    });
    expect_error(
        mapper.map(&std_object(&[]), Target::None),
        NO_SUCH_CALLABLE_EXCEPTION,
        "\"class@anonymous\" is not a valid callable. Make sure it implements \"Symfony\\Component\\ObjectMapper\\TransformCallableInterface\".",
    );
}

/// The two `ClosureCallable` fixtures: PHP 8.4, which records the others,
/// cannot read closures in attributes.
#[test]
fn testClosuresCanBeUsedAsConditionsAndTransforms() {
    let target_class = declare_mapped(
        &fixture("ClosureCallable\\Target"),
        &[],
        &[
            ("name", "string", Some(s("")), &[]),
            ("nickname", "?string", Some(s("unchanged")), &[]),
        ],
    );
    let source_class = declare_mapped(
        &fixture("ClosureCallable\\Source"),
        &[
            ("target", s(&target_class)),
            ("if", Callback::value(|_| Ok(Value::Bool(true)))),
            ("transform", Callback::value(|args| Ok(args[0].clone()))),
        ],
        &[
            (
                "name",
                "string",
                Some(s("alice")),
                &[(
                    "transform",
                    Callback::value(|args| php::call(&s("strtoupper"), &args[..1])),
                )],
            ),
            (
                "nickname",
                "?string",
                Some(Value::Null),
                &[(
                    "if",
                    Callback::value(|args| Ok(Value::Bool(!args[0].is_null()))),
                )],
            ),
        ],
    );
    let target = map(
        &*ObjectMapper::new(),
        &new(&source_class, &[]),
        Target::None,
    );
    assert_instance_of(&target, &target_class);
    assert_property("ALICE", &target, "name");
    assert_property("unchanged", &target, "nickname");
}

#[test]
fn testMapLazySourceToAConstructorTargetReadsNullValues() {
    declare();
    let class = fixture("LazyConstructorTarget\\Source");
    let lazy = php::new_lazy_ghost(
        &class,
        Box::new(|source| {
            if let Some(store) = source.property_store() {
                store.set("name", Value::Null);
            }
            Ok(())
        }),
    )
    .unwrap();
    let target = map(
        &*ObjectMapper::new(),
        &lazy,
        to("LazyConstructorTarget\\Target"),
    );
    assert_property(Value::Null, &target, "name");
}

#[test]
fn testMapReadsClassMetadataOfTheProxiedClass() {
    let mapper = ObjectMapper::new();
    let proxy = || fx("ProxiedSource\\CountryDoctrineProxy", &[]);
    let country = map(&*mapper, &proxy(), Target::None);
    assert_instance_of(&country, &fixture("ProxiedSource\\CountryDto"));

    let source = fx("ProxiedSource\\Address", &[Value::Object(proxy())]);
    let address = map(&*mapper, &source, Target::None);
    assert_instance_of(&address, &fixture("ProxiedSource\\AddressDto"));
    let country = child(&address, "country");
    assert_instance_of(&country, &fixture("ProxiedSource\\CountryDto"));
    assert_property("France", &country, "name");
}

#[test]
fn testReverseClassMapAppliesToDoctrineProxies() {
    let dto = "ReverseProxiedSource\\CountryDto";
    let mapper = class_map_mapper(&[("ReverseProxiedSource\\Country", &[dto])], None);
    let source = fx("ReverseProxiedSource\\CountryDoctrineProxy", &[]);
    let country = map(&*mapper, &source, Target::None);
    assert_instance_of(&country, &fixture(dto));
    assert_property("France", &country, "label");
}

#[test]
fn testMapVirtualProxyToAnExplicitTarget() {
    let country = map(
        &*ObjectMapper::new(),
        &fx("ProxiedSource\\CountryVirtualProxy", &[]),
        to("ProxiedSource\\CountryDto"),
    );
    assert_property("France", &country, "name");
}

#[rstest]
fn testMapVirtualProxyCopiesSameNameProperties(
    #[values(ObjectMapper::new(), mapper_with_accessor())] mapper: Arc<ObjectMapper>,
) {
    let country = map(
        &*mapper,
        &fx("VirtualProxySource\\CountryProxy", &[]),
        to("VirtualProxySource\\CountryDto"),
    );
    assert_property("France", &country, "label");
    assert_property("FR", &country, "code");
    assert_property("Europe", &country, "region");
}

#[test]
fn testMapDoesNotReadClassMetadataOfTheParentClass() {
    let class = "ProxiedSource\\CountrySubclass";
    expect_error(
        ObjectMapper::new().map(&fx(class, &[]), Target::None),
        MAPPING_EXCEPTION,
        &format!(
            "Mapping target not found for source \"{}\".",
            fixture(class)
        ),
    );
}

#[rstest]
#[case::property_path("ExplicitSource\\NestedTarget")]
#[case::nullsafe_property_path("ExplicitSource\\NullsafeNestedTarget")]
fn testClassMapWithSourcePropertyPath(#[case] target_class: &str) {
    let source = "ExplicitSource\\NestedSource";
    let mapper = class_map_mapper(&[(source, &[target_class])], Some(accessor()));
    let target = map(&*mapper, &fx(source, &[]), Target::None);
    assert_instance_of(&target, &fixture(target_class));
    assert_property("from-nested-description", &target, "reason");
}

#[rstest]
#[case::target_transform_without_source("ClassMap\\EventView")]
#[case::target_transform_with_explicit_source("ClassMap\\EventWithSourceView")]
fn testClassMapAppliesOnlyTheSourceTransformWhenBothSidesDeclareOne(#[case] view_class: &str) {
    let event_class = "ClassMap\\Event";
    let mapper = class_map_mapper(
        &[(event_class, &[view_class]), (view_class, &[event_class])],
        None,
    );
    let event = fx(event_class, &[]);
    set(&event, "date", date("2024-01-15"));
    let view = map(&*mapper, &event, to(view_class));
    assert_property("2024-01-15", &view, "date");
    let event = map(&*mapper, &view, to(event_class));
    assert_eq!("2024-01-15", date_text(&get(&event, "date")));
}

#[test]
fn testClassMapGivesPrecedenceToTheSourceMappingOfTheSameTargetProperty() {
    let article = "ClassMap\\Article";
    let (view, teaser) = ("ClassMap\\ArticleView", "ClassMap\\ArticleTeaser");
    let mapper = class_map_mapper(&[(article, &[view, teaser])], Some(accessor()));
    let view = map(&*mapper, &fx(article, &[]), to(view));
    assert_property("HELLO", &view, "headline");
    assert_property("PARIS", &view, "city");
    assert_property(Value::Null, &view, "note");
    assert_property("news", &view, "slug");
    assert_property("NEWS", &view, "name");
    assert_property("lorem ipsum", &view, "excerpt");
    let teaser = map(&*mapper, &fx(article, &[]), to(teaser));
    assert_property("LOREM IPSUM", &teaser, "excerpt");
}

#[test]
fn testStaticSourcePropertyFallsBackToConstructorDefaultWithoutAPropertyAccessor() {
    let source = fx("StaticProperty\\LabelInput", &[]);
    let label = map(&*reflection_mapper(None), &source, Target::None);
    assert_instance_of(&label, &fixture("StaticProperty\\Label"));
    assert_property("none", &label, "prefix");
}

#[test]
fn testStaticSourcePropertyIsIgnoredByAMappingOfTheTargetWithoutAPropertyAccessor() {
    let tag = map(
        &*reflection_mapper(None),
        &fx("StaticProperty\\TagInput", &[]),
        to("StaticProperty\\Tag"),
    );
    assert_property("none", &tag, "name");
}

#[test]
fn testStaticSourcePropertyExposedByMagicGetIsMappedWithoutAPropertyAccessor() {
    let source = fx("StaticProperty\\MagicLabelInput", &[]);
    let label = map(&*reflection_mapper(None), &source, Target::None);
    assert_property("from-magic", &label, "prefix");
}

/// The class runtime keeps no static property values: the object must not
/// get one of its own.
#[test]
fn testStaticTargetPropertyIsNotWrittenWithoutAPropertyAccessor() {
    let source = fx("StaticProperty\\SettingsInput", &[]);
    let settings = map(&*reflection_mapper(None), &source, Target::None);
    assert_property("app", &settings, "name");
    assert_eq!(None, php::raw_value(&settings, "version"));
}

/// `provideBankAccountMappers()`.
fn bank_account_class_map() -> Arc<ObjectMapper> {
    class_map_mapper(
        &[
            ("ClassMap\\BankAccountInput", &["ClassMap\\BankAccount"]),
            ("ClassMap\\BankAccount", &["ClassMap\\BankAccountView"]),
        ],
        None,
    )
}

fn bank_account_input(arguments: &[&str]) -> Object {
    let arguments: Vec<Value> = arguments.iter().map(|a| s(a)).collect();
    fx("ClassMap\\BankAccountInput", &arguments)
}

#[rstest]
fn testTargetPropertyMapWithoutSourceIsNotAppliedWhenTheSourceDeclaresTheMapping(
    #[values(ObjectMapper::new(), bank_account_class_map())] mapper: Arc<ObjectMapper>,
) {
    let source = bank_account_input(&["DE89370400440532013000"]);
    let account = map(&*mapper, &source, Target::None);
    assert_instance_of(&account, &fixture("ClassMap\\BankAccount"));
    assert_property("DE89370400440532013000", &account, "iban");
    let view = map(&*mapper, &account, to("ClassMap\\BankAccountView"));
    assert_property("******************3000", &view, "iban");
}

#[rstest]
fn testTargetPropertyMapWithoutSourceDoesNotDropTheValueWhenTheSourceDeclaresTheMapping(
    #[values(ObjectMapper::new(), bank_account_class_map())] mapper: Arc<ObjectMapper>,
) {
    let source = bank_account_input(&["DE89370400440532013000", "", "Alice"]);
    let account = map(&*mapper, &source, Target::None);
    assert_property("Alice", &account, "holder");
    let view = map(&*mapper, &account, to("ClassMap\\BankAccountView"));
    assert_property("ALICE", &view, "holder");
}

#[rstest]
fn testTargetPropertyMapWithSourceIsAppliedWhenTheSourceDeclaresTheMapping(
    #[values(ObjectMapper::new(), bank_account_class_map())] mapper: Arc<ObjectMapper>,
) {
    let source = bank_account_input(&["DE89370400440532013000", "cobadeffxxx"]);
    let account = map(&*mapper, &source, Target::None);
    assert_property("COBADEFFXXX", &account, "bic");
}

#[test]
fn testTargetPropertyMapWithoutSourceIsAppliedWhenTheTargetDeclaresTheMapping() {
    let view = "ClassMap\\AuthorView";
    let mapper = class_map_mapper(&[("ClassMap\\Author", &[view])], None);
    let author = fx("ClassMap\\Author", &[s("Alice")]);
    assert_property("ALICE", &map(&*mapper, &author, to(view)), "name");
}

#[test]
fn testTargetPropertyMapThatRenamesThePropertyIsNotAppliedWhenMappingToItsClass() {
    let profile_class = "ClassMap\\Profile";
    let mapper = class_map_mapper(&[("ClassMap\\ProfileInput", &[profile_class])], None);
    let source = fx("ClassMap\\ProfileInput", &[s("john")]);
    let profile = map(&*mapper, &source, Target::None);
    assert_instance_of(&profile, &fixture(profile_class));
    assert_property("john", &profile, "firstName");
}

#[test]
fn testClassMappingWithFalseConditionIsSkipped() {
    let source = fx("FalseCondition\\Source", &[]);
    let target = map(&*ObjectMapper::new(), &source, Target::None);
    assert_instance_of(&target, &fixture("FalseCondition\\OtherTarget"));
    assert_property("test", &target, "name");
}

#[test]
fn testClassMappingWithFalseConditionIsNotATarget() {
    let class = "FalseCondition\\DisabledSource";
    expect_error(
        ObjectMapper::new().map(&fx(class, &[]), Target::None),
        MAPPING_EXCEPTION,
        &format!(
            "Mapping target not found for source \"{}\".",
            fixture(class)
        ),
    );
}

#[test]
fn testTargetIsNotMappedWithTheTransformOfAnotherSource() {
    let mapper = ObjectMapper::new();
    for (source, origin) in [
        ("ApiSource", "api"),
        ("LegacyApiSource", "api"),
        ("FormSource", "form"),
    ] {
        let source = fx(&format!("MultipleSourcesWithTransform\\{source}"), &[]);
        let target = map(
            &*mapper,
            &source,
            to("MultipleSourcesWithTransform\\Target"),
        );
        assert_property(origin, &target, "origin");
    }
}

#[test]
fn testTargetIsNotMappedWithTheTransformOfItsOwnMappingToAnotherClass() {
    let class = "OutgoingTransform\\Target";
    let source = fx("OutgoingTransform\\Source", &[]);
    let target = map(&*ObjectMapper::new(), &source, to(class));
    assert_instance_of(&target, &fixture(class));
    assert_property("test", &target, "name");
    assert_property("constructed", &target, "label");
}

/// `new RelatedSource($name)` of `SelfTypedProperty`.
fn related_source(name: &str) -> Value {
    value(&fixture("SelfTypedProperty\\RelatedSource"), &[s(name)])
}

/// `new ParentEntity('Laptop', new NestedEntity('Electronics'))`.
fn parent_entity() -> Object {
    let nested = fx("Bundle\\NestedEntity", &[s("Electronics")]);
    fx(
        "Bundle\\ParentEntity",
        &[s("Laptop"), Value::Object(nested)],
    )
}

#[test]
fn testNestedObjectIsMappedFromTheClassTypingTheDestinationProperty() {
    let mapped = map(
        &*ObjectMapper::new(),
        &parent_entity(),
        to("Bundle\\ParentEntityResource"),
    );
    assert_property("Laptop", &mapped, "name");
    let nested = child(&mapped, "nested");
    assert_instance_of(&nested, &fixture("Bundle\\NestedEntityResource"));
    assert_property("Electronics", &nested, "name");
}

/// `new PropertyOnlyMetadataFactory()`: reports the mappings declared on
/// properties, and states that no class maps to another one.
struct PropertyOnlyMetadataFactory(ReflectionObjectMapperMetadataFactory);

impl ObjectMapperMetadataFactoryInterface for PropertyOnlyMetadataFactory {
    fn create(
        &self,
        object: &Object,
        property: Option<&str>,
        context: &PhpArray,
    ) -> Result<Vec<Mapping>> {
        match property {
            Some(_) => self.0.create(object, property, context),
            None => Ok(Vec::new()),
        }
    }
}

#[test]
fn testAMetadataFactoryReportingNoClassMappingIsNotOverruled() {
    let mapper = ObjectMapper::with_config(Config {
        metadata_factory: Some(Arc::new(PropertyOnlyMetadataFactory(
            ReflectionObjectMapperMetadataFactory::new(),
        ))),
        ..Config::default()
    });
    expect_error(
        mapper.map(&parent_entity(), to("Bundle\\ParentEntityResource")),
        "TypeError",
        "",
    );
}

const INFERRED: &str = "InferredFromPropertyType\\";

fn inferred(name: &str) -> String {
    fixture(&format!("{INFERRED}{name}"))
}

/// Maps `new TagHolder()` to `$class`.
fn map_tag_holder(class: &str) -> Result<Object> {
    let holder = new(&inferred("TagHolder"), &[]);
    ObjectMapper::new().map(&holder, class_target(&inferred(class)))
}

#[test]
fn testNestedObjectIsLeftAloneWhenTheDestinationPropertyIsNotPublic() {
    let mapped = map_tag_holder("AmbiguousTagHolderWithPrivateProperty").unwrap();
    assert_same(&Value::Null, &call(&mapped, "getTag", &[]));
}

#[test]
fn testDestinationPropertyTypeMatchingSeveralSourcesIsAmbiguous() {
    expect_error(
        map_tag_holder("AmbiguousTagHolder"),
        MAPPING_EXCEPTION,
        &format!("Ambiguous mapping for \"{}\".", inferred("Tag")),
    );
}

#[track_caller]
fn assert_not_instantiable(holder: &str, class: &str) {
    expect_error(
        map_tag_holder(holder),
        MAPPING_EXCEPTION,
        &format!(
            "Cannot infer a mapping target for \"{}\" from property \"{}::$tag\": class \"{}\" is not instantiable.",
            inferred("Tag"),
            inferred(holder),
            inferred(class)
        ),
    );
}

#[test]
fn testDestinationPropertyTypedWithAnAbstractClassIsRefused() {
    assert_not_instantiable("AbstractTagHolder", "AbstractTagDto");
}

#[test]
fn testDestinationPropertyTypedWithAnInterfaceIsRefused() {
    assert_not_instantiable("InterfaceTagHolder", "TagDtoInterface");
}

/// `new Person($name)`; `new Person()` is alice.
fn person(name: Option<&str>) -> Object {
    let arguments: Vec<Value> = name.map(Value::string).into_iter().collect();
    new(&inferred("Person"), &arguments)
}

/// Maps alice, whose friend is `friend`, to `$class`.
fn map_person(person: &Object, friend: Option<Object>, class: &str) -> Object {
    if let Some(friend) = friend {
        set(person, "friend", Value::Object(friend));
    }
    map(
        &*ObjectMapper::new(),
        person,
        class_target(&inferred(class)),
    )
}

#[test]
fn testNullNestedValueIsKept() {
    let mapped = map_person(&person(None), None, "PersonDto");
    assert_property("alice", &mapped, "name");
    assert_property(Value::Null, &mapped, "friend");
}

#[test]
fn testSelfReferencingNestedObjectIsMappedIntoTheSameTarget() {
    let person = person(None);
    let mapped = map_person(&person, Some(person.clone()), "PersonDto");
    assert_property("alice", &mapped, "name");
    assert_property(Value::Object(mapped.clone()), &mapped, "friend");
}

#[test]
fn testDestinationPropertyTypedWithSelfInfersItsDeclaringClass() {
    let mapped = map_person(&person(None), Some(person(Some("bob"))), "ChildFriendDto");
    let friend = child(&mapped, "friend");
    assert_instance_of(&friend, &inferred("FriendDto"));
    assert_property("bob", &friend, "name");
}

#[test]
fn testDestinationPropertyTypedWithParentInfersTheParentOfItsDeclaringClass() {
    let mapped = map_person(
        &person(None),
        Some(person(Some("bob"))),
        "ChildNameAndFriendDto",
    );
    let friend = child(&mapped, "friend");
    assert_instance_of(&friend, &inferred("NameDto"));
    assert_property("bob", &friend, "name");
}

#[test]
fn testNestedPropertyTypedWithSelfIsMappedToTheDeclaringClass() {
    let (source, class) = ("SelfTypedProperty\\Source", "SelfTypedProperty\\Target");
    let original = fx(source, &[s("original")]);
    let copy = fx(source, &[s("copy"), Value::Object(original)]);
    let target = map(&*ObjectMapper::new(), &copy, to(class));
    let derived_from = child(&target, "derivedFrom");
    assert_instance_of(&derived_from, &fixture(class));
    assert_property("original", &derived_from, "name");
}

#[test]
fn testNestedPropertyTypedWithParentIsMappedToTheParentClass() {
    let source = fx(
        "SelfTypedProperty\\ChildSource",
        &[s("child"), related_source("related")],
    );
    let target = map(
        &*ObjectMapper::new(),
        &source,
        to("SelfTypedProperty\\ChildTarget"),
    );
    let related = child(&target, "related");
    assert_instance_of(&related, &fixture("SelfTypedProperty\\ParentTarget"));
    assert_property("related", &related, "name");
}

#[test]
fn testInheritedNestedPropertyTypedWithSelfIsMappedToTheDeclaringClass() {
    let source = fx(
        "SelfTypedProperty\\ChildSource",
        &[s("child"), Value::Null, related_source("original")],
    );
    let target = map(
        &*ObjectMapper::new(),
        &source,
        to("SelfTypedProperty\\ChildTarget"),
    );
    let derived_from = child(&target, "derivedFrom");
    assert_instance_of(&derived_from, &fixture("SelfTypedProperty\\ParentTarget"));
    assert_property("original", &derived_from, "name");
}

#[test]
fn testNestedPropertyTypedWithParentInAClassWithoutParentIsWrittenAsIs() {
    let source = fx(
        "SelfTypedProperty\\ChildSource",
        &[s("child"), related_source("related")],
    );
    expect_error(
        ObjectMapper::new().map(&source, to("SelfTypedProperty\\ParentlessTarget")),
        "TypeError",
        "of type ?parent",
    );
}

#[rstest]
#[case::source_property_mapped_to_another_name("Source", "OptionalArgumentsTarget")]
#[case::target_property_mapped_from_another_name(
    "SourceWithoutMetadata",
    "MappedFromAnotherPropertyTarget"
)]
fn testPropertyWithMappingsDoesNotProvideTheOptionalConstructorArgumentOfItsName(
    #[case] source: &str,
    #[case] target_class: &str,
) {
    let target = map(
        &*ObjectMapper::new(),
        &fx(&format!("RenamedConstructorArgument\\{source}"), &[]),
        to(&format!("RenamedConstructorArgument\\{target_class}")),
    );
    assert_property("default", &target, "secret");
}

#[test]
fn testPropertyWithMappingsStillProvidesTheRequiredConstructorArgumentOfItsName() {
    let target = map(
        &*ObjectMapper::new(),
        &fx("RenamedConstructorArgument\\Source", &[]),
        to("RenamedConstructorArgument\\RequiredArgumentsTarget"),
    );
    assert_property("source", &target, "alias");
    assert_property("source", &target, "secret");
}

#[test]
fn testMappingDeclaredByTheTargetClassDoesNotRemoveTheOptionalConstructorArgumentOfItsSource() {
    let source = "RenamedConstructorArgument\\SourceWithoutMetadata";
    let class = "RenamedConstructorArgument\\CopiedPropertyTarget";
    let mapper = class_map_mapper(&[(source, &[class])], None);
    let target = map(&*mapper, &fx(source, &[]), to(class));
    assert_property("source", &target, "secret");
    assert_property("source", &target, "copy");
}

const DECLARED_SOURCE: &str = "TargetDeclaredMapping\\Source";

#[rstest]
fn testMappingDeclaredByTheTargetClassDoesNotPreventCopyingItsSourcePropertyByName(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let class = "TargetDeclaredMapping\\CopiedPropertyTarget";
    let mapper = class_map_mapper(&[(DECLARED_SOURCE, &[class])], accessor);
    let target = map(&*mapper, &fx(DECLARED_SOURCE, &[]), to(class));
    assert_property("source", &target, "value");
    assert_property("source", &target, "copy");
}

#[rstest]
#[case::mapped_from_an_unreadable_property("MappedFromAnotherPropertyTarget")]
#[case::promoted_mapped_from_an_unreadable_property("MappedFromAnotherPropertyConstructorTarget")]
#[case::mapped_from_an_unreadable_property_another_property_reads_its_source(
    "MappedFromAnotherPropertyAndCopiedTarget"
)]
#[case::skipped_another_property_reads_its_source("SkippedAndCopiedTarget")]
fn testTargetPropertyWithMappingsIsNotCopiedByNameWithTheReverseClassMap(
    #[case] target_class: &str,
) {
    let class = format!("TargetDeclaredMapping\\{target_class}");
    let mapper = class_map_mapper(&[(DECLARED_SOURCE, &[&class])], None);
    let target = map(&*mapper, &fx(DECLARED_SOURCE, &[]), to(&class));
    assert_property("default", &target, "value");
}

#[test]
fn testMappingDeclaredByTheTargetClassForAPropertyOfTheSameNameTransformsOnce() {
    TRANSFORMS.set(0);
    let class = "TargetDeclaredMapping\\TransformedTarget";
    let mapper = class_map_mapper(&[(DECLARED_SOURCE, &[class])], None);
    let target = map(&*mapper, &fx(DECLARED_SOURCE, &[]), to(class));
    assert_property("SOURCE", &target, "value");
    assert_eq!(1, TRANSFORMS.get());
}

#[rstest]
#[case::if_false("MappedThenSkippedTarget")]
#[case::failing_condition("MappedThenRejectedTarget")]
fn testSkippedMapKeepsTheValueOfAnEarlierMapOfAPromotedProperty(#[case] target_class: &str) {
    let target = map(
        &*ObjectMapper::new(),
        &fx("SkippedPromotedMap\\Source", &[]),
        to(&format!("SkippedPromotedMap\\{target_class}")),
    );
    assert_property("one", &target, "value");
}

#[test]
fn testSkippedMapOfAPromotedPropertyFallsBackToTheConstructorDefault() {
    let target = map(
        &*ObjectMapper::new(),
        &fx("SkippedPromotedMap\\Source", &[]),
        to("SkippedPromotedMap\\SkippedTarget"),
    );
    assert_property("default", &target, "one");
}

#[rstest]
#[case::if_false("Source", "SkippedThenMappedReadonlyTarget")]
#[case::failing_condition("Source", "RejectedThenMappedReadonlyTarget")]
#[case::same_name_property("SkippedThenSameNameSource", "ReadonlyTarget")]
fn testSkippedMapKeepsTheValueOfALaterMapOfAReadonlyPromotedProperty(
    #[case] source: &str,
    #[case] target_class: &str,
) {
    let target = map(
        &*ObjectMapper::new(),
        &fx(&format!("SkippedPromotedMap\\{source}"), &[]),
        to(&format!("SkippedPromotedMap\\{target_class}")),
    );
    assert_property("one", &target, "value");
}

const GUARDED: &str = "TargetClassConstructorArgument\\GuardedTarget";
const ALLOWED: &str = "TargetClassConstructorArgument\\AllowedTarget";

#[rstest]
fn testTargetClassConditionAppliedToConstructorArguments(
    #[values(ObjectMapper::new(), mapper_with_accessor())] mapper: Arc<ObjectMapper>,
) {
    let source = || fx("TargetClassConstructorArgument\\Source", &[]);
    assert_property("default", &map(&*mapper, &source(), to(GUARDED)), "value");
    assert_property("source", &map(&*mapper, &source(), to(ALLOWED)), "value");
}

#[rstest]
fn testTargetClassConditionKeepsTheConstructorArgumentOfAnotherMapping(
    #[values(ObjectMapper::new(), mapper_with_accessor())] mapper: Arc<ObjectMapper>,
) {
    let source = || fx("TargetClassConstructorArgument\\PerTargetSource", &[]);
    assert_property("source", &map(&*mapper, &source(), to(ALLOWED)), "value");
    assert_property("SOURCE", &map(&*mapper, &source(), to(GUARDED)), "value");
}

#[rstest]
fn testUnmappedSourcePropertiesAreNotRead(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    READS.set(0);
    let source = fx("NestedMergeRead\\ExpensiveSource", &[]);
    let mapped = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_instance_of(&mapped, &fixture("NestedMergeRead\\Target"));
    assert_property("foo", &mapped, "label");
    assert_eq!(0, READS.get());
}

/// `new $class()` of `NestedMergeRead`.
fn merge_read(class: &str) -> Object {
    fx(&format!("NestedMergeRead\\{class}"), &[])
}

#[rstest]
fn testNestedMergeStillReadsPropertiesHoldingAMappedObject(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
    #[values("nullable", "union", "iface", "untyped")] property: &str,
) {
    let source = merge_read("NestedSource");
    set(&source, property, Value::Object(merge_read("Address")));
    let mapped = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_property("Dublin", &mapped, "city");
}

#[rstest]
fn testNestedMergeThroughSelfTypedProperty(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let nested = merge_read("NestedSource");
    set(&nested, "nullable", Value::Object(merge_read("Address")));
    let source = merge_read("ParentTypedSource");
    set(&source, "child", Value::Object(nested));
    let mapped = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_property("Dublin", &mapped, "city");
}

#[rstest]
#[case::object("object", "Address")]
#[case::mixed("mixed", "Address")]
#[case::concrete_class_holding_a_mapped_subclass("base", "SubAddress")]
#[case::mapped_to_an_interface_of_the_target("viaInterface", "InterfaceMapped")]
#[case::abstract_class("abstract", "DublinAddress")]
#[case::intersection("intersection", "Address")]
fn testNestedMergeThroughObjectMixedAbstractAndIntersectionTypes(
    #[case] property: &str,
    #[case] class: &str,
) {
    let source = merge_read("NestedSource");
    set(&source, property, Value::Object(merge_read(class)));
    let mapped = map(&*mapper_with_accessor(), &source, Target::None);
    assert_property("Dublin", &mapped, "city");
}

#[test]
fn testNestedMergeThroughParentTypedProperty() {
    let inner = merge_read("NestedSource");
    set(&inner, "nullable", Value::Object(merge_read("Address")));
    let source = merge_read("ParentTypedSource");
    set(&source, "parentValue", Value::Object(inner));
    let mapped = map(&*mapper_with_accessor(), &source, Target::None);
    assert_property("Dublin", &mapped, "city");
}

#[rstest]
fn testNestedMergeWithReverseClassMapOnUnattributedClasses(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let source = merge_read("ReverseSource");
    set(&source, "nested", Value::Object(merge_read("Plain")));
    let mapper = class_map_mapper(
        &[
            (
                "NestedMergeRead\\ReverseSource",
                &["NestedMergeRead\\Target"],
            ),
            ("NestedMergeRead\\Plain", &["NestedMergeRead\\Target"]),
        ],
        accessor,
    );
    assert_property("Paris", &map(&*mapper, &source, Target::None), "city");
}

#[test]
fn testUnmappedSourcePropertiesAreReadOnlyForTheMatchingTarget() {
    READS.set(0);
    let mapper = mapper_with_accessor();
    map(&*mapper, &merge_read("ExpensiveSource"), Target::None);
    map(&*mapper, &merge_read("ExpensiveSource"), Target::None);
    assert_eq!(0, READS.get());

    let other = to("NestedMergeRead\\Other");
    map(&*mapper, &merge_read("ExpensiveSource"), other);
    assert!(READS.get() > 0);

    READS.set(0);
    map(&*mapper, &merge_read("ExpensiveSource"), Target::None);
    assert_eq!(0, READS.get());
}

#[rstest]
fn testNestedMergeThroughHookedProperty(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let source = merge_read("HookSource");
    let mapped = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_property("Dublin", &mapped, "city");
}

#[test]
fn testNestedMergeOfAnObjectThatAPreviousPropertyMapsToAnotherClass() {
    let source = fx("NestedMergeMultiTarget\\OrderSource", &[]);
    let address = Value::Object(fx("NestedMergeMultiTarget\\AddressSource", &[]));
    set(&source, "billing", address.clone());
    set(&source, "details", address);
    let order = map(&*ObjectMapper::new(), &source, Target::None);
    assert_property("Paris", &child(&order, "billing"), "city");
    assert_property("Paris", &order, "city");
}

#[test]
fn testNestedMergeOfAnObjectReferencingTheSourceIntoALazyTarget() {
    let source = fx("NestedMergeMultiTarget\\OrderSource", &[]);
    let details = fx("NestedMergeMultiTarget\\AddressSource", &[]);
    set(&details, "order", Value::Object(source.clone()));
    set(&source, "details", Value::Object(details));
    let class = fixture("NestedMergeMultiTarget\\Order");
    let target = php::new_lazy_ghost(&class, Box::new(|_| Ok(()))).unwrap();
    let order = map(&*ObjectMapper::new(), &source, Target::Object(target));
    assert_property("Paris", &order, "city");
}

/// `new $class()` of `NestedMergeConstructor`.
fn merge_constructor(class: &str) -> Object {
    fx(&format!("NestedMergeConstructor\\{class}"), &[])
}

#[rstest]
fn testNestedMergeKeepsTheConstructorPropertiesTheSourceDoesNotGive(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let mapper = reflection_mapper(accessor);
    let delivery = map(&*mapper, &merge_constructor("DeliverySource"), Target::None);
    assert_property("42", &delivery, "number");
    assert_property("Paris", &delivery, "city");
    assert_property("75001", &delivery, "zip");
    assert_property("FR", &delivery, "country");
    for source in ["DeliveryWithCitySource", "RenamedCityDeliverySource"] {
        let delivery = map(&*mapper, &merge_constructor(source), Target::None);
        assert_property("Lyon", &delivery, "city");
    }
}

#[rstest]
fn testNestedMergeIntoALazyTargetKeepsTheConstructorPropertiesTheSourceDoesNotGive(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let source = merge_constructor("DeliveryWrapperSource");
    let wrapper = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_property("Paris", &child(&wrapper, "delivery"), "city");
}

#[rstest]
fn testNestedMergeGivesItsValueToARequiredConstructorParameter(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let source = merge_constructor("RequiredCityDeliverySource");
    let delivery = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_property("42", &delivery, "number");
    assert_property("Paris", &delivery, "city");
}

#[rstest]
fn testNestedMergeGivesItsValueToAConstructorPropertyThatTheSourceRejects(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let source = merge_constructor("RejectedCityDeliverySource");
    let delivery = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_property("Paris", &delivery, "city");
}

#[test]
fn testNestedMergeKeepsAPrivateConstructorPropertyOfAParentClass() {
    let source = merge_constructor("ChildDeliverySource");
    let delivery = map(&*mapper_with_accessor(), &source, Target::None);
    assert_same(&s("Paris"), &call(&delivery, "getCity", &[]));
    assert_property("75001", &delivery, "zip");
}

#[rstest]
fn testNestedMergeKeepsAPromotedPropertyWithAGetHook(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let source = merge_constructor("GetHookDeliverySource");
    let delivery = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_property("City of Paris", &delivery, "city");
}

#[rstest]
fn testNestedMergeLeavesTheConstructorParametersThatAreNotPromotedToTheConstructor(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let source = merge_constructor("ScheduleSource");
    let schedule = map(&*reflection_mapper(accessor), &source, Target::None);
    assert_eq!("2026-01-01", date_text(&get(&schedule, "startsAt")));
}

#[rstest]
fn testNestedMergeLeavesAPromotedPropertyWithASetHookToTheConstructor(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let mapper = reflection_mapper(accessor);
    for (source, target) in [
        ("SetHookDeliverySource", Target::None),
        (
            "DeliverySource",
            to("NestedMergeConstructor\\RedeclaredSetHookDelivery"),
        ),
    ] {
        let delivery = map(&*mapper, &merge_constructor(source), target);
        assert_property("", &delivery, "city");
        assert_property("75001", &delivery, "zip");
    }
}

#[rstest]
fn testUnattributedSourceIgnoresPrivatePropertiesOfTheTargetParent(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    declare();
    let name = anonymous(2471);
    let parent = fixture("NestedMergeRead\\WithPrivateProperty");
    let mut info = ClassInfo::new(&name);
    info.parent_private_properties = php::class(&parent)
        .expect("a fixture")
        .info
        .properties
        .clone();
    info.parents = vec![parent];
    info.properties = vec![property_info(
        &name,
        "city",
        Visibility::Public,
        Some("string"),
        None,
    )];
    define(UserClass::new(info));
    let mapped = map(
        &*reflection_mapper(accessor),
        &merge_read("Plain"),
        Target::Object(new(&name, &[])),
    );
    assert_property("Paris", &mapped, "city");
}

#[test]
fn testTrueConditionMapsUnconditionally() {
    let source = fx("TrueCondition\\Source", &[]);
    let target = map(&*ObjectMapper::new(), &source, Target::None);
    assert_instance_of(&target, &fixture("TrueCondition\\Target"));
    assert_property("test", &target, "name");
}

const SETTER_CHILD: &str = "PrivateParentProperty\\SetterChildEntity";

#[test]
fn testMapsToPrivatePropertyOfParentClassWithPropertyAccessor() {
    let mapper = mapper_with_accessor();
    for (source, target) in [
        ("StatusSource", to(SETTER_CHILD)),
        ("MappedStatusSource", Target::None),
    ] {
        let source = fx(&format!("PrivateParentProperty\\{source}"), &[]);
        let entity = map(&*mapper, &source, target);
        assert_same(&s("inactive"), &call(&entity, "getStatus", &[]));
    }
}

#[test]
fn testPrivatePropertyOfParentClassWrittenBySetterRequiresAPropertyAccessor() {
    let source = fx("PrivateParentProperty\\StatusSource", &[]);
    expect_error(
        ObjectMapper::new().map(&source, to(SETTER_CHILD)),
        LOGIC_EXCEPTION,
        &format!(
            "The \"{}::$status\" property can only be written with \"setStatus()\", which requires a property accessor.",
            fixture(SETTER_CHILD)
        ),
    );
}

#[test]
fn testMapsNestedObjectToPrivatePromotedPropertyOfParentConstructor() {
    let entity = new_named(
        &fixture("PrivateParentProperty\\ChildEntity"),
        &[("id", Value::Int(42)), ("name", s("Test"))],
    );
    let source = fx(
        "PrivateParentProperty\\PromotedEntitySource",
        &[Value::Object(entity)],
    );
    let target = map(
        &*ObjectMapper::new(),
        &source,
        to("PrivateParentProperty\\PromotedChildEntity"),
    );
    let entity = obj(&call(&target, "getEntity", &[]));
    assert_instance_of(&entity, &fixture("PrivateParentProperty\\ChildEntityDto"));
    assert_property("Test", &entity, "name");
}

const PARCEL: &str = "ClassMap\\Parcel";

#[test]
fn testClassMapDoesNotApplyToAnotherTargetOfItsSource() {
    let mapper = class_map_mapper(&[(PARCEL, &["ClassMap\\ParcelView"])], None);
    let view = map(&*mapper, &fx(PARCEL, &[]), Target::None);
    assert_property("fragile", &view, "name");

    let summary = map(&*mapper, &fx(PARCEL, &[]), to("ClassMap\\ParcelSummary"));
    assert_property(true, &summary, "created");
    assert_property("fragile", &summary, "title");
}

#[test]
fn testClassMapDoesNotApplyWhenItsSourceIsTheTarget() {
    let mapper = class_map_mapper(&[(PARCEL, &["ClassMap\\ParcelView"])], None);
    let data = std_object(&[("label", s("urgent"))]);
    let parcel = map(&*mapper, &data, to(PARCEL));
    assert_instance_of(&parcel, &fixture(PARCEL));
    assert_property("urgent", &parcel, "label");
}

#[test]
fn testAlreadyMappedObjectIsReusedAfterAPropertyMappedItToAnotherClass() {
    let source = fx("RecursionCacheMultiTarget\\NodeSource", &[]);
    let node = fx("RecursionCacheMultiTarget\\NodeChildSource", &[]);
    set(&node, "parentSummary", Value::Object(source.clone()));
    set(&node, "parent", Value::Object(source.clone()));
    set(&source, "child", Value::Object(node));
    let mapped = map(
        &*ObjectMapper::new(),
        &source,
        to("RecursionCacheMultiTarget\\NodeTarget"),
    );
    let node = child(&mapped, "child");
    assert_property("root", &child(&node, "parentSummary"), "name");
    assert!(is_same(&mapped, &child(&node, "parent")));
}

#[test]
fn testTargetPropertyMapThatRenamesThePropertyDoesNotDropTheValueMappedToIt() {
    let mapper = ObjectMapper::new();
    let target = map(
        &*mapper,
        &fx("OutgoingRename\\Source", &[]),
        to("OutgoingRename\\Target"),
    );
    assert_property("john", &target, "firstName");
    assert_property("john", &map(&*mapper, &target, Target::None), "name");
}

#[test]
fn testPropertyMetadataDoesNotLeakIntoAClassWhoseNameStartsWithTheSameClass() {
    let mapper = ObjectMapper::new();
    let foo = fx("CacheKeyCollision\\Foo", &[]);
    let target = map(&*mapper, &foo, to("CacheKeyCollision\\Target"));
    assert_property("foo", &target, "name");
    let foobar = fx("CacheKeyCollision\\Foobar", &[]);
    assert_property("foobar", &map(&*mapper, &foobar, Target::None), "name");
}

const REPEATED_SOURCE: &str = "RepeatedMap\\Source";

/// The `$profile` of `new Source()` mapped to `RepeatedMap\\$class`.
fn repeated_profile(mapper: &ObjectMapper, class: &str) -> Object {
    let target = map(
        mapper,
        &fx(REPEATED_SOURCE, &[]),
        to(&format!("RepeatedMap\\{class}")),
    );
    child(&target, "profile")
}

#[rstest]
fn testRepeatedMapsMergeTheirObjectsIntoTheSameProperty(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let profile = repeated_profile(&reflection_mapper(accessor), "Target");
    assert_property("Jane", &profile, "name");
    assert_property("jane@example.com", &profile, "email");
}

#[test]
fn testRepeatedMapsMergeThreeSources() {
    let profile = repeated_profile(&ObjectMapper::new(), "ThreeSourcesTarget");
    assert_property("Jane", &profile, "name");
    assert_property("jane@example.com", &profile, "email");
    assert_property("fr", &profile, "locale");
}

#[test]
fn testRepeatedMapSkippedByItsConditionDoesNotMerge() {
    let profile = repeated_profile(&ObjectMapper::new(), "SkippedTarget");
    assert_property("Jane", &profile, "name");
    assert_property(Value::Null, &profile, "email");
}

#[test]
fn testRepeatedMapsOfNonObjectValuesKeepTheLastOne() {
    let target = map(
        &*ObjectMapper::new(),
        &fx(REPEATED_SOURCE, &[]),
        to("RepeatedMap\\LastWinsTarget"),
    );
    assert_property("jdoe", &target, "username");
    assert_property(strings(&["admin"]), &target, "permissions");
}

#[test]
fn testRepeatedMapsMergeIntoAPromotedConstructorProperty() {
    let profile = repeated_profile(&ObjectMapper::new(), "PromotedTarget");
    assert_property("Jane", &profile, "name");
    assert_property("jane@example.com", &profile, "email");
}

#[test]
fn testRepeatedMapMergesTheObjectReturnedByItsTransform() {
    let profile = repeated_profile(&ObjectMapper::new(), "TransformTarget");
    assert_property("Jane", &profile, "name");
    assert_property("JANE@EXAMPLE.COM", &profile, "email");
}

#[test]
fn testRepeatedMapTransformReturningAnUnmappedObjectReplacesThePreviousOne() {
    let profile = repeated_profile(&ObjectMapper::new(), "ReplacingTransformTarget");
    assert_property(Value::Null, &profile, "name");
    assert_property("jane@example.com", &profile, "email");
}

#[test]
fn testRepeatedMapsMergeNestedObjects() {
    let profile = repeated_profile(&ObjectMapper::new(), "NestedTarget");
    assert_property("Jane", &profile, "name");
    let address = child(&profile, "address");
    assert_property("1 Main Street", &address, "street");
    assert_property("Lyon", &address, "city");
}

#[rstest]
fn testRepeatedMapsDoNotMergeIntoAnObjectWithReadonlyProperties(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let profile = repeated_profile(&reflection_mapper(accessor), "ReadonlyTarget");
    assert_property(Value::Null, &profile, "name");
    assert_property("jane@example.com", &profile, "email");
}

#[rstest]
fn testRepeatedMapsDoNotMergeIntoAnObjectWithInheritedPrivateReadonlyProperties(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let profile = repeated_profile(&reflection_mapper(accessor), "InheritedReadonlyTarget");
    assert_same(&Value::Null, &call(&profile, "getName", &[]));
    assert_same(&s("jane@example.com"), &call(&profile, "getEmail", &[]));
}

#[test]
fn testRepeatedMapsDoNotMergeIntoThePropertyValueOfAnExistingTarget() {
    let existing = fx("RepeatedMap\\Profile", &[]);
    set(&existing, "locale", "en");
    let target = fx("RepeatedMap\\Target", &[]);
    set(&target, "profile", Value::Object(existing.clone()));

    map(
        &*ObjectMapper::new(),
        &fx(REPEATED_SOURCE, &[]),
        Target::Object(target.clone()),
    );

    let profile = child(&target, "profile");
    assert!(!is_same(&existing, &profile));
    assert_property(Value::Null, &profile, "locale");
    assert_property("Jane", &profile, "name");
    assert_property("jane@example.com", &profile, "email");
}

#[test]
fn testRepeatedMapsDoNotMergeIntoAnObjectCopiedFromTheSource() {
    let source = fx(REPEATED_SOURCE, &[]);
    let current = fx("RepeatedMap\\Profile", &[]);
    set(&current, "name", "John");
    set(&source, "current", Value::Object(current.clone()));

    let target = map(
        &*ObjectMapper::new(),
        &source,
        to("RepeatedMap\\CopiedObjectTarget"),
    );

    let profile = child(&target, "profile");
    assert!(!is_same(&current, &profile));
    assert_property(Value::Null, &current, "email");
    assert_property("jane@example.com", &profile, "email");
}

#[test]
fn testRepeatedMapsResolveAReferenceToAPreviousSourceToTheMergedObject() {
    let source = fx(REPEATED_SOURCE, &[]);
    set(
        &child(&source, "contact"),
        "owner",
        get(&source, "identity"),
    );

    let target = map(&*ObjectMapper::new(), &source, to("RepeatedMap\\Target"));

    let profile = child(&target, "profile");
    assert_property("Jane", &profile, "name");
    assert_property(Value::Object(profile.clone()), &profile, "owner");
}

#[rstest]
fn testReadonlyTargetPropertiesAreSkipped(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let mapper = reflection_mapper(accessor);
    let class = "UnwritableTargetProperty\\ReadonlyPropertyTarget";
    let source = std_object(&[
        ("uninitialized", s("source")),
        ("initialized", s("source")),
        ("name", s("source")),
    ]);
    let target = map(&*mapper, &source, to(class));
    assert!(!php::is_initialized(&target, "uninitialized"));
    assert_property("target", &target, "initialized");
    assert_property("source", &target, "name");

    let target = map(&*mapper, &source, Target::Object(fx(class, &[])));
    assert_property("target", &target, "initialized");
    assert_property("source", &target, "name");
}

#[test]
fn testSetVisibilityOfTargetPropertiesIsHonored() {
    let names = [
        "privateSet",
        "protectedSet",
        "uninitialized",
        "initialized",
        "virtual",
    ];
    let source = std_object(&names.map(|name| (name, s("source"))));
    let target = map(
        &*ObjectMapper::new(),
        &source,
        to("UnwritableTargetProperty\\AsymmetricVisibilityTarget"),
    );
    for name in names {
        let expected = if name == "uninitialized" {
            "source"
        } else {
            "target"
        };
        assert_property(expected, &target, name);
    }
}

#[rstest]
#[case(Target::None)]
#[case(to("WriteOnlyVirtualProperty\\ConstructorTarget"))]
fn testWriteOnlyVirtualSourcePropertyIsSkippedWithoutPropertyAccessor(#[case] target: Target) {
    let source = fx("WriteOnlyVirtualProperty\\Source", &[]);
    let mapped = map(&*ObjectMapper::new(), &source, target);
    assert_property("none", &mapped, "nickname");
}

#[test]
fn testNestedTargetExtendingAnInternalClassIsMappedEagerly() {
    let source = fx("NestedLazyGhost\\ParentSource", &[]);
    let target = map(&*ObjectMapper::new(), &source, Target::None);
    let array_object = child(&target, "arrayObject");
    assert_instance_of(
        &array_object,
        &fixture("NestedLazyGhost\\ArrayObjectTarget"),
    );
    assert!(!php::is_uninitialized_lazy_object(&array_object));
    assert_property("array object", &array_object, "name");
    let std_class = child(&target, "stdClass");
    assert!(php::is_uninitialized_lazy_object(&std_class));
    assert_property("std class", &std_class, "name");
}

/// `new MemberSource($name)`.
fn member_source(name: &str) -> Object {
    fx("SharedReferences\\MemberSource", &[s(name)])
}

/// `new TeamSource('Admins')`.
fn team_source() -> Object {
    fx("SharedReferences\\TeamSource", &[s("Admins")])
}

fn objects(objects: &[&Object]) -> Value {
    Value::Array(PhpArray::list(
        objects.iter().map(|o| Value::Object((*o).clone())),
    ))
}

/// `$object->$name[$index]`.
#[track_caller]
fn item(object: &Object, name: &str, index: i64) -> Object {
    match get(object, name) {
        Value::Array(list) => obj(list.get(&Key::Int(index)).expect("an item")),
        other => panic!("{name} is an array: {other:?}"),
    }
}

#[test]
fn testNestedObjectReferencedTwiceIsMappedOnce() {
    let source = member_source("Ann");
    let team = Value::Object(team_source());
    set(&source, "mainTeam", team.clone());
    set(&source, "otherTeam", team);
    let member = map(&*ObjectMapper::new(), &source, Target::None);
    let team = child(&member, "mainTeam");
    assert!(is_same(&team, &child(&member, "otherTeam")));
    assert_property("Admins", &team, "name");
}

/// The source and the target of the two next tests, whose properties `$a`
/// and `$b` hold the same `InnerSource`.
fn shared_inner(lines: [u32; 2], b_map: &[(&str, Value)]) -> (Object, Target) {
    let class = |name: &str| fixture(&format!("NestedMultiTarget\\{name}"));
    let source = anonymous_object(
        lines[0],
        &[
            ("a", &class("InnerSource"), None, &[]),
            ("b", &class("InnerSource"), None, b_map),
        ],
    );
    let inner = value(&class("InnerSource"), &[]);
    set(&source, "a", inner.clone());
    set(&source, "b", inner);
    let target = anonymous_object(
        lines[1],
        &[
            ("a", &class("InnerTargetA"), None, &[]),
            ("b", &class("InnerTargetB"), None, &[]),
        ],
    );
    (source, Target::Object(target))
}

#[test]
fn testNestedObjectIsNotReusedForAPropertyOfAnotherClass() {
    let (source, target) = shared_inner([2982, 2988], &[]);
    let mapped = map(&*ObjectMapper::new(), &source, target);
    assert_property("inner-value", &child(&mapped, "a"), "value");
    assert_property("inner-value", &child(&mapped, "b"), "value");
}

#[test]
fn testTransformMappingAnAlreadyMappedObjectToAnotherClassGetsANewObject() {
    let transform = value(&fixture("NestedMultiTarget\\MapToInnerTargetB"), &[]);
    let (source, target) = shared_inner([3001, 3008], &[("transform", transform)]);
    let mapped = map(&*ObjectMapper::new(), &source, target);
    assert_property("inner-value", &child(&mapped, "a"), "value");
    assert_property("inner-value", &child(&mapped, "b"), "value");
}

#[test]
fn testCollectionReusesTheObjectsThatAreAlreadyMapped() {
    let source = member_source("Ann");
    let main_team = team_source();
    set(&source, "mainTeam", Value::Object(main_team.clone()));
    let teams = objects(&[&main_team, &team_source(), &main_team]);
    set(&source, "teams", teams);
    let member = map(&*ObjectMapper::new(), &source, Target::None);
    let main_team = child(&member, "mainTeam");
    assert!(is_same(&main_team, &item(&member, "teams", 0)));
    assert!(is_same(&main_team, &item(&member, "teams", 2)));
    assert!(!is_same(&main_team, &item(&member, "teams", 1)));
    assert_property("Admins", &item(&member, "teams", 1), "name");
}

#[test]
fn testCollectionsCanReferenceEachOther() {
    let (ann, bob) = (member_source("Ann"), member_source("Bob"));
    let team = team_source();
    set(&ann, "teams", objects(&[&team]));
    set(&bob, "teams", objects(&[&team]));
    set(&team, "members", objects(&[&ann, &bob]));
    let member = map(&*ObjectMapper::new(), &ann, Target::None);
    let team = item(&member, "teams", 0);
    assert_property("Admins", &team, "name");
    assert!(is_same(&member, &item(&team, "members", 0)));
    let bob = item(&team, "members", 1);
    assert_property("Bob", &bob, "name");
    assert!(is_same(&team, &item(&bob, "teams", 0)));
}

#[test]
fn testEachTargetGetsItsOwnInstanceOfTheObjectsCreatedInConstructorDefaults() {
    let mapper = ObjectMapper::new();
    let source = || fx("NewInInitializer\\OrderInput", &[]);
    let first = map(&*mapper, &source(), Target::None);
    let second = map(&*mapper, &source(), Target::None);

    assert!(!is_same(
        &child(&first, "options"),
        &child(&second, "options")
    ));
    let history = |order: &Object| {
        let Value::Array(history) = get(order, "history") else {
            panic!("no array");
        };
        obj(history.get(&Key::from("options")).expect("the options"))
    };
    assert!(!is_same(&history(&first), &history(&second)));
    assert_property(
        case("NewInInitializer\\OrderStatus", "Pending"),
        &second,
        "status",
    );
}

#[test]
fn testMappingTheSameSourceTwiceReturnsDifferentObjects() {
    let mapper = ObjectMapper::new();
    let source = member_source("Ann");
    let first = map(&*mapper, &source, Target::None);
    assert!(!is_same(&first, &map(&*mapper, &source, Target::None)));
}

/// `(object) ['name' => 'Keyboard']`.
fn keyboard() -> Object {
    std_object(&[("name", s("Keyboard"))])
}

#[test]
fn testPropertyWrittenBySetterRequiresAPropertyAccessor() {
    let activity = "WriteBySetter\\Activity";
    let message = format!(
        "The \"{}::$name\" property can only be written with \"setName()\", which requires a property accessor. Pass a property accessor to the object mapper, or enable \"property_access\" in your configuration.",
        fixture(activity)
    );
    // providePropertyWrittenBySetter()
    for (source, target) in [
        (keyboard(), to(activity)),
        (keyboard(), Target::Object(fx(activity, &[]))),
        (fx("WriteBySetter\\ActivityInput", &[]), Target::None),
        (fx("WriteBySetter\\RenamedActivityInput", &[]), Target::None),
    ] {
        expect_error(
            ObjectMapper::new().map(&source, target),
            LOGIC_EXCEPTION,
            &message,
        );
    }
}

#[test]
fn testPrivateSetPropertyWrittenBySetterRequiresAPropertyAccessor() {
    let activity = "WriteBySetter\\PrivateSetActivity";
    expect_error(
        ObjectMapper::new().map(&keyboard(), to(activity)),
        LOGIC_EXCEPTION,
        &format!(
            "The \"{}::$name\" property can only be written with \"setName()\", which requires a property accessor.",
            fixture(activity)
        ),
    );
}

#[rstest]
fn testPrivatePropertyWithoutSetterIsSkipped(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let activity = map(
        &*reflection_mapper(accessor),
        &std_object(&[("id", Value::Int(42))]),
        to("WriteBySetter\\Activity"),
    );
    assert_same(&Value::Null, &call(&activity, "getId", &[]));
}

#[test]
fn testPropertyWrittenBySetterIsPassedToTheConstructorWithoutPropertyAccessor() {
    let activity = map(
        &*ObjectMapper::new(),
        &keyboard(),
        to("WriteBySetter\\PromotedActivity"),
    );
    assert_same(&s("Keyboard"), &call(&activity, "getName", &[]));
}

const PLAIN_TARGET: &str = "DirectAccess\\PlainTarget";

/// The `#[Map(target: PlainTarget::class)]` of a class.
fn plain_target_map() -> Attributes {
    let mut arguments = PhpArray::new();
    arguments.insert("target", s(&fixture(PLAIN_TARGET)));
    Attributes {
        class: vec![Attribute::new(map::CLASS, arguments)],
        ..Attributes::default()
    }
}

/// A virtual property with a hook.
fn virtual_property(class: &str, name: &str, ty: &str, hooks: Hooks) -> PropertyInfo {
    PropertyInfo {
        kind: PropertyKind::Virtual,
        hooks,
        ..property_info(class, name, Visibility::Public, Some(ty), None)
    }
}

#[rstest]
fn testVirtualHookedSourcePropertiesAreMapped(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let mapper = reflection_mapper(accessor);
    let null = || Body::rust(|_, _| Ok(Value::Null));

    let name = anonymous(3319);
    let mut info = ClassInfo::new(&name);
    info.properties = vec![
        property_info(
            &name,
            "first",
            Visibility::Public,
            Some("string"),
            Some(s("Jane")),
        ),
        property_info(
            &name,
            "last",
            Visibility::Public,
            Some("string"),
            Some(s("Doe")),
        ),
        virtual_property(&name, "name", "string", Hooks::Get),
        virtual_property(&name, "nickname", "?string", Hooks::Get),
    ];
    define(
        UserClass::new(info)
            .attributes(plain_target_map())
            .hook(
                "name",
                false,
                Body::rust(|this, _| {
                    let part = |name: &str| {
                        this.get(name).map(|v| {
                            v.to_php_string()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned()
                        })
                    };
                    Ok(Value::string(format!(
                        "{} {}",
                        part("first")?,
                        part("last")?
                    )))
                }),
            )
            .hook("nickname", false, null()),
    );
    let mapped = map(&*mapper, &new(&name, &[]), Target::None);
    assert_instance_of(&mapped, &fixture(PLAIN_TARGET));
    assert_property("Jane Doe", &mapped, "name");
    assert_property(Value::Null, &mapped, "nickname");

    let name = anonymous(3335);
    let mut info = ClassInfo::new(&name);
    info.properties = vec![virtual_property(&name, "nickname", "?string", Hooks::Get)];
    define(UserClass::new(info).hook("nickname", false, null()));
    let mapped = map(&*mapper, &new(&name, &[]), to(PLAIN_TARGET));
    assert_property(Value::Null, &mapped, "nickname");
}

#[test]
fn testWriteOnlyVirtualHookedSourcePropertyIsSkippedWithoutPropertyAccessor() {
    let name = anonymous(3346);
    let mut info = ClassInfo::new(&name);
    info.properties = vec![
        property_info(
            &name,
            "backing",
            Visibility::Private,
            Some("string"),
            Some(s("")),
        ),
        virtual_property(&name, "nickname", "?string", Hooks::Set),
    ];
    define(UserClass::new(info).attributes(plain_target_map()).hook(
        "nickname",
        true,
        Body::rust(|this, arguments| {
            let value = arguments.first().filter(|value| !value.is_null());
            this.set(
                "backing",
                value.cloned().unwrap_or_else(|| Value::string("")),
            )?;
            Ok(Value::Null)
        }),
    ));
    let mapped = map(&*ObjectMapper::new(), &new(&name, &[]), Target::None);
    assert_property("none", &mapped, "nickname");
}

/// `new class(['item']) extends \\ArrayObject { ... }`.
fn array_object(name: &str, properties: &[(&str, &str, Option<Value>)], mapped: bool) -> Object {
    declare();
    let parent = php::class_info("ArrayObject").expect("ArrayObject");
    let mut info = ClassInfo::new(name).extends(&parent);
    info.properties
        .extend(properties.iter().map(|(p, ty, default)| {
            property_info(name, p, Visibility::Public, Some(ty), default.clone())
        }));
    let class = UserClass::new(info);
    define(if mapped {
        class.attributes(plain_target_map())
    } else {
        class
    });
    new(name, &[strings(&["item"])])
}

#[rstest]
fn testArrayObjectSubclassPropertiesAreMapped(
    #[values(Some(accessor()), None)] accessor: Option<PropertyAccessor>,
) {
    let mapper = reflection_mapper(accessor);
    let nickname = ("nickname", "?string", Some(Value::Null));

    let source = array_object(
        &anonymous(3363),
        &[
            ("name", "string", Some(s("alice"))),
            nickname.clone(),
            ("count", "int", None),
        ],
        true,
    );
    let mapped = map(&*mapper, &source, Target::None);
    assert_instance_of(&mapped, &fixture(PLAIN_TARGET));
    assert_property("alice", &mapped, "name");
    assert_property(Value::Null, &mapped, "nickname");
    assert_property(7, &mapped, "count");

    let source = array_object(&anonymous(3375), &[nickname], false);
    let mapped = map(&*mapper, &source, to(PLAIN_TARGET));
    assert_property(Value::Null, &mapped, "nickname");
}
