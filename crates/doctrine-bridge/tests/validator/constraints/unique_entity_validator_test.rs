//! Port of Symfony\Bridge\Doctrine\Tests\Validator\Constraints\UniqueEntityValidatorTest.
//!
//! `createValidator()` is a `fn` pointer here, so the registry it takes
//! is the test thread's (`REGISTRY`). The ORM's default repository factory
//! keeps one repository per entity manager and class, as upstream's
//! `TestRepositoryFactory` does. `SingleIntIdEntityRepository::$result` is
//! kept by repository (`RESULTS`), and its `findByCustom()` is a
//! registered repository method.
//!
//! Upstream: symfony/doctrine-bridge Tests/Validator/Constraints/UniqueEntityValidatorTest.php

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, Once};

use php2rs_compatibility_tools::value::iteration::PhpIterator;
use php2rs_compatibility_tools::value::object::ArrayIterator;
use php2rs_compatibility_tools::value::{
    Object, PhpArray, PhpObject, PhpString, Thrown, Value, php_array,
};
use php2rs_rustfony_doctrine_bridge::validator::constraints::{
    UniqueEntity, UniqueEntityValidator,
};
use php2rust_doctrine_collections::reflection;
use php2rust_doctrine_dbal::exception::Exception;
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::types::{ConversionError, Type, TypeArgument, add_type, has_type};
use php2rust_doctrine_orm::collection_object::{ArrayCollectionObject, downcast};
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::entity_repository::{EntityRepository, register_repository_method};
use php2rust_doctrine_orm::object::EntityObject;
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_orm::tools::SchemaTool;
use php2rust_doctrine_persistence::{ManagerRegistry, ObjectManager};
use rstest::{fixture, rstest};
use symfony_uid::Uuid;
use symfony_uid::value::{Uid, UidValue};
use symfony_validator::constraint_validator_factory::ConstraintValidatorRef;
use symfony_validator::exception::Error;
use symfony_validator::test::ConstraintValidatorTestCase;

use crate::doctrine_test_helper::{FIXTURES, create_test_entity_manager, fixture};
use crate::mocks::StubRegistry;

const EM_NAME: &str = "foo";

const NOT_UNIQUE_ERROR: &str = UniqueEntity::NOT_UNIQUE_ERROR;

const CONSTRAINT_DEFINITION: &str =
    "Symfony\\Component\\Validator\\Exception\\ConstraintDefinitionException";

thread_local! {
    /// `$this->registry`.
    static REGISTRY: RefCell<Option<Arc<dyn ManagerRegistry>>> = const { RefCell::new(None) };
}

/// `SingleIntIdEntityRepository::$result`, by repository address.
static RESULTS: LazyLock<Mutex<HashMap<usize, Value>>> = LazyLock::new(Mutex::default);

fn class(short: &str) -> String {
    format!("{FIXTURES}{short}")
}

/// `createValidator()`.
fn create_validator() -> ConstraintValidatorRef {
    let registry = REGISTRY.with(|registry| registry.borrow().clone()).unwrap();
    Arc::new(UniqueEntityValidator::new(registry))
}

/// `SingleIntIdEntityRepository::findByCustom()`: `$this->result`.
fn find_by_custom(
    repository: &EntityRepository,
    _arguments: Vec<Value>,
) -> std::pin::Pin<Box<dyn Future<Output = Result<Value, Thrown>> + Send + '_>> {
    let key = std::ptr::from_ref(repository) as usize;
    Box::pin(async move {
        Ok(RESULTS
            .lock()
            .unwrap()
            .get(&key)
            .cloned()
            .unwrap_or_default())
    })
}

/// `StringWrapperType extends StringType`: `StringWrapper` objects as
/// their string.
#[derive(Debug)]
struct StringWrapperType;

impl Type for StringWrapperType {
    fn class(&self) -> &'static str {
        "Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\Type\\StringWrapperType"
    }

    fn convert_to_database_value(
        &self,
        value: &Value,
        _platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        Ok(match value.as_object() {
            Some(object) if object.instance_of(&class("Type\\StringWrapper")) => {
                reflection::raw_property(&**object, "string")
                    .unwrap()
                    .map_err(ConversionError::Thrown)?
            }
            _ => Value::Null,
        })
    }

    fn convert_to_php_value(
        &self,
        value: &Value,
        _platform: &dyn AbstractPlatform,
    ) -> Result<Value, ConversionError> {
        Ok(string_wrapper(value.clone()))
    }

    fn get_sql_declaration(
        &self,
        column: &PhpArray,
        platform: &dyn AbstractPlatform,
    ) -> Result<PhpString, Exception> {
        platform.get_string_type_declaration_sql(column)
    }
}

/// `new StringWrapper($string)`.
fn string_wrapper(string: Value) -> Value {
    Value::Object(fixture("Type\\StringWrapper", &[("string", string)]))
}

struct Case {
    em: Arc<EntityManager>,
    test: ConstraintValidatorTestCase,
}

/// `setUp()`.
#[fixture]
fn case() -> Case {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        if !has_type("string_wrapper") {
            add_type(
                "string_wrapper",
                TypeArgument::Instance(Arc::new(StringWrapperType)),
            )
            .unwrap();
        }
        register_repository_method(
            &class("SingleIntIdEntityRepository"),
            "findByCustom",
            find_by_custom,
        );
    });
    let em = create_test_entity_manager(None);
    set_registry(registry(Some(&em), None));
    let classes: Vec<_> = [
        "SingleIntIdEntity",
        "SingleIntIdWithPrivateNameEntity",
        "SingleIntIdNoToStringEntity",
        "DoubleNameEntity",
        "DoubleNullableNameEntity",
        "CompositeIntIdEntity",
        "AssociationEntity",
        "AssociationEntity2",
        "Person",
        "Employee",
        "CompositeObjectNoToStringIdEntity",
        "SingleIntIdStringWrapperNameEntity",
        "UserUuidNameEntity",
        "ToManyEntity",
        "ToOneEntity",
    ]
    .iter()
    .map(|short| em.get_class_metadata(&class(short)).unwrap())
    .collect();
    let tool = SchemaTool::new(&(Arc::clone(&em) as Arc<dyn EntityManagerInterface>));
    run_now(tool.create_schema(&classes)).unwrap();
    Case {
        em,
        test: ConstraintValidatorTestCase::new(create_validator),
    }
}

/// `createRegistryMock($em)`: `getManager()` gives `em` (or throws an
/// `InvalidArgumentException`), `getManagerForClass()` gives
/// `manager_for_class` (`null` by default).
fn registry(
    em: Option<&Arc<EntityManager>>,
    manager_for_class: Option<&Arc<EntityManager>>,
) -> StubRegistry {
    let manager = |em: &Arc<EntityManager>| -> Arc<dyn ObjectManager> { em.clone() };
    StubRegistry {
        managers: em.map_or_else(Vec::new, |em| vec![(EM_NAME.to_owned(), manager(em))]),
        manager_for_class: manager_for_class.map(manager),
        ..StubRegistry::default()
    }
}

/// `$this->registry = $registry`; the next `createValidator()` takes it.
fn set_registry(registry: StubRegistry) {
    REGISTRY.with(|current| *current.borrow_mut() = Some(Arc::new(registry)));
}

impl Case {
    /// `$this->validator = $this->createValidator()` with `registry`.
    fn with_registry(&mut self, registry: StubRegistry) {
        set_registry(registry);
        self.test.validator = create_validator();
    }

    fn persist(&self, entities: &[&Object]) {
        for entity in entities {
            self.em.persist(entity).unwrap();
        }
        run_now(self.em.flush()).unwrap();
    }

    fn validate(&mut self, value: &Object, constraint: &UniqueEntity) -> Result<(), Error> {
        self.test
            .validate(&Value::Object(Arc::clone(value)), constraint)
    }

    /// `$this->em->getRepository(SingleIntIdEntity::class)->result = $result`.
    fn set_result(&self, result: Value) {
        let repository = self.em.get_repository(&class("SingleIntIdEntity")).unwrap();
        RESULTS
            .lock()
            .unwrap()
            .insert(Arc::as_ptr(&repository) as usize, result);
    }
}

/// `new UniqueEntity(message: 'myMessage', fields: $fields, em: 'foo')`.
fn constraint(fields: Value) -> UniqueEntity {
    UniqueEntity {
        message: "myMessage".to_owned(),
        em: Some(EM_NAME.to_owned()),
        ..UniqueEntity::new(fields)
    }
}

fn fields(names: &[&str]) -> Value {
    Value::Array(PhpArray::list(names.iter().map(|name| Value::from(*name))))
}

fn string_or_null(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

/// `new SingleIntIdEntity($id, $name)`.
fn single(id: i64, name: Option<&str>) -> Object {
    fixture(
        "SingleIntIdEntity",
        &[("id", Value::Int(id)), ("name", string_or_null(name))],
    )
}

/// `new $class($id, $name, $name2)` of `DoubleNameEntity` or
/// `DoubleNullableNameEntity`.
fn double(short: &str, id: i64, name: Option<&str>, name2: Option<&str>) -> Object {
    fixture(
        short,
        &[
            ("id", Value::Int(id)),
            ("name", string_or_null(name)),
            ("name2", string_or_null(name2)),
        ],
    )
}

fn no_to_string(id: i64, name: &str) -> Object {
    fixture(
        "SingleIntIdNoToStringEntity",
        &[("id", Value::Int(id)), ("name", Value::from(name))],
    )
}

fn person(short: &str, id: i64, name: &str) -> Object {
    fixture(
        short,
        &[("id", Value::Int(id)), ("name", Value::from(name))],
    )
}

/// `new $class()` with `$single`.
fn association(short: &str, single: &Object) -> Object {
    fixture(short, &[("single", Value::Object(Arc::clone(single)))])
}

fn composite_object(one: &Object, two: &Object) -> Object {
    fixture(
        "CompositeObjectNoToStringIdEntity",
        &[
            ("objectOne", Value::Object(Arc::clone(one))),
            ("objectTwo", Value::Object(Arc::clone(two))),
        ],
    )
}

fn object(entity: &Object) -> Value {
    Value::Object(Arc::clone(entity))
}

fn list(entities: &[&Object]) -> Value {
    Value::Array(PhpArray::list(entities.iter().map(|e| object(e))))
}

/// The exception's class and whether its message contains `message`.
#[track_caller]
fn assert_definition_error(result: Result<(), Error>, message: &str) {
    let error = result.expect_err("a ConstraintDefinitionException");
    assert!(
        error.is_a(CONSTRAINT_DEFINITION) && error.message.contains(message),
        "{error:?}"
    );
}

/// This is a functional test as there is a large integration necessary
/// to get the validator working.
#[rstest]
#[case::testValidateUniqueness()]
#[case::testValidateUniquenessCause()]
fn validate_uniqueness(mut case: Case) {
    let constraint = constraint(fields(&["name"]));

    let entity1 = single(1, Some("Foo"));
    let entity2 = single(2, Some("Foo"));

    case.validate(&entity1, &constraint).unwrap();

    case.test.assert_no_violation();

    case.persist(&[&entity1]);

    case.validate(&entity1, &constraint).unwrap();

    case.test.assert_no_violation();

    case.validate(&entity2, &constraint).unwrap();

    case.test
        .build_violation("myMessage")
        .at_path("property.path.name")
        .set_parameter("{{ value }}", "\"Foo\"")
        .set_invalid_value(object(&entity2))
        .set_cause(list(&[&entity1]))
        .set_code(NOT_UNIQUE_ERROR)
        .assert_raised();
}

#[rstest]
fn testValidateEntityWithPrivatePropertyAndProxyObject(mut case: Case) {
    let entity = fixture(
        "SingleIntIdWithPrivateNameEntity",
        &[("id", Value::Int(1)), ("name", Value::from("Foo"))],
    );
    case.persist(&[&entity]);

    case.em.clear().unwrap();

    // this will load a proxy object
    let entity = run_now(
        case.em
            .get_reference(&class("SingleIntIdWithPrivateNameEntity"), Value::Int(1)),
    )
    .unwrap()
    .unwrap();

    case.validate(
        &entity,
        &UniqueEntity {
            em: Some(EM_NAME.to_owned()),
            ..UniqueEntity::new(fields(&["name"]))
        },
    )
    .unwrap();

    case.test.assert_no_violation();
}

#[rstest]
fn testValidateCustomErrorPath(mut case: Case) {
    let entity1 = single(1, Some("Foo"));
    let entity2 = single(2, Some("Foo"));

    case.persist(&[&entity1]);

    case.validate(
        &entity2,
        &UniqueEntity {
            error_path: Some("bar".to_owned()),
            ..constraint(fields(&["name"]))
        },
    )
    .unwrap();

    case.test
        .build_violation("myMessage")
        .at_path("property.path.bar")
        .set_parameter("{{ value }}", "\"Foo\"")
        .set_invalid_value(object(&entity2))
        .set_cause(list(&[&entity1]))
        .set_code(NOT_UNIQUE_ERROR)
        .assert_raised();
}

#[rstest]
fn testValidateUniquenessWithNull(mut case: Case) {
    let entity1 = single(1, None);
    let entity2 = single(2, None);

    case.persist(&[&entity1, &entity2]);

    case.validate(&entity1, &constraint(fields(&["name"])))
        .unwrap();

    case.test.assert_no_violation();
}

/// `provideConstraintsWithIgnoreNullDisabled()`,
/// `provideConstraintsWithIgnoreNullEnabled()` and
/// `provideConstraintsWithIgnoreNullEnabledOnFirstField()`.
fn name_name2(ignore_null: Value) -> UniqueEntity {
    UniqueEntity {
        ignore_null,
        ..constraint(fields(&["name", "name2"]))
    }
}

#[rstest]
#[case::named_arguments(Value::Bool(false))]
#[case::named_arguments_name_field(Value::from("name"))]
fn testValidateUniquenessWithIgnoreNullDisableOnSecondField(
    mut case: Case,
    #[case] ignore_null: Value,
) {
    let constraint = name_name2(ignore_null);
    let entity1 = double("DoubleNameEntity", 1, Some("Foo"), None);
    let entity2 = double("DoubleNameEntity", 2, Some("Foo"), None);

    case.validate(&entity1, &constraint).unwrap();

    case.test.assert_no_violation();

    case.persist(&[&entity1]);

    case.validate(&entity1, &constraint).unwrap();

    case.test.assert_no_violation();

    case.validate(&entity2, &constraint).unwrap();

    case.test
        .build_violation("myMessage")
        .at_path("property.path.name")
        .set_parameter("{{ value }}", "\"Foo\"")
        .set_invalid_value("Foo")
        .set_cause(list(&[&entity1]))
        .set_code(NOT_UNIQUE_ERROR)
        .assert_raised();
}

#[rstest]
#[case::named_arguments(Value::Bool(true))]
fn testAllConfiguredFieldsAreCheckedOfBeingMappedByDoctrineWithIgnoreNullEnabled(
    mut case: Case,
    #[case] ignore_null: Value,
) {
    let entity1 = single(1, None);

    assert_definition_error(case.validate(&entity1, &name_name2(ignore_null)), "");
}

#[rstest]
#[case::named_arguments(Value::Bool(true))]
#[case::named_arguments_name_field(Value::from("name"))]
fn testNoValidationIfFirstFieldIsNullAndNullValuesAreIgnored(
    mut case: Case,
    #[case] ignore_null: Value,
) {
    let constraint = name_name2(ignore_null);
    let entity1 = double("DoubleNullableNameEntity", 1, None, Some("Foo"));
    let entity2 = double("DoubleNullableNameEntity", 2, None, Some("Foo"));

    case.validate(&entity1, &constraint).unwrap();

    case.test.assert_no_violation();

    case.persist(&[&entity1]);

    case.validate(&entity1, &constraint).unwrap();

    case.test.assert_no_violation();

    case.validate(&entity2, &constraint).unwrap();

    case.test.assert_no_violation();
}

#[rstest]
fn testValidateUniquenessWithValidCustomErrorPath(mut case: Case) {
    let constraint = UniqueEntity {
        error_path: Some("name2".to_owned()),
        ..constraint(fields(&["name", "name2"]))
    };

    let entity1 = double("DoubleNameEntity", 1, Some("Foo"), Some("Bar"));
    let entity2 = double("DoubleNameEntity", 2, Some("Foo"), Some("Bar"));

    case.validate(&entity1, &constraint).unwrap();

    case.test.assert_no_violation();

    case.persist(&[&entity1]);

    case.validate(&entity1, &constraint).unwrap();

    case.test.assert_no_violation();

    case.validate(&entity2, &constraint).unwrap();

    case.test
        .build_violation("myMessage")
        .at_path("property.path.name2")
        .set_parameter("{{ value }}", "\"Bar\"")
        .set_invalid_value("Bar")
        .set_cause(list(&[&entity1]))
        .set_code(NOT_UNIQUE_ERROR)
        .assert_raised();
}

/// `new UniqueEntity(message: 'myMessage', fields: ['name'], em: 'foo',
/// repositoryMethod: 'findByCustom')`.
fn find_by_custom_constraint(names: &[&str]) -> UniqueEntity {
    UniqueEntity {
        repository_method: "findByCustom".to_owned(),
        ..constraint(fields(names))
    }
}

#[rstest]
fn testValidateUniquenessUsingCustomRepositoryMethod(mut case: Case) {
    case.set_result(Value::Array(PhpArray::new()));

    let entity1 = single(1, Some("foo"));

    case.validate(&entity1, &find_by_custom_constraint(&["name"]))
        .unwrap();

    case.test.assert_no_violation();
}

#[rstest]
fn testValidateUniquenessWithUnrewoundArray(mut case: Case) {
    let entity = single(1, Some("foo"));

    // `next($returnValue)`: the validator resets the array's pointer.
    case.set_result(list(&[&entity]));

    case.validate(&entity, &find_by_custom_constraint(&["name"]))
        .unwrap();

    case.test.assert_no_violation();
}

/// `resultTypesProvider()`.
#[rstest]
#[case::array(|entity: &Object| list(&[entity]))]
#[case::array_iterator(|entity: &Object| {
    Value::new_object(ArrayIterator::new(PhpArray::list([object(entity)])))
})]
#[case::array_collection(|entity: &Object| {
    ArrayCollectionObject::value(PhpArray::list([object(entity)]))
})]
fn testValidateResultTypes(mut case: Case, #[case] result: fn(&Object) -> Value) {
    let entity1 = single(1, Some("foo"));

    case.set_result(result(&entity1));

    case.validate(&entity1, &find_by_custom_constraint(&["name"]))
        .unwrap();

    case.test.assert_no_violation();
}

#[rstest]
fn testAssociatedEntity(mut case: Case) {
    let constraint = constraint(fields(&["single"]));

    let entity1 = single(1, Some("foo"));
    let associated = association("AssociationEntity", &entity1);
    let associated2 = association("AssociationEntity", &entity1);

    case.persist(&[&entity1, &associated]);

    case.validate(&associated, &constraint).unwrap();

    case.test.assert_no_violation();

    case.persist(&[&associated2]);

    case.validate(&associated2, &constraint).unwrap();

    case.test
        .build_violation("myMessage")
        .at_path("property.path.single")
        .set_parameter("{{ value }}", "foo")
        .set_invalid_value(object(&entity1))
        .set_code(NOT_UNIQUE_ERROR)
        .set_cause(list(&[&associated, &associated2]))
        .assert_raised();
}

#[rstest]
fn testValidateUniquenessNotToStringEntityWithAssociatedEntity(mut case: Case) {
    let constraint = constraint(fields(&["single"]));

    let entity1 = no_to_string(1, "foo");
    let associated = association("AssociationEntity2", &entity1);
    let associated2 = association("AssociationEntity2", &entity1);

    case.persist(&[&entity1, &associated]);

    case.validate(&associated, &constraint).unwrap();

    case.test.assert_no_violation();

    case.persist(&[&associated2]);

    case.validate(&associated2, &constraint).unwrap();

    let expected_value = "object(\"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\SingleIntIdNoToStringEntity\") identified by (id => 1)";

    case.test
        .build_violation("myMessage")
        .at_path("property.path.single")
        .set_parameter("{{ value }}", expected_value)
        .set_invalid_value(object(&entity1))
        .set_cause(list(&[&associated, &associated2]))
        .set_code(NOT_UNIQUE_ERROR)
        .assert_raised();
}

#[rstest]
fn testAssociatedEntityWithNull(mut case: Case) {
    let constraint = UniqueEntity {
        ignore_null: Value::Bool(false),
        ..constraint(fields(&["single"]))
    };

    let associated = fixture("AssociationEntity", &[("single", Value::Null)]);

    case.persist(&[&associated]);

    case.validate(&associated, &constraint).unwrap();

    case.test.assert_no_violation();
}

#[rstest]
fn testAssociatedEntityReferencedByPrimaryKey(mut case: Case) {
    let em = Arc::clone(&case.em);
    case.with_registry(registry(Some(&em), Some(&em)));

    let entity = single(1, Some("foo"));
    let associated = association("AssociationEntity", &entity);

    case.persist(&[&entity, &associated]);

    let dto = fixture("AssociatedEntityDto", &[("singleId", Value::Int(1))]);

    case.validate(
        &dto,
        &UniqueEntity {
            entity_class: Some(class("AssociationEntity")),
            ..UniqueEntity::new(Value::from(php_array!["singleId" => "single"]))
        },
    )
    .unwrap();

    case.test
        .build_violation("This value is already used.")
        .at_path("property.path.singleId")
        .set_parameter("{{ value }}", Value::Int(1))
        .set_invalid_value(Value::Int(1))
        .set_code(NOT_UNIQUE_ERROR)
        .set_cause(list(&[&associated]))
        .assert_raised();
}

#[rstest]
fn testValidateUniquenessWithArrayValue(mut case: Case) {
    let constraint = find_by_custom_constraint(&["phoneNumbers"]);

    let entity1 = single(1, Some("foo"));
    let phone_numbers = |entity: &Object| {
        assert!(
            downcast::<EntityObject>(entity)
                .unwrap()
                .assign("phoneNumbers", Value::from(php_array![123_i64]))
                .unwrap()
        );
    };
    phone_numbers(&entity1);

    case.set_result(object(&entity1));

    case.persist(&[&entity1]);

    let entity2 = single(2, Some("bar"));
    phone_numbers(&entity2);
    case.persist(&[&entity2]);

    case.validate(&entity2, &constraint).unwrap();

    case.test
        .build_violation("myMessage")
        .at_path("property.path.phoneNumbers")
        .set_parameter("{{ value }}", "array")
        .set_invalid_value(Value::from(php_array![123_i64]))
        .set_cause(list(&[&entity1]))
        .set_code(NOT_UNIQUE_ERROR)
        .assert_raised();
}

#[rstest]
fn testDedicatedEntityManagerNullObject(mut case: Case) {
    let constraint = constraint(fields(&["name"]));

    case.with_registry(registry(None, None));

    let entity = single(1, None);

    assert_definition_error(
        case.validate(&entity, &constraint),
        "Object manager \"foo\" does not exist.",
    );
}

#[rstest]
fn testEntityManagerNullObject(mut case: Case) {
    let constraint = UniqueEntity {
        message: "myMessage".to_owned(),
        // no "em" option set
        ..UniqueEntity::new(fields(&["name"]))
    };

    let entity = single(1, None);

    assert_definition_error(
        case.validate(&entity, &constraint),
        "Unable to find the object manager associated with an entity of class \"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\SingleIntIdEntity\"",
    );
}

#[rstest]
fn testValidateUniquenessOnNullResult(mut case: Case) {
    let constraint = constraint(fields(&["name"]));

    let entity = single(1, None);

    case.persist(&[&entity]);

    case.validate(&entity, &constraint).unwrap();
    case.test.assert_no_violation();
}

#[rstest]
fn testValidateInheritanceUniqueness(mut case: Case) {
    let constraint = UniqueEntity {
        entity_class: Some(class("Person")),
        ..constraint(fields(&["name"]))
    };

    let entity1 = person("Person", 1, "Foo");
    let entity2 = person("Employee", 2, "Foo");

    case.validate(&entity1, &constraint).unwrap();

    case.test.assert_no_violation();

    case.persist(&[&entity1]);

    case.validate(&entity1, &constraint).unwrap();

    case.test.assert_no_violation();

    case.validate(&entity2, &constraint).unwrap();

    case.test
        .build_violation("myMessage")
        .at_path("property.path.name")
        .set_invalid_value("Foo")
        .set_code("23bd9dbf-6b9b-41cd-a99e-4844bcf3077f")
        .set_cause(list(&[&entity1]))
        .set_parameters(php_array!["{{ value }}" => "\"Foo\""])
        .assert_raised();
}

#[rstest]
fn testInvalidateRepositoryForInheritance(mut case: Case) {
    let constraint = UniqueEntity {
        entity_class: Some(class("SingleStringIdEntity")),
        ..constraint(fields(&["name"]))
    };

    let entity = person("Person", 1, "Foo");

    assert_definition_error(
        case.validate(&entity, &constraint),
        "The \"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\SingleStringIdEntity\" entity repository does not support the \"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\Person\" entity. The entity should be an instance of or extend \"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\SingleStringIdEntity\".",
    );
}

#[rstest]
fn testValidateUniquenessWithCompositeObjectNoToStringIdEntity(mut case: Case) {
    let constraint = constraint(fields(&["objectOne", "objectTwo"]));

    let object_one = no_to_string(1, "foo");
    let object_two = no_to_string(2, "bar");

    case.persist(&[&object_one, &object_two]);

    let entity = composite_object(&object_one, &object_two);

    case.persist(&[&entity]);

    let new_entity = composite_object(&object_one, &object_two);

    case.validate(&new_entity, &constraint).unwrap();

    let expected_value = "object(\"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\SingleIntIdNoToStringEntity\") identified by (id => 1)";

    case.test
        .build_violation("myMessage")
        .at_path("property.path.objectOne")
        .set_parameter("{{ value }}", expected_value)
        .set_invalid_value(object(&object_one))
        .set_cause(list(&[&entity]))
        .set_code(NOT_UNIQUE_ERROR)
        .assert_raised();
}

#[rstest]
fn testValidateUniquenessWithCustomDoctrineTypeValue(mut case: Case) {
    let constraint = constraint(fields(&["name"]));

    let existing_entity = fixture(
        "SingleIntIdStringWrapperNameEntity",
        &[
            ("id", Value::Int(1)),
            ("name", string_wrapper(Value::from("foo"))),
        ],
    );

    case.persist(&[&existing_entity]);

    let new_entity = fixture(
        "SingleIntIdStringWrapperNameEntity",
        &[
            ("id", Value::Int(2)),
            ("name", string_wrapper(Value::from("foo"))),
        ],
    );

    case.validate(&new_entity, &constraint).unwrap();

    let expected_value =
        "object(\"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\Type\\StringWrapper\")";

    case.test
        .build_violation("myMessage")
        .at_path("property.path.name")
        .set_parameter("{{ value }}", expected_value)
        .set_invalid_value(
            reflection::raw_property(&*existing_entity, "name")
                .unwrap()
                .unwrap(),
        )
        .set_cause(list(&[&existing_entity]))
        .set_code(NOT_UNIQUE_ERROR)
        .assert_raised();
}

/// One of `resultWithEmptyIterator()`'s anonymous `\Iterator` classes:
/// `valid()` is `false` and `current()` gives `current`.
#[derive(Debug, Clone)]
struct EmptyIterator {
    current: Value,
}

impl PhpObject for EmptyIterator {
    fn class(&self) -> &'static str {
        "Iterator@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        matches!(class, "Iterator" | "Traversable")
    }

    fn iterator(&self) -> Option<Result<Box<dyn PhpIterator>, Thrown>> {
        Some(Ok(Box::new(self.clone())))
    }
}

impl PhpIterator for EmptyIterator {
    fn rewind(&mut self) -> Result<(), Thrown> {
        Ok(())
    }

    fn valid(&mut self) -> Result<bool, Thrown> {
        Ok(false)
    }

    fn current(&mut self) -> Result<Value, Thrown> {
        Ok(self.current.clone())
    }

    fn key(&mut self) -> Result<Value, Thrown> {
        Ok(Value::Bool(false))
    }

    fn next(&mut self) -> Result<(), Thrown> {
        Ok(())
    }
}

#[rstest]
#[case::current_null(Value::Null)]
#[case::current_false(Value::Bool(false))]
fn testValidateUniquenessWithEmptyIterator(mut case: Case, #[case] current: Value) {
    let entity = single(1, Some("foo"));

    case.set_result(Value::new_object(EmptyIterator { current }));

    case.validate(&entity, &find_by_custom_constraint(&["name"]))
        .unwrap();

    case.test.assert_no_violation();
}

#[rstest]
fn testValueMustBeObject(mut case: Case) {
    let constraint = constraint(fields(&["name"]));

    let error = case
        .test
        .validate(&Value::from("foo"), &constraint)
        .expect_err("an UnexpectedValueException");

    assert!(
        error.is_a("Symfony\\Component\\Validator\\Exception\\UnexpectedValueException"),
        "{error:?}"
    );
}

#[rstest]
fn testValueCanBeNull(mut case: Case) {
    let constraint = constraint(fields(&["name"]));

    case.test.validate(&Value::Null, &constraint).unwrap();

    case.test.assert_no_violation();
}

/// `new UniqueEntity(message: 'myMessage', fields: $fields, em: 'foo',
/// entityClass: $entityClass)`.
fn entity_class_constraint(fields: Value, entity_class: &str) -> UniqueEntity {
    UniqueEntity {
        entity_class: Some(class(entity_class)),
        ..constraint(fields)
    }
}

#[rstest]
fn testValidateDTOUniqueness(mut case: Case) {
    let constraint = entity_class_constraint(fields(&["name"]), "Person");

    let entity = person("Person", 1, "Foo");
    let dto = fixture("HireAnEmployee", &[("name", Value::from("Foo"))]);

    case.validate(&entity, &constraint).unwrap();

    case.test.assert_no_violation();

    case.persist(&[&entity]);

    case.validate(&entity, &constraint).unwrap();

    case.test.assert_no_violation();

    case.validate(&dto, &constraint).unwrap();

    case.test
        .build_violation("myMessage")
        .at_path("property.path.name")
        .set_invalid_value("Foo")
        .set_code(NOT_UNIQUE_ERROR)
        .set_cause(list(&[&entity]))
        .set_parameters(php_array!["{{ value }}" => "\"Foo\""])
        .assert_raised();
}

#[rstest]
fn testValidateMappingOfFieldNames(mut case: Case) {
    let constraint = entity_class_constraint(
        Value::from(php_array!["primaryName" => "name", "secondaryName" => "name2"]),
        "DoubleNameEntity",
    );

    let entity = double("DoubleNameEntity", 1, Some("Foo"), Some("Bar"));
    let dto = fixture(
        "CreateDoubleNameEntity",
        &[
            ("primaryName", Value::from("Foo")),
            ("secondaryName", Value::from("Bar")),
        ],
    );

    case.persist(&[&entity]);

    case.validate(&dto, &constraint).unwrap();

    case.test
        .build_violation("myMessage")
        .at_path("property.path.primaryName")
        .set_parameter("{{ value }}", "\"Foo\"")
        .set_invalid_value("Foo")
        .set_cause(list(&[&entity]))
        .set_code(NOT_UNIQUE_ERROR)
        .assert_raised();
}

#[rstest]
fn testValidateMappingOfFieldNamesWithErrorPath(mut case: Case) {
    let names = php_array!["primaryName" => "name", "secondaryName" => "name2"];
    let constraint = UniqueEntity {
        error_path: Some("secondaryName".to_owned()),
        ..entity_class_constraint(Value::from(names), "DoubleNameEntity")
    };

    let entity = double("DoubleNameEntity", 1, Some("Foo"), Some("Bar"));
    let dto = fixture(
        "CreateDoubleNameEntity",
        &[
            ("primaryName", Value::from("Foo")),
            ("secondaryName", Value::from("Bar")),
        ],
    );

    case.persist(&[&entity]);

    case.validate(&dto, &constraint).unwrap();

    case.test
        .build_violation("myMessage")
        .at_path("property.path.secondaryName")
        .set_parameter("{{ value }}", "\"Bar\"")
        .set_invalid_value("Bar")
        .set_cause(list(&[&entity]))
        .set_code(NOT_UNIQUE_ERROR)
        .assert_raised();
}

#[rstest]
fn testInvalidateDTOFieldName(mut case: Case) {
    let constraint = entity_class_constraint(
        Value::from(php_array!["primaryName" => "name"]),
        "SingleStringIdEntity",
    );

    let dto = fixture("HireAnEmployee", &[("name", Value::from("Foo"))]);
    assert_definition_error(
        case.validate(&dto, &constraint),
        "The field \"primaryName\" is not a property of class \"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\HireAnEmployee\".",
    );
}

#[rstest]
fn testInvalidateEntityFieldName(mut case: Case) {
    let constraint = entity_class_constraint(fields(&["name2"]), "SingleStringIdEntity");

    let dto = fixture("HireAnEmployee", &[("name", Value::from("Foo"))]);
    assert_definition_error(
        case.validate(&dto, &constraint),
        "The field \"name2\" is not mapped by Doctrine, so it cannot be validated for uniqueness.",
    );
}

#[rstest]
fn testValidateDTOUniquenessWhenUpdatingEntity(mut case: Case) {
    let constraint = UniqueEntity {
        identifier_field_names: PhpArray::list([Value::from("id")]),
        ..entity_class_constraint(fields(&["name"]), "Person")
    };

    let entity1 = person("Person", 1, "Foo");
    let entity2 = person("Person", 2, "Bar");

    case.persist(&[&entity1, &entity2]);

    let dto = fixture(
        "UpdateEmployeeProfile",
        &[("id", Value::Int(2)), ("name", Value::from("Foo"))],
    );

    case.validate(&dto, &constraint).unwrap();

    case.test
        .build_violation("myMessage")
        .at_path("property.path.name")
        .set_invalid_value("Foo")
        .set_code(NOT_UNIQUE_ERROR)
        .set_cause(list(&[&entity1]))
        .set_parameters(php_array!["{{ value }}" => "\"Foo\""])
        .assert_raised();
}

#[rstest]
fn testValidateDTOUniquenessWhenTheParentOfTheEntityHasAPrivateIdentifier(mut case: Case) {
    let constraint = UniqueEntity {
        identifier_field_names: PhpArray::list([Value::from("id")]),
        ..entity_class_constraint(fields(&["name"]), "Employee")
    };

    case.persist(&[&person("Employee", 1, "Foo")]);

    let dto = fixture(
        "UpdateEmployeeProfile",
        &[("id", Value::Int(1)), ("name", Value::from("Foo"))],
    );

    case.validate(&dto, &constraint).unwrap();

    case.test.assert_no_violation();
}

#[rstest]
fn testValidateDTOUniquenessWhenUpdatingEntityWithTheSameValue(mut case: Case) {
    let constraint = UniqueEntity {
        identifier_field_names: PhpArray::list([Value::from("id1"), Value::from("id2")]),
        ..entity_class_constraint(fields(&["name"]), "CompositeIntIdEntity")
    };

    let entity = fixture(
        "CompositeIntIdEntity",
        &[
            ("id1", Value::Int(1)),
            ("id2", Value::Int(2)),
            ("name", Value::from("Foo")),
        ],
    );

    case.persist(&[&entity]);

    let dto = fixture(
        "UpdateCompositeIntIdEntity",
        &[
            ("id1", Value::Int(1)),
            ("id2", Value::Int(2)),
            ("name", Value::from("Foo")),
        ],
    );

    case.validate(&dto, &constraint).unwrap();

    case.test.assert_no_violation();
}

/// The objects of `testValidateIdentifierMappingOfFieldNames()` and
/// `testInvalidateMissingIdentifierFieldName()`: the DTO, after the two
/// objects and the entity over them are persisted.
fn update_composite_object(case: &Case) -> Object {
    let object_one = no_to_string(1, "foo");
    let object_two = no_to_string(2, "bar");

    case.persist(&[&object_one, &object_two]);

    let entity = composite_object(&object_one, &object_two);

    case.persist(&[&entity]);

    fixture(
        "UpdateCompositeObjectNoToStringIdEntity",
        &[
            ("object1", object(&object_one)),
            ("object2", object(&object_two)),
            ("name", Value::from("Foo")),
        ],
    )
}

#[rstest]
fn testValidateIdentifierMappingOfFieldNames(mut case: Case) {
    let constraint = UniqueEntity {
        identifier_field_names: php_array!["object1" => "objectOne", "object2" => "objectTwo"],
        ..entity_class_constraint(
            Value::from(php_array!["object1" => "objectOne", "object2" => "objectTwo"]),
            "CompositeObjectNoToStringIdEntity",
        )
    };

    let dto = update_composite_object(&case);

    case.validate(&dto, &constraint).unwrap();

    case.test.assert_no_violation();
}

#[rstest]
fn testInvalidateMissingIdentifierFieldName(mut case: Case) {
    let constraint = UniqueEntity {
        identifier_field_names: php_array!["object2" => "objectTwo"],
        ..entity_class_constraint(
            Value::from(php_array!["object1" => "objectOne", "object2" => "objectTwo"]),
            "CompositeObjectNoToStringIdEntity",
        )
    };

    let dto = update_composite_object(&case);
    assert_definition_error(
        case.validate(&dto, &constraint),
        "The \"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\CompositeObjectNoToStringIdEntity\" entity identifier field names should be \"objectOne, objectTwo\", not \"objectTwo\".",
    );
}

#[rstest]
fn testUninitializedValueThrowException(mut case: Case) {
    let constraint =
        entity_class_constraint(Value::from(php_array!["foo" => "name"]), "DoubleNameEntity");

    let entity = double("DoubleNameEntity", 1, Some("Foo"), Some("Bar"));
    let dto = fixture("Dto", &[]);

    case.persist(&[&entity]);

    let error = case.validate(&dto, &constraint).expect_err("an Error");
    assert!(
        error.message.contains(
            "Typed property Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\Dto::$foo must not be accessed before initialization"
        ),
        "{error:?}"
    );
}

#[rstest]
fn testEntityManagerNullObjectWhenDTO(mut case: Case) {
    let constraint = UniqueEntity {
        message: "myMessage".to_owned(),
        entity_class: Some(class("Person")),
        // no "em" option set
        ..UniqueEntity::new(fields(&["name"]))
    };

    case.with_registry(registry(None, None));

    let dto = fixture("HireAnEmployee", &[("name", Value::from("Foo"))]);

    assert_definition_error(
        case.validate(&dto, &constraint),
        "Unable to find the object manager associated with an entity of class \"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\Person\"",
    );
}

#[rstest]
fn testUuidIdentifierWithSameValueDifferentInstanceDoesNotCauseViolation(mut case: Case) {
    let uuid_string = "ec562e21-1fc8-4e55-8de7-a42389ac75c5";
    let uuid = || {
        UidValue::value(Uid::Uuid(
            Uuid::from_string(uuid_string.as_bytes()).unwrap(),
        ))
    };
    let existing_person = fixture(
        "UserUuidNameEntity",
        &[("id", uuid()), ("fullName", Value::from("Foo Bar"))],
    );
    case.persist(&[&existing_person]);

    let dto = fixture(
        "UserUuidNameDto",
        &[
            ("id", uuid()),
            ("fullName", Value::from("Foo Bar")),
            ("address", Value::from("")),
        ],
    );

    let constraint = UniqueEntity {
        entity_class: Some(class("UserUuidNameEntity")),
        identifier_field_names: PhpArray::list([Value::from("id")]),
        em: Some(EM_NAME.to_owned()),
        ..UniqueEntity::new(fields(&["fullName"]))
    };

    case.validate(&dto, &constraint).unwrap();

    case.test.assert_no_violation();
}

/// `new SingleIntIdEntity(1, 'foo')` with `$phoneNumbers`.
fn with_phone_numbers(phone_numbers: Value) -> Object {
    fixture(
        "SingleIntIdEntity",
        &[
            ("id", Value::Int(1)),
            ("name", Value::from("foo")),
            ("phoneNumbers", phone_numbers),
        ],
    )
}

#[rstest]
fn testArrayValuedFieldIsRejectedByTheDefaultRepositoryMethod(mut case: Case) {
    let entity = with_phone_numbers(Value::from(php_array![123, 456]));

    assert_definition_error(
        case.validate(&entity, &constraint(fields(&["phoneNumbers"]))),
        "The field \"phoneNumbers\" holds an array, which the default \"findBy\" repository method turns into an \"IN\" clause instead of an equality check.",
    );
}

#[rstest]
fn testScalarValueInAnArrayCapableFieldIsAccepted(mut case: Case) {
    let entity = with_phone_numbers(Value::from("dark-mode"));
    case.persist(&[&entity]);

    case.validate(&entity, &constraint(fields(&["phoneNumbers"])))
        .unwrap();

    case.test.assert_no_violation();
}

#[rstest]
fn testToManyAssociationIsRejectedByTheDefaultRepositoryMethod(mut case: Case) {
    let child = fixture("ToOneEntity", &[("id", Value::Int(1))]);
    let children = ArrayCollectionObject::value(PhpArray::list([object(&child)]));
    let entity = fixture(
        "ToManyEntity",
        &[("id", Value::Int(1)), ("children", children)],
    );

    assert_definition_error(
        case.validate(&entity, &constraint(fields(&["children"]))),
        "The field \"children\" is a to-many association, which the default \"findBy\" repository method cannot query.",
    );
}
