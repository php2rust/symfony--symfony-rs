//! Port of Symfony\Bridge\Doctrine\Tests\Form\Type\EntityTypeTest: the
//! type over entities in an in-memory `SQLite` database.
//!
//! `setUp()` registers the bridge's `UuidType` and `UlidType` as the
//! `uuid` and `ulid` DBAL types. The registry is process-wide, and the
//! other tests of this binary need `uuid` as `GuidType`, so these tests
//! keep `GuidType`, the schema leaves out `UlidIdEntity`, and the uid
//! tests are in `entity_type_uid_test.rs` (the `uid` test binary).
//!
//! The tests `EntityTypeTest` overrides from `BaseTypeTestCase` are here
//! with their `em` and `class` options, as upstream writes them.
//!
//! Upstream: symfony/doctrine-bridge Tests/Form/Type/EntityTypeTest.php

use std::sync::Arc;
use std::sync::atomic::Ordering;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{
    Key, Object, PhpArray, PhpObject, Thrown, Value, php_array,
};
use php2rs_rustfony_doctrine_bridge::form::choice_list::MakeQueryBuilder;
use php2rs_rustfony_doctrine_bridge::form::doctrine_orm_extension::doctrine_orm_extension;
use php2rs_rustfony_doctrine_bridge::form::doctrine_orm_type_guesser::DoctrineOrmTypeGuesser;
use php2rs_rustfony_doctrine_bridge::form::types::entity_type::{self, EntityType};
use php2rs_rustfony_doctrine_bridge::form::values::{
    self, EntityRepositoryObject, ObjectManagerObject, QueryBuilderObject,
};
use php2rust_doctrine_orm::collection_object::ArrayCollectionObject;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_orm::tools::SchemaTool;
use php2rust_doctrine_persistence::{ManagerRegistry, ObjectManager};
use rstest::{fixture, rstest};
use symfony_form::callable::Callable;
use symfony_form::choice_list::LazyChoiceList;
use symfony_form::choice_list::values::choice_list_of;
use symfony_form::choice_list::view::{ChoiceGroupView, ChoiceView};
use symfony_form::extension::core::types::form_type;
use symfony_form::form_builder_interface::{BuilderChild, FormBuilderRef};
use symfony_form::form_factory::FormFactory;
use symfony_form::form_factory_interface::FormFactoryInterface;
use symfony_form::form_interface::{Child as FormChild, FormRef};
use symfony_form::{FormViewRef, forms};

use crate::doctrine_test_helper::{FIXTURES, create_test_entity_manager, fixture};
use crate::mocks::StubRegistry;

const TESTED_TYPE: &str = entity_type::CLASS;

fn class(short: &str) -> String {
    format!("{FIXTURES}{short}")
}

/// `SingleIntIdEntity::class`.
fn single_ident_class() -> String {
    class("SingleIntIdEntity")
}

struct Case {
    em: Arc<EntityManager>,
    registry: Arc<StubRegistry>,
    factory: Arc<FormFactory>,
}

/// `new $class($id, $name)` of a fixture whose constructor promotes `id`
/// and `name`.
fn entity(short: &str, id: i64, name: &str) -> Object {
    fixture(
        short,
        &[("id", Value::Int(id)), ("name", Value::from(name))],
    )
}

/// The factory over `registry`, as `getExtensions()` makes it.
fn factory_with(registry: Arc<StubRegistry>) -> Arc<FormFactory> {
    let mut builder = forms::create_form_factory_builder();
    builder.add_extension(Arc::new(doctrine_orm_extension(registry)));
    builder.get_form_factory()
}

#[fixture]
fn case() -> Case {
    let em = create_test_entity_manager(None);
    let manager: Arc<dyn ObjectManager> = em.clone();
    let registry = Arc::new(StubRegistry {
        managers: vec![("default".to_owned(), manager)],
        ..StubRegistry::default()
    });
    let classes: Vec<_> = [
        "GroupableEntity",
        "SingleIntIdEntity",
        "SingleIntIdNoToStringEntity",
        "SingleStringIdEntity",
        "SingleAssociationToIntIdEntity",
        "SingleStringCastableIdEntity",
        "CompositeIntIdEntity",
        "CompositeStringIdEntity",
        "UuidIdEntity",
    ]
    .iter()
    .map(|short| em.get_class_metadata(&class(short)).unwrap())
    .collect();
    let tool = SchemaTool::new(&(Arc::clone(&em) as Arc<dyn EntityManagerInterface>));
    let _ = run_now(tool.drop_schema(&classes));
    let _ = run_now(tool.create_schema(&classes));
    Case {
        em,
        factory: factory_with(Arc::clone(&registry)),
        registry,
    }
}

impl Case {
    /// `persist($entities)`: no clear, because entities managed by the
    /// choice field must be managed!
    fn persist(&self, entities: &[&Object]) {
        for entity in entities {
            self.em.persist(entity).unwrap();
        }
        run_now(self.em.flush()).unwrap();
    }

    fn create(&self, options: PhpArray) -> FormRef {
        self.factory
            .create_named("name", TESTED_TYPE, Value::Null, options)
            .unwrap()
    }
}

#[track_caller]
fn assert_same(expected: &Value, actual: &Value) {
    assert!(
        expected.identical(actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `assertEquals(new ArrayCollection($elements), $actual)`.
#[track_caller]
fn assert_collection(elements: &[&Object], actual: &Value) {
    let collection = ArrayCollectionObject::from_value(actual).expect("an ArrayCollection");
    let actual = collection.lock().to_array();
    assert_eq!(elements.len(), actual.len());
    for (expected, actual) in elements.iter().zip(actual.values()) {
        assert_same(&Value::Object(Arc::clone(expected)), actual);
    }
}

#[rstest]
fn testClassOptionIsRequired(case: Case) {
    let error = case
        .factory
        .create_named("name", TESTED_TYPE, Value::Null, PhpArray::new())
        .err()
        .unwrap();
    assert!(
        error.is_a("Symfony\\Component\\OptionsResolver\\Exception\\MissingOptionsException"),
        "{error:?}"
    );
}

#[rstest]
fn testInvalidClassOption(case: Case) {
    let error = case
        .factory
        .create_named(
            "name",
            TESTED_TYPE,
            Value::Null,
            php_array!["class" => "foo"],
        )
        .err()
        .unwrap();
    assert!(
        error.is_a("Symfony\\Component\\Form\\Exception\\RuntimeException"),
        "{error:?}"
    );
}

#[rstest]
#[case::not_expanded(false)]
#[case::expanded(true)]
fn testChoiceTranslationDomainIsDisabledByDefault(case: Case, #[case] expanded: bool) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    case.persist(&[&entity1]);
    let field = case.create(php_array![
        "choices" => php_array![Value::Object(Arc::clone(&entity1))],
        "class" => single_ident_class(),
        "em" => "default",
        "expanded" => expanded,
    ]);
    if expanded {
        let option = field
            .get("1")
            .unwrap()
            .get_config()
            .get_option("translation_domain", Value::Null);
        assert_same(&Value::Bool(false), &option);
    } else {
        let option = field
            .get_config()
            .get_option("choice_translation_domain", Value::Null);
        assert_same(&Value::Bool(false), &option);
    }
}

#[rstest]
fn testSetDataSingleNull(case: Case) {
    let field = case.create(php_array![
        "multiple" => false,
        "em" => "default",
        "class" => single_ident_class(),
    ]);
    field.set_data(Value::Null).unwrap();
    assert_same(&Value::Null, &field.get_data().unwrap());
    assert_same(&Value::from(""), &field.get_view_data().unwrap());
}

/// `setData(null)` on a multiple field.
fn set_data_multiple_null(case: &Case, expanded: bool) {
    let field = case.create(php_array![
        "multiple" => true,
        "expanded" => expanded,
        "em" => "default",
        "class" => single_ident_class(),
    ]);
    field.set_data(Value::Null).unwrap();
    assert_same(&Value::Null, &field.get_data().unwrap());
    assert_same(
        &Value::from(PhpArray::new()),
        &field.get_view_data().unwrap(),
    );
}

#[rstest]
fn testSetDataMultipleExpandedNull(case: Case) {
    set_data_multiple_null(&case, true);
}

#[rstest]
fn testSetDataMultipleNonExpandedNull(case: Case) {
    set_data_multiple_null(&case, false);
}

#[rstest]
fn testSubmitSingleNonExpandedSingleIdentifier(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let field = case.create(php_array![
        "multiple" => false,
        "expanded" => false,
        "em" => "default",
        "class" => single_ident_class(),
        "choice_label" => "name",
    ]);
    field.submit(Value::from("2"), true).unwrap();
    assert!(field.is_synchronized());
    assert_same(&Value::Object(entity2), &field.get_data().unwrap());
    assert_same(&Value::from("2"), &field.get_view_data().unwrap());
}

#[rstest]
fn testSubmitMultipleNonExpandedSingleIdentifier(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    let entity3 = entity("SingleIntIdEntity", 3, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
    let field = case.create(php_array![
        "multiple" => true,
        "expanded" => false,
        "em" => "default",
        "class" => single_ident_class(),
        "choice_label" => "name",
    ]);
    field
        .submit(Value::from(php_array!["1", "3"]), true)
        .unwrap();
    assert!(field.is_synchronized());
    assert_collection(&[&entity1, &entity3], &field.get_data().unwrap());
    assert_same(
        &Value::from(php_array!["1", "3"]),
        &field.get_view_data().unwrap(),
    );
}

#[rstest]
fn testSubmitSingleExpanded(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let field = case.create(php_array![
        "multiple" => false,
        "expanded" => true,
        "em" => "default",
        "class" => single_ident_class(),
        "choice_label" => "name",
    ]);
    field.submit(Value::from("2"), true).unwrap();
    assert!(field.is_synchronized());
    assert_same(&Value::Object(entity2), &field.get_data().unwrap());
    assert_same(
        &Value::Bool(false),
        &field.get("1").unwrap().get_data().unwrap(),
    );
    assert_same(
        &Value::Bool(true),
        &field.get("2").unwrap().get_data().unwrap(),
    );
    assert_same(
        &Value::Null,
        &field.get("1").unwrap().get_view_data().unwrap(),
    );
    assert_same(
        &Value::from("2"),
        &field.get("2").unwrap().get_view_data().unwrap(),
    );
}

#[rstest]
fn testSubmitMultipleExpanded(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    let entity3 = entity("SingleIntIdEntity", 3, "Bar");
    case.persist(&[&entity1, &entity2, &entity3]);
    let field = case.create(php_array![
        "multiple" => true,
        "expanded" => true,
        "em" => "default",
        "class" => single_ident_class(),
        "choice_label" => "name",
    ]);
    field
        .submit(Value::from(php_array!["1", "3"]), true)
        .unwrap();
    assert!(field.is_synchronized());
    assert_collection(&[&entity1, &entity3], &field.get_data().unwrap());
    assert_same(
        &Value::Bool(true),
        &field.get("1").unwrap().get_data().unwrap(),
    );
    assert_same(
        &Value::Bool(false),
        &field.get("2").unwrap().get_data().unwrap(),
    );
    assert_same(
        &Value::Bool(true),
        &field.get("3").unwrap().get_data().unwrap(),
    );
    assert_same(
        &Value::from("1"),
        &field.get("1").unwrap().get_view_data().unwrap(),
    );
    assert_same(
        &Value::Null,
        &field.get("2").unwrap().get_view_data().unwrap(),
    );
    assert_same(
        &Value::from("3"),
        &field.get("3").unwrap().get_view_data().unwrap(),
    );
}

#[rstest]
fn testGetManagerForClassIfNoEm(case: Case) {
    let manager: Arc<dyn ObjectManager> = case.em;
    let registry = Arc::new(StubRegistry {
        manager_for_class: Some(manager),
        ..StubRegistry::default()
    });
    factory_with(Arc::clone(&registry))
        .create_named(
            "name",
            TESTED_TYPE,
            Value::Null,
            php_array!["class" => single_ident_class(), "required" => false, "choice_label" => "name"],
        )
        .unwrap();
    assert_eq!(0, registry.get_manager_calls.load(Ordering::SeqCst));
    assert_eq!(
        vec![single_ident_class()],
        *registry.get_manager_for_class_calls.lock().unwrap()
    );
}

#[rstest]
fn testExplicitEm(case: Case) {
    let manager: Arc<dyn ObjectManager> = case.em;
    let registry = Arc::new(StubRegistry::default());
    factory_with(Arc::clone(&registry))
        .create_named(
            "name",
            TESTED_TYPE,
            Value::Null,
            php_array![
                "em" => ObjectManagerObject::value(&manager),
                "class" => single_ident_class(),
                "choice_label" => "name",
            ],
        )
        .unwrap();
    assert_eq!(0, registry.get_manager_calls.load(Ordering::SeqCst));
    assert!(
        registry
            .get_manager_for_class_calls
            .lock()
            .unwrap()
            .is_empty()
    );
}

/// `new SingleIntIdNoToStringEntity($id, $name)`.
fn no_to_string(id: i64, name: &str) -> Object {
    entity("SingleIntIdNoToStringEntity", id, name)
}

/// `new SingleAssociationToIntIdEntity($entity, $name)`.
fn assoc(inner: &Object, name: &str) -> Object {
    fixture(
        "SingleAssociationToIntIdEntity",
        &[
            ("entity", Value::Object(Arc::clone(inner))),
            ("name", Value::from(name)),
        ],
    )
}

/// `new CompositeIntIdEntity($id1, $id2, $name)`.
fn composite(id1: i64, id2: i64, name: &str) -> Object {
    fixture(
        "CompositeIntIdEntity",
        &[
            ("id1", Value::Int(id1)),
            ("id2", Value::Int(id2)),
            ("name", Value::from(name)),
        ],
    )
}

/// `new CompositeStringIdEntity($id1, $id2, $name)`.
fn composite_string(id1: &str, id2: &str, name: &str) -> Object {
    fixture(
        "CompositeStringIdEntity",
        &[
            ("id1", Value::from(id1)),
            ("id2", Value::from(id2)),
            ("name", Value::from(name)),
        ],
    )
}

/// `new SingleStringIdEntity($id, $name)`.
fn string_id(id: &str, name: &str) -> Object {
    fixture(
        "SingleStringIdEntity",
        &[("id", Value::from(id)), ("name", Value::from(name))],
    )
}

/// `new SingleStringCastableIdEntity($id, $name)`: the constructor wraps
/// the id in a `StringCastableObjectIdentity`.
fn castable(id: i64, name: &str) -> Object {
    let identity = fixture("StringCastableObjectIdentity", &[("id", Value::Int(id))]);
    fixture(
        "SingleStringCastableIdEntity",
        &[("id", Value::Object(identity)), ("name", Value::from(name))],
    )
}

/// `new GroupableEntity($id, $name, $groupName)`.
fn groupable(id: i64, name: &str, group_name: Option<&str>) -> Object {
    fixture(
        "GroupableEntity",
        &[
            ("id", Value::Int(id)),
            ("name", Value::from(name)),
            ("groupName", group_name.map_or(Value::Null, Value::from)),
        ],
    )
}

fn object(entity: &Object) -> Value {
    Value::Object(Arc::clone(entity))
}

/// `[$entity, ...]`.
fn list(entities: &[&Object]) -> Value {
    Value::from(PhpArray::list(entities.iter().map(|e| object(e))))
}

/// `new ChoiceView($data, $value, $label)` as a value.
fn choice_view(data: &Object, value: &str, label: &str) -> Value {
    ChoiceView::new(
        object(data),
        value,
        Value::from(label),
        PhpArray::new(),
        PhpArray::new(),
    )
    .object()
}

/// `new ChoiceGroupView($label, $choices)` as a value.
fn choice_group_view(label: &str, choices: PhpArray) -> Value {
    ChoiceGroupView::new(label, choices).object()
}

/// PHPUnit's `assertEquals()`: arrays by key, objects of the same class
/// by their properties, other values with `==`.
fn equals(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.get(k).is_some_and(|w| equals(v, w)))
        }
        (Value::Object(a), Value::Object(b)) => {
            expected.identical(actual)
                || (a.class() == b.class()
                    && equals(&Value::from(a.properties()), &Value::from(b.properties())))
        }
        (Value::Array(_) | Value::Object(_), _) | (_, Value::Array(_) | Value::Object(_)) => false,
        _ => php2rs_compatibility_tools::value::compare::loose_equals(expected, actual),
    }
}

#[track_caller]
fn assert_equals(expected: &Value, actual: &Value) {
    assert!(
        equals(expected, actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `$view->vars[$name]`.
fn var(view: &FormViewRef, name: &str) -> Value {
    view.var(name)
}

/// `$view[$name]`.
#[track_caller]
fn child_view(view: &FormViewRef, name: &str) -> FormViewRef {
    view.offset_get(name)
        .unwrap_or_else(|| panic!("no child view \"{name}\""))
}

/// `count($value)`.
fn count(value: &Value) -> usize {
    match value {
        Value::Array(array) => array.len(),
        _ => panic!("not an array: {value:?}"),
    }
}

/// `$choices[$key]->value`.
#[track_caller]
fn choice_value_at(choices: &Value, key: impl Into<Key>) -> Value {
    let key = key.into();
    let choice = match choices {
        Value::Array(array) => array.get(&key).cloned(),
        _ => None,
    };
    let Some(view) = choice
        .as_ref()
        .and_then(Value::as_object)
        .and_then(|object| object.downcast_ref::<ChoiceView>().cloned())
    else {
        panic!("no choice view {key:?} in {choices:?}");
    };
    Value::String(view.value)
}

/// A `query_builder` option: the builder `make` makes, then `edit`.
fn query_builder(
    make: MakeQueryBuilder,
    edit: impl Fn(&mut QueryBuilder) -> Result<(), Thrown> + Send + Sync + 'static,
) -> Value {
    QueryBuilderObject::value(Arc::new(move || {
        let mut qb = make()?;
        edit(&mut qb)?;
        Ok(qb)
    }))
}

impl Case {
    /// `$this->em->getRepository($class)->createQueryBuilder($alias)`.
    fn repository_query_builder(&self, class: &str, alias: &str) -> MakeQueryBuilder {
        let em: Arc<dyn EntityManagerInterface> = self.em.clone();
        let class = class.to_owned();
        let alias = alias.to_owned();
        Arc::new(move || {
            em.get_repository(&class)?
                .create_query_builder(&alias, None)
        })
    }

    /// `$this->em->createQueryBuilder()->select('e')->from($class, 'e')`.
    fn select_from(&self, class: &str) -> MakeQueryBuilder {
        let em: Arc<dyn EntityManagerInterface> = self.em.clone();
        let class = class.to_owned();
        Arc::new(move || {
            let mut qb = em.create_query_builder();
            qb.select(vec![Value::from("e")])?.from(&class, "e", None)?;
            Ok(qb)
        })
    }

    /// `$this->factory->create(static::TESTED_TYPE, null, $options)`.
    fn create_unnamed(&self, options: PhpArray) -> FormRef {
        self.factory
            .create(TESTED_TYPE, Value::Null, options)
            .unwrap()
    }

    /// `$this->factory->create(FormTypeTest::TESTED_TYPE, $data)`.
    fn create_form(&self, data: Value) -> FormRef {
        self.factory
            .create(form_type::CLASS, data, PhpArray::new())
            .unwrap()
    }

    /// `$this->factory->createNamedBuilder('parent', FormTypeTest::TESTED_TYPE, null, $options)`.
    fn parent_builder(&self, options: PhpArray) -> FormBuilderRef {
        self.factory
            .create_named_builder("parent", form_type::CLASS, Value::Null, options)
            .unwrap()
    }
}

/// `$repository->createQueryBuilder('e')->where($where)` in a
/// `query_builder` closure (`static fn (EntityRepository $repository)`).
fn query_builder_closure(where_: &'static str) -> Value {
    Callable::new(move |arguments| {
        let repository = arguments
            .first()
            .and_then(Value::as_object)
            .and_then(|object| object.downcast_ref::<EntityRepositoryObject>().cloned())
            .expect("an EntityRepository");
        Ok(query_builder(
            repository.create_query_builder("e"),
            move |qb| {
                qb.r#where(vec![Value::from(where_)])?;
                Ok(())
            },
        ))
    })
    .to_value()
}

/// `{ 'em' => 'default', 'class' => SINGLE_IDENT_CLASS, ...$options }`.
fn single_ident_options(options: &PhpArray) -> PhpArray {
    let mut merged = php_array!["em" => "default", "class" => single_ident_class()];
    for (key, value) in options.iter() {
        merged.insert(key.clone(), value.clone());
    }
    merged
}

/// `[1 => new ChoiceView($entity1, '1', 'Foo'), 2 => new ChoiceView($entity2, '2', 'Bar')]`.
fn foo_bar_choices(entity1: &Object, entity2: &Object) -> Value {
    Value::from(php_array![
        1_i64 => choice_view(entity1, "1", "Foo"),
        2_i64 => choice_view(entity2, "2", "Bar"),
    ])
}

#[rstest]
fn testSetDataToUninitializedEntityWithNonRequired(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let field = case.create(single_ident_options(&php_array![
        "required" => false,
        "choice_label" => "name",
    ]));
    assert_equals(
        &foo_bar_choices(&entity1, &entity2),
        &var(&field.create_view(None).unwrap(), "choices"),
    );
}

#[rstest]
fn testSetDataToUninitializedEntityWithNonRequiredToString(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let view = case
        .create(single_ident_options(&php_array!["required" => false]))
        .create_view(None)
        .unwrap();
    assert_equals(&foo_bar_choices(&entity1, &entity2), &var(&view, "choices"));
}

#[rstest]
fn testSetDataToUninitializedEntityWithNonRequiredQueryBuilder(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let qb = QueryBuilderObject::value(case.select_from(&single_ident_class()));
    let view = case
        .create(single_ident_options(&php_array![
            "required" => false,
            "choice_label" => "name",
            "query_builder" => qb,
        ]))
        .create_view(None)
        .unwrap();
    assert_equals(&foo_bar_choices(&entity1, &entity2), &var(&view, "choices"));
}

#[rstest]
fn testConfigureQueryBuilderWithNonQueryBuilderAndNonClosure(case: Case) {
    let error = case
        .factory
        .create_named(
            "name",
            TESTED_TYPE,
            Value::Null,
            single_ident_options(&php_array![
                "query_builder" => StdClass::object(PhpArray::new()),
            ]),
        )
        .err()
        .unwrap();
    assert!(
        error.is_a("Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException"),
        "{error:?}"
    );
}

#[rstest]
fn testConfigureQueryBuilderWithClosureReturningNonQueryBuilder(case: Case) {
    let closure = Callable::new(|_| Ok(StdClass::object(PhpArray::new()))).to_value();
    let error = case
        .factory
        .create_named(
            "name",
            TESTED_TYPE,
            Value::Null,
            single_ident_options(&php_array!["query_builder" => closure]),
        )
        .err()
        .unwrap();
    assert!(
        error.is_a("Symfony\\Component\\Form\\Exception\\UnexpectedTypeException"),
        "{error:?}"
    );
}

#[rstest]
fn testConfigureQueryBuilderWithClosureReturningNullUseDefault(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let closure = Callable::new(|_| Ok(Value::Null)).to_value();
    let field = case.create(single_ident_options(
        &php_array!["query_builder" => closure],
    ));
    assert_equals(
        &foo_bar_choices(&entity1, &entity2),
        &var(&field.create_view(None).unwrap(), "choices"),
    );
}

/// The options of a non-expanded field of `class`, labelled by `name`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the `multiple` and `expanded` options"
)]
fn options(class: &str, multiple: bool, expanded: bool) -> PhpArray {
    php_array![
        "multiple" => multiple,
        "expanded" => expanded,
        "em" => "default",
        "class" => class,
        "choice_label" => "name",
    ]
}

#[rstest]
fn testSubmitSingleNonExpandedSingleAssocIdentifier(case: Case) {
    let inner1 = no_to_string(1, "InFoo");
    let inner2 = no_to_string(2, "InBar");
    let entity1 = assoc(&inner1, "Foo");
    let entity2 = assoc(&inner2, "Bar");
    case.persist(&[&inner1, &inner2, &entity1, &entity2]);
    let field = case.create(options(
        &class("SingleAssociationToIntIdEntity"),
        false,
        false,
    ));
    field.submit(Value::from("2"), true).unwrap();
    assert!(field.is_synchronized());
    assert_same(&object(&entity2), &field.get_data().unwrap());
    assert_same(&Value::from("2"), &field.get_view_data().unwrap());
}

#[rstest]
fn testSubmitSingleNonExpandedCompositeIdentifier(case: Case) {
    let entity1 = composite(10, 20, "Foo");
    let entity2 = composite(30, 40, "Bar");
    case.persist(&[&entity1, &entity2]);
    let field = case.create(options(&class("CompositeIntIdEntity"), false, false));
    // the collection key is used here
    field.submit(Value::from("1"), true).unwrap();
    assert!(field.is_synchronized());
    assert_same(&object(&entity2), &field.get_data().unwrap());
    assert_same(&Value::from("1"), &field.get_view_data().unwrap());
}

#[rstest]
fn testSubmitMultipleNonExpandedSingleAssocIdentifier(case: Case) {
    let inner1 = no_to_string(1, "InFoo");
    let inner2 = no_to_string(2, "InBar");
    let inner3 = no_to_string(3, "InBaz");
    let entity1 = assoc(&inner1, "Foo");
    let entity2 = assoc(&inner2, "Bar");
    let entity3 = assoc(&inner3, "Baz");
    case.persist(&[&inner1, &inner2, &inner3, &entity1, &entity2, &entity3]);
    let field = case.create(options(
        &class("SingleAssociationToIntIdEntity"),
        true,
        false,
    ));
    field
        .submit(Value::from(php_array!["1", "3"]), true)
        .unwrap();
    assert!(field.is_synchronized());
    assert_collection(&[&entity1, &entity3], &field.get_data().unwrap());
    assert_same(
        &Value::from(php_array!["1", "3"]),
        &field.get_view_data().unwrap(),
    );
}

/// The `...ForExistingData` tests: `setData(new ArrayCollection([0 =>
/// $existing]))`, then `submit($submitted)`.
fn submit_multiple_for_existing_data(
    case: &Case,
    class: &str,
    entities: [&Object; 3],
    submitted: [&str; 2],
) {
    case.persist(&entities);
    let field = case.create(options(class, true, false));
    let existing = ArrayCollectionObject::value(PhpArray::list([object(entities[1])]));
    field.set_data(existing.clone()).unwrap();
    field
        .submit(
            Value::from(PhpArray::list(submitted.map(Value::from))),
            true,
        )
        .unwrap();
    assert!(field.is_synchronized());
    // entry with index 0 ($entity2) was replaced
    assert_collection(&[entities[0], entities[2]], &field.get_data().unwrap());
    // same object still, useful if it is a PersistentCollection
    assert_same(&existing, &field.get_data().unwrap());
    assert_same(
        &Value::from(PhpArray::list(submitted.map(Value::from))),
        &field.get_view_data().unwrap(),
    );
}

#[rstest]
fn testSubmitMultipleNonExpandedSingleIdentifierForExistingData(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    let entity3 = entity("SingleIntIdEntity", 3, "Baz");
    submit_multiple_for_existing_data(
        &case,
        &single_ident_class(),
        [&entity1, &entity2, &entity3],
        ["1", "3"],
    );
}

#[rstest]
fn testSubmitMultipleNonExpandedCompositeIdentifier(case: Case) {
    let entity1 = composite(10, 20, "Foo");
    let entity2 = composite(30, 40, "Bar");
    let entity3 = composite(50, 60, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
    let field = case.create(options(&class("CompositeIntIdEntity"), true, false));
    // because of the composite key collection keys are used
    field
        .submit(Value::from(php_array!["0", "2"]), true)
        .unwrap();
    assert!(field.is_synchronized());
    assert_collection(&[&entity1, &entity3], &field.get_data().unwrap());
    assert_same(
        &Value::from(php_array!["0", "2"]),
        &field.get_view_data().unwrap(),
    );
}

#[rstest]
fn testSubmitMultipleNonExpandedCompositeIdentifierExistingData(case: Case) {
    let entity1 = composite(10, 20, "Foo");
    let entity2 = composite(30, 40, "Bar");
    let entity3 = composite(50, 60, "Baz");
    submit_multiple_for_existing_data(
        &case,
        &class("CompositeIntIdEntity"),
        [&entity1, &entity2, &entity3],
        ["0", "2"],
    );
}

#[rstest]
fn testSubmitMultipleExpandedWithNegativeIntegerId(case: Case) {
    let entity1 = entity("SingleIntIdEntity", -1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let field = case.create(options(&single_ident_class(), true, true));
    field.submit(Value::from(php_array!["-1"]), true).unwrap();
    assert!(field.is_synchronized());
    assert_collection(&[&entity1], &field.get_data().unwrap());
    assert_same(
        &Value::Bool(true),
        &field.get("_1").unwrap().get_data().unwrap(),
    );
    assert_same(
        &Value::Bool(false),
        &field.get("2").unwrap().get_data().unwrap(),
    );
}

#[rstest]
fn testSubmitSingleNonExpandedStringCastableIdentifier(case: Case) {
    let entity1 = castable(1, "Foo");
    let entity2 = castable(2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let field = case.create(options(
        &class("SingleStringCastableIdEntity"),
        false,
        false,
    ));
    field.submit(Value::from("2"), true).unwrap();
    assert!(field.is_synchronized());
    assert_same(&object(&entity2), &field.get_data().unwrap());
    assert_same(&Value::from("2"), &field.get_view_data().unwrap());
}

#[rstest]
fn testSubmitSingleStringCastableIdentifierExpanded(case: Case) {
    let entity1 = castable(1, "Foo");
    let entity2 = castable(2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let field = case.create(options(&class("SingleStringCastableIdEntity"), false, true));
    field.submit(Value::from("2"), true).unwrap();
    assert!(field.is_synchronized());
    assert_same(&object(&entity2), &field.get_data().unwrap());
    assert_same(
        &Value::Bool(false),
        &field.get("0").unwrap().get_data().unwrap(),
    );
    assert_same(
        &Value::Bool(true),
        &field.get("1").unwrap().get_data().unwrap(),
    );
    assert_same(
        &Value::Null,
        &field.get("0").unwrap().get_view_data().unwrap(),
    );
    assert_same(
        &Value::from("2"),
        &field.get("1").unwrap().get_view_data().unwrap(),
    );
}

#[rstest]
fn testSubmitMultipleNonExpandedStringCastableIdentifierForExistingData(case: Case) {
    let entity1 = castable(1, "Foo");
    let entity2 = castable(2, "Bar");
    let entity3 = castable(3, "Baz");
    submit_multiple_for_existing_data(
        &case,
        &class("SingleStringCastableIdEntity"),
        [&entity1, &entity2, &entity3],
        ["1", "3"],
    );
}

#[rstest]
fn testSubmitMultipleNonExpandedStringCastableIdentifier(case: Case) {
    let entity1 = castable(1, "Foo");
    let entity2 = castable(2, "Bar");
    let entity3 = castable(3, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
    let field = case.create(options(&class("SingleStringCastableIdEntity"), true, false));
    field
        .submit(Value::from(php_array!["1", "3"]), true)
        .unwrap();
    assert!(field.is_synchronized());
    assert_collection(&[&entity1, &entity3], &field.get_data().unwrap());
    assert_same(
        &Value::from(php_array!["1", "3"]),
        &field.get_view_data().unwrap(),
    );
}

#[rstest]
fn testSubmitMultipleStringCastableIdentifierExpanded(case: Case) {
    let entity1 = castable(1, "Foo");
    let entity2 = castable(2, "Bar");
    let entity3 = castable(3, "Bar");
    case.persist(&[&entity1, &entity2, &entity3]);
    let field = case.create(options(&class("SingleStringCastableIdEntity"), true, true));
    field
        .submit(Value::from(php_array!["1", "3"]), true)
        .unwrap();
    assert!(field.is_synchronized());
    assert_collection(&[&entity1, &entity3], &field.get_data().unwrap());
    for (child, data, view) in [
        ("0", Value::Bool(true), Value::from("1")),
        ("1", Value::Bool(false), Value::Null),
        ("2", Value::Bool(true), Value::from("3")),
    ] {
        let child = field.get(child).unwrap();
        assert_same(&data, &child.get_data().unwrap());
        assert_same(&view, &child.get_view_data().unwrap());
    }
}

#[rstest]
fn testOverrideChoices(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    let entity3 = entity("SingleIntIdEntity", 3, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
    let field = case.create(single_ident_options(&php_array![
        // not all persisted entities should be displayed
        "choices" => list(&[&entity1, &entity2]),
        "choice_label" => "name",
    ]));
    field.submit(Value::from("2"), true).unwrap();
    assert_equals(
        &foo_bar_choices(&entity1, &entity2),
        &var(&field.create_view(None).unwrap(), "choices"),
    );
    assert!(field.is_synchronized());
    assert_same(&object(&entity2), &field.get_data().unwrap());
    assert_same(&Value::from("2"), &field.get_view_data().unwrap());
}

#[rstest]
fn testOverrideChoicesValues(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let field = case.create(single_ident_options(&php_array![
        "choice_label" => "name",
        "choice_value" => "name",
    ]));
    field.submit(Value::from("Bar"), true).unwrap();
    assert_equals(
        &Value::from(php_array![
            "Foo" => choice_view(&entity1, "Foo", "Foo"),
            "Bar" => choice_view(&entity2, "Bar", "Bar"),
        ]),
        &var(&field.create_view(None).unwrap(), "choices"),
    );
    assert!(field.is_synchronized(), "Field should be synchronized.");
    assert_same(&object(&entity2), &field.get_data().unwrap());
    assert_same(&Value::from("Bar"), &field.get_view_data().unwrap());
}

/// `$entity->$name`.
fn property(entity: &Value, name: &str) -> Value {
    entity
        .as_object()
        .and_then(|object| object.property(name.as_bytes()))
        .unwrap_or(Value::Null)
}

#[rstest]
fn testOverrideChoicesValuesWithCallable(case: Case) {
    let entity1 = groupable(1, "Foo", Some("BazGroup"));
    let entity2 = groupable(2, "Bar", Some("BooGroup"));
    case.persist(&[&entity1, &entity2]);
    let choice_value = Callable::new(|arguments| {
        let entity = arguments.first().cloned().unwrap_or(Value::Null);
        if entity.is_null() {
            return Ok(Value::from(""));
        }
        let mut value = property(&entity, "groupName")
            .to_php_string()
            .unwrap_or_default()
            .as_bytes()
            .to_vec();
        value.push(b'/');
        value.extend_from_slice(
            property(&entity, "name")
                .to_php_string()
                .unwrap_or_default()
                .as_bytes(),
        );
        Ok(Value::string(value))
    });
    let field = case.create(php_array![
        "em" => "default",
        "class" => class("GroupableEntity"),
        "choice_label" => "name",
        "choice_value" => choice_value.to_value(),
    ]);
    field.submit(Value::from("BooGroup/Bar"), true).unwrap();
    assert_equals(
        &Value::from(php_array![
            "BazGroup/Foo" => choice_view(&entity1, "BazGroup/Foo", "Foo"),
            "BooGroup/Bar" => choice_view(&entity2, "BooGroup/Bar", "Bar"),
        ]),
        &var(&field.create_view(None).unwrap(), "choices"),
    );
    assert!(field.is_synchronized(), "Field should be synchronized.");
    assert_same(&object(&entity2), &field.get_data().unwrap());
    assert_same(
        &Value::from("BooGroup/Bar"),
        &field.get_view_data().unwrap(),
    );
}

#[rstest]
fn testChoicesForValuesOptimization(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let field = case.create(single_ident_options(&php_array!["choice_label" => "name"]));
    case.em.clear().unwrap();
    field.submit(Value::Int(1), true).unwrap();

    let managed_entities_names: Vec<Value> = case
        .em
        .get_unit_of_work()
        .get_identity_map()
        .into_iter()
        .filter(|(class, _)| *class == single_ident_class())
        .flat_map(|(_, entities)| entities)
        .map(|(_, entity)| to_string(&entity))
        .collect();
    assert!(managed_entities_names.contains(&to_string(&entity1)));
    assert!(!managed_entities_names.contains(&to_string(&entity2)));
}

/// `(string) $entity`.
fn to_string(entity: &Object) -> Value {
    entity
        .call_method("__toString", &[])
        .expect("a __toString() method")
        .expect("a string")
}

#[rstest]
fn testGroupByChoices(case: Case) {
    let item1 = groupable(1, "Foo", Some("Group1"));
    let item2 = groupable(2, "Bar", Some("Group1"));
    let item3 = groupable(3, "Baz", Some("Group2"));
    let item4 = groupable(4, "Boo!", None);
    case.persist(&[&item1, &item2, &item3, &item4]);
    let field = case.create(php_array![
        "em" => "default",
        "class" => class("GroupableEntity"),
        "choices" => list(&[&item1, &item2, &item3, &item4]),
        "choice_label" => "name",
        "group_by" => "groupName",
    ]);
    field.submit(Value::from("2"), true).unwrap();
    assert_same(&Value::from("2"), &field.get_view_data().unwrap());
    assert_equals(
        &Value::from(php_array![
            "Group1" => choice_group_view("Group1", php_array![
                1_i64 => choice_view(&item1, "1", "Foo"),
                2_i64 => choice_view(&item2, "2", "Bar"),
            ]),
            "Group2" => choice_group_view("Group2", php_array![
                3_i64 => choice_view(&item3, "3", "Baz"),
            ]),
            4_i64 => choice_view(&item4, "4", "Boo!"),
        ]),
        &var(&field.create_view(None).unwrap(), "choices"),
    );
}

#[rstest]
fn testPreferredChoices(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    let entity3 = entity("SingleIntIdEntity", 3, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
    let field = case.create(single_ident_options(&php_array![
        "preferred_choices" => list(&[&entity3, &entity2]),
        "choice_label" => "name",
    ]));
    assert_equals(
        &Value::from(php_array![
            3_i64 => choice_view(&entity3, "3", "Baz"),
            2_i64 => choice_view(&entity2, "2", "Bar"),
        ]),
        &var(&field.create_view(None).unwrap(), "preferred_choices"),
    );
    assert_equals(
        &Value::from(php_array![
            1_i64 => choice_view(&entity1, "1", "Foo"),
            2_i64 => choice_view(&entity2, "2", "Bar"),
            3_i64 => choice_view(&entity3, "3", "Baz"),
        ]),
        &var(&field.create_view(None).unwrap(), "choices"),
    );
}

#[rstest]
fn testOverrideChoicesWithPreferredChoices(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    let entity3 = entity("SingleIntIdEntity", 3, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
    let field = case.create(single_ident_options(&php_array![
        "choices" => list(&[&entity2, &entity3]),
        "preferred_choices" => list(&[&entity3]),
        "choice_label" => "name",
    ]));
    assert_equals(
        &Value::from(php_array![3_i64 => choice_view(&entity3, "3", "Baz")]),
        &var(&field.create_view(None).unwrap(), "preferred_choices"),
    );
    assert_equals(
        &Value::from(php_array![
            2_i64 => choice_view(&entity2, "2", "Bar"),
            3_i64 => choice_view(&entity3, "3", "Baz"),
        ]),
        &var(&field.create_view(None).unwrap(), "choices"),
    );
}

/// The `testDisallowChoicesThatAreNotIncluded*` tests: `submit($value)` is
/// not synchronized and leaves the data `null`.
#[track_caller]
fn assert_disallowed(field: &FormRef, submitted: &str) {
    field.submit(Value::from(submitted), true).unwrap();
    assert!(!field.is_synchronized());
    assert_same(&Value::Null, &field.get_data().unwrap());
}

#[rstest]
fn testDisallowChoicesThatAreNotIncludedChoicesSingleIdentifier(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    let entity3 = entity("SingleIntIdEntity", 3, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
    let field = case.create(single_ident_options(&php_array![
        "choices" => list(&[&entity1, &entity2]),
        "choice_label" => "name",
    ]));
    assert_disallowed(&field, "3");
}

#[rstest]
fn testDisallowChoicesThatAreNotIncludedChoicesSingleAssocIdentifier(case: Case) {
    let inner1 = no_to_string(1, "InFoo");
    let inner2 = no_to_string(2, "InBar");
    let entity1 = assoc(&inner1, "Foo");
    let entity2 = assoc(&inner2, "Bar");
    case.persist(&[&inner1, &inner2, &entity1, &entity2]);
    let field = case.create(php_array![
        "em" => "default",
        "class" => class("SingleAssociationToIntIdEntity"),
        "choices" => list(&[&entity1, &entity2]),
        "choice_label" => "name",
    ]);
    assert_disallowed(&field, "3");
}

#[rstest]
fn testDisallowChoicesThatAreNotIncludedChoicesCompositeIdentifier(case: Case) {
    let entity1 = composite(10, 20, "Foo");
    let entity2 = composite(30, 40, "Bar");
    let entity3 = composite(50, 60, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
    let field = case.create(php_array![
        "em" => "default",
        "class" => class("CompositeIntIdEntity"),
        "choices" => list(&[&entity1, &entity2]),
        "choice_label" => "name",
    ]);
    assert_disallowed(&field, "2");
}

/// `$repository->createQueryBuilder('e')->where($where)`, with
/// `setMaxResults($max)`.
fn repository_where(case: &Case, class: &str, where_: &'static str, max: Option<i64>) -> Value {
    query_builder(case.repository_query_builder(class, "e"), move |qb| {
        qb.r#where(vec![Value::from(where_)])?;
        if max.is_some() {
            qb.set_max_results(max)?;
        }
        Ok(())
    })
}

#[rstest]
fn testDisallowChoicesThatAreNotIncludedQueryBuilderSingleIdentifier(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    let entity3 = entity("SingleIntIdEntity", 3, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
    let qb = repository_where(&case, &single_ident_class(), "e.id IN (1, 2)", None);
    let field = case.create(single_ident_options(&php_array![
        "query_builder" => qb,
        "choice_label" => "name",
    ]));
    assert_disallowed(&field, "3");
}

#[rstest]
fn testSingleIdentifierWithLimit(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    let entity3 = entity("SingleIntIdEntity", 3, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
    let qb = repository_where(&case, &single_ident_class(), "e.id IN (1, 2, 3)", Some(1));
    let field = case.create(single_ident_options(&php_array![
        "query_builder" => qb,
        "choice_label" => "name",
    ]));
    field.submit(Value::from("1"), true).unwrap();
    assert!(field.is_synchronized());
    assert_same(&object(&entity1), &field.get_data().unwrap());
}

#[rstest]
fn testDisallowChoicesThatAreNotIncludedByQueryBuilderSingleIdentifierWithLimit(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    let entity3 = entity("SingleIntIdEntity", 3, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
    let qb = repository_where(&case, &single_ident_class(), "e.id IN (1, 2, 3)", Some(1));
    let field = case.create(single_ident_options(&php_array![
        "query_builder" => qb,
        "choice_label" => "name",
    ]));
    assert_disallowed(&field, "3");
}

#[rstest]
fn testDisallowChoicesThatAreNotIncludedQueryBuilderSingleAssocIdentifier(case: Case) {
    let inner1 = no_to_string(1, "InFoo");
    let inner2 = no_to_string(2, "InBar");
    let inner3 = no_to_string(3, "InBaz");
    let entity1 = assoc(&inner1, "Foo");
    let entity2 = assoc(&inner2, "Bar");
    let entity3 = assoc(&inner3, "Baz");
    case.persist(&[&inner1, &inner2, &inner3, &entity1, &entity2, &entity3]);
    let assoc_class = class("SingleAssociationToIntIdEntity");
    let qb = repository_where(&case, &assoc_class, "e.entity IN (1, 2)", None);
    let field = case.create(php_array![
        "em" => "default",
        "class" => assoc_class,
        "query_builder" => qb,
        "choice_label" => "name",
    ]);
    assert_disallowed(&field, "3");
}

#[rstest]
fn testDisallowChoicesThatAreNotIncludedQueryBuilderAsClosureSingleIdentifier(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    let entity3 = entity("SingleIntIdEntity", 3, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
    let field = case.create(single_ident_options(&php_array![
        "query_builder" => query_builder_closure("e.id IN (1, 2)"),
        "choice_label" => "name",
    ]));
    assert_disallowed(&field, "3");
}

#[rstest]
fn testDisallowChoicesThatAreNotIncludedQueryBuilderAsClosureCompositeIdentifier(case: Case) {
    let entity1 = composite(10, 20, "Foo");
    let entity2 = composite(30, 40, "Bar");
    let entity3 = composite(50, 60, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
    let field = case.create(php_array![
        "em" => "default",
        "class" => class("CompositeIntIdEntity"),
        "query_builder" => query_builder_closure("e.id1 IN (10, 50)"),
        "choice_label" => "name",
    ]);
    assert_disallowed(&field, "2");
}

#[rstest]
fn testSubmitSingleStringIdentifier(case: Case) {
    let entity1 = string_id("foo", "Foo");
    case.persist(&[&entity1]);
    let field = case.create(options(&class("SingleStringIdEntity"), false, false));
    field.submit(Value::from("foo"), true).unwrap();
    assert!(field.is_synchronized());
    assert_same(&object(&entity1), &field.get_data().unwrap());
    assert_same(&Value::from("foo"), &field.get_view_data().unwrap());
}

#[rstest]
fn testSubmitCompositeStringIdentifier(case: Case) {
    let entity1 = composite_string("foo1", "foo2", "Foo");
    case.persist(&[&entity1]);
    let field = case.create(options(&class("CompositeStringIdEntity"), false, false));
    // the collection key is used here
    field.submit(Value::from("0"), true).unwrap();
    assert!(field.is_synchronized());
    assert_same(&object(&entity1), &field.get_data().unwrap());
    assert_same(&Value::from("0"), &field.get_view_data().unwrap());
}

/// `testLoaderCaching*`: three fields over one query, as a builder and as
/// closures; all three get the same `LazyChoiceList`.
fn loader_caching(case: &Case, query_builders: [Value; 3]) {
    let mut builder = forms::create_form_factory_builder();
    let registry: Arc<dyn ManagerRegistry> = case.registry.clone();
    builder.add_type(Arc::new(EntityType::new(Arc::clone(&registry))));
    builder.add_type_guesser(Arc::new(DoctrineOrmTypeGuesser::new(registry)));
    let factory = builder.get_form_factory();
    let form_builder = factory
        .create_named_builder("form", form_type::CLASS, Value::Null, PhpArray::new())
        .unwrap();
    for (name, qb) in ["property1", "property2", "property3"]
        .into_iter()
        .zip(query_builders)
    {
        form_builder
            .add(
                BuilderChild::Name(name.to_owned()),
                Some(TESTED_TYPE),
                single_ident_options(&php_array!["query_builder" => qb]),
            )
            .unwrap();
    }
    let form = form_builder.get_form().unwrap();
    form.submit(
        Value::from(php_array![
            "property1" => 1_i64,
            "property2" => 1_i64,
            "property3" => 2_i64,
        ]),
        true,
    )
    .unwrap();

    let choice_list = |name: &str| {
        choice_list_of(
            &form
                .get(name)
                .unwrap()
                .get_config()
                .get_attribute("choice_list", Value::Null),
        )
        .expect("a choice list")
    };
    let choice_list1 = choice_list("property1");
    assert!(choice_list1.as_any().is::<LazyChoiceList>());
    assert!(Arc::ptr_eq(&choice_list1, &choice_list("property2")));
    assert!(Arc::ptr_eq(&choice_list1, &choice_list("property3")));
}

/// Persists the three entities of the `testLoaderCaching*` tests.
fn persist_foo_bar_baz(case: &Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    let entity3 = entity("SingleIntIdEntity", 3, "Baz");
    case.persist(&[&entity1, &entity2, &entity3]);
}

#[rstest]
fn testLoaderCaching(case: Case) {
    persist_foo_bar_baz(&case);
    let qb = repository_where(&case, &single_ident_class(), "e.id IN (1, 2)", None);
    loader_caching(
        &case,
        [
            qb,
            query_builder_closure("e.id IN (1, 2)"),
            query_builder_closure("e.id IN (1, 2)"),
        ],
    );
}

/// `$repo->createQueryBuilder('e')->where('e.id = :id')->setParameter('id', 1)`.
fn where_id_parameter(make: MakeQueryBuilder) -> Value {
    query_builder(make, |qb| {
        qb.r#where(vec![Value::from("e.id = :id")])?
            .set_parameter("id", Value::Int(1), None);
        Ok(())
    })
}

#[rstest]
fn testLoaderCachingWithParameters(case: Case) {
    persist_foo_bar_baz(&case);
    let closure = || {
        Callable::new(|arguments| {
            let repository = arguments
                .first()
                .and_then(Value::as_object)
                .and_then(|object| object.downcast_ref::<EntityRepositoryObject>().cloned())
                .expect("an EntityRepository");
            Ok(where_id_parameter(repository.create_query_builder("e")))
        })
        .to_value()
    };
    loader_caching(
        &case,
        [
            where_id_parameter(case.repository_query_builder(&single_ident_class(), "e")),
            closure(),
            closure(),
        ],
    );
}

// The tests of `BaseTypeTestCase`, which the class overrides with its
// `em` and `class` options.

#[rstest]
fn testPassDisabledAsOption(case: Case) {
    let form = case.create_unnamed(single_ident_options(&php_array!["disabled" => true]));
    assert!(form.is_disabled());
}

#[rstest]
fn testPassIdAndNameToView(case: Case) {
    let view = case
        .create(single_ident_options(&PhpArray::new()))
        .create_view(None)
        .unwrap();
    assert_equals(&Value::from("name"), &var(&view, "id"));
    assert_equals(&Value::from("name"), &var(&view, "name"));
    assert_equals(&Value::from("name"), &var(&view, "full_name"));
}

/// `createNamedBuilder('parent', FormType, null, $parent_options)->add('child',
/// TESTED_TYPE, $options)`: the child's view.
fn child_of_parent(case: &Case, parent_options: PhpArray, options: &PhpArray) -> FormViewRef {
    let builder = case.parent_builder(parent_options);
    builder
        .add(
            BuilderChild::Name("child".to_owned()),
            Some(TESTED_TYPE),
            single_ident_options(options),
        )
        .unwrap();
    let view = builder.get_form().unwrap().create_view(None).unwrap();
    child_view(&view, "child")
}

#[rstest]
fn testPassIdAndNameToViewWithParent(case: Case) {
    let view = child_of_parent(&case, PhpArray::new(), &PhpArray::new());
    assert_equals(&Value::from("parent_child"), &var(&view, "id"));
    assert_equals(&Value::from("child"), &var(&view, "name"));
    assert_equals(&Value::from("parent[child]"), &var(&view, "full_name"));
}

#[rstest]
fn testPassIdAndNameToViewWithGrandParent(case: Case) {
    let builder = case.parent_builder(PhpArray::new());
    builder
        .add(
            BuilderChild::Name("child".to_owned()),
            Some(form_type::CLASS),
            PhpArray::new(),
        )
        .unwrap();
    builder
        .get("child")
        .unwrap()
        .add(
            BuilderChild::Name("grand_child".to_owned()),
            Some(TESTED_TYPE),
            single_ident_options(&PhpArray::new()),
        )
        .unwrap();
    let view = builder.get_form().unwrap().create_view(None).unwrap();
    let view = child_view(&child_view(&view, "child"), "grand_child");
    assert_equals(&Value::from("parent_child_grand_child"), &var(&view, "id"));
    assert_equals(&Value::from("grand_child"), &var(&view, "name"));
    assert_equals(
        &Value::from("parent[child][grand_child]"),
        &var(&view, "full_name"),
    );
}

#[rstest]
fn testPassTranslationDomainToView(case: Case) {
    let view = case
        .create_unnamed(single_ident_options(
            &php_array!["translation_domain" => "domain"],
        ))
        .create_view(None)
        .unwrap();
    assert_same(&Value::from("domain"), &var(&view, "translation_domain"));
}

#[rstest]
fn testInheritTranslationDomainFromParent(case: Case) {
    let view = child_of_parent(
        &case,
        php_array!["translation_domain" => "domain"],
        &PhpArray::new(),
    );
    assert_equals(&Value::from("domain"), &var(&view, "translation_domain"));
}

#[rstest]
fn testPreferOwnTranslationDomain(case: Case) {
    let view = child_of_parent(
        &case,
        php_array!["translation_domain" => "parent_domain"],
        &php_array!["translation_domain" => "domain"],
    );
    assert_equals(&Value::from("domain"), &var(&view, "translation_domain"));
}

#[rstest]
fn testDefaultTranslationDomain(case: Case) {
    let view = child_of_parent(&case, PhpArray::new(), &PhpArray::new());
    assert_same(&Value::Null, &var(&view, "translation_domain"));
}

/// `testPass{Label,Help,Attr}TranslationParametersToView`.
#[rstest]
#[case::testPassLabelTranslationParametersToView("label_translation_parameters")]
#[case::testPassHelpTranslationParametersToView("help_translation_parameters")]
#[case::testPassAttrTranslationParametersToView("attr_translation_parameters")]
fn pass_translation_parameters_to_view(case: Case, #[case] option: &str) {
    let mut options = php_array!["%param%" => "value"];
    options = php_array![option => options];
    let view = case
        .create_unnamed(single_ident_options(&options))
        .create_view(None)
        .unwrap();
    assert_same(
        &Value::from(php_array!["%param%" => "value"]),
        &var(&view, option),
    );
}

/// `testInherit{Label,Help,Attr}TranslationParametersFromParent`.
#[rstest]
#[case::testInheritLabelTranslationParametersFromParent("label_translation_parameters")]
#[case::testInheritHelpTranslationParametersFromParent("help_translation_parameters")]
#[case::testInheritAttrTranslationParametersFromParent("attr_translation_parameters")]
fn inherit_translation_parameters_from_parent(case: Case, #[case] option: &str) {
    let view = child_of_parent(
        &case,
        php_array![option => php_array!["%param%" => "value"]],
        &PhpArray::new(),
    );
    assert_equals(
        &Value::from(php_array!["%param%" => "value"]),
        &var(&view, option),
    );
}

/// `testPreferOwn{Label,Help,Attr}TranslationParameters`.
#[rstest]
#[case::testPreferOwnLabelTranslationParameters("label_translation_parameters")]
#[case::testPreferOwnHelpTranslationParameters("help_translation_parameters")]
#[case::testPreferOwnAttrTranslationParameters("attr_translation_parameters")]
fn prefer_own_translation_parameters(case: Case, #[case] option: &str) {
    let view = child_of_parent(
        &case,
        php_array![option => php_array![
            "%parent_param%" => "parent_value",
            "%override_param%" => "parent_override_value",
        ]],
        &php_array![option => php_array!["%override_param%" => "child_value"]],
    );
    assert_equals(
        &Value::from(php_array![
            "%parent_param%" => "parent_value",
            "%override_param%" => "child_value",
        ]),
        &var(&view, option),
    );
}

/// `testDefault{Label,Help,Attr}TranslationParameters`.
#[rstest]
#[case::testDefaultLabelTranslationParameters("label_translation_parameters")]
#[case::testDefaultHelpTranslationParameters("help_translation_parameters")]
#[case::testDefaultAttrTranslationParameters("attr_translation_parameters")]
fn default_translation_parameters(case: Case, #[case] option: &str) {
    let view = child_of_parent(&case, PhpArray::new(), &PhpArray::new());
    assert_equals(&Value::from(PhpArray::new()), &var(&view, option));
}

#[rstest]
fn testPassLabelToView(case: Case) {
    let view = case
        .factory
        .create_named(
            "__test___field",
            TESTED_TYPE,
            Value::Null,
            single_ident_options(&php_array!["label" => "My label"]),
        )
        .unwrap()
        .create_view(None)
        .unwrap();
    assert_same(&Value::from("My label"), &var(&view, "label"));
}

#[rstest]
fn testPassMultipartFalseToView(case: Case) {
    let view = case
        .create_unnamed(single_ident_options(&PhpArray::new()))
        .create_view(None)
        .unwrap();
    assert_same(&Value::Bool(false), &var(&view, "multipart"));
}

/// `testSubmitNull` and `testSubmitNullExpanded`.
#[rstest]
#[case::testSubmitNull(false)]
#[case::testSubmitNullExpanded(true)]
fn submit_null(case: Case, #[case] expanded: bool) {
    let mut options = PhpArray::new();
    if expanded {
        options.insert("expanded", Value::Bool(true));
    }
    let form = case.create_unnamed(single_ident_options(&options));
    form.submit(Value::Null, true).unwrap();
    assert_same(&Value::Null, &form.get_data().unwrap());
    assert_same(&Value::Null, &form.get_norm_data().unwrap());
    // View data is always a string
    assert_same(&Value::from(""), &form.get_view_data().unwrap());
}

/// `testSubmitNullMultiple` and `testSubmitNullExpandedMultiple`.
#[rstest]
#[case::testSubmitNullMultiple(false)]
#[case::testSubmitNullExpandedMultiple(true)]
fn submit_null_multiple(case: Case, #[case] expanded: bool) {
    let mut options = php_array!["multiple" => true];
    if expanded {
        options.insert("expanded", Value::Bool(true));
    }
    let form = case.create_unnamed(single_ident_options(&options));
    form.submit(Value::Null, true).unwrap();
    assert_collection(&[], &form.get_data().unwrap());
    assert_collection(&[], &form.get_norm_data().unwrap());
    // View data is always an array
    assert_same(
        &Value::from(PhpArray::new()),
        &form.get_view_data().unwrap(),
    );
}

/// `setData($data)` on a multiple field, then `submit(null)`: the data is
/// an empty array.
fn set_data_submit_null_multiple(case: &Case, data: Value) {
    let form = case.create_unnamed(single_ident_options(&php_array!["multiple" => true]));
    form.set_data(data).unwrap();
    form.submit(Value::Null, true).unwrap();
    assert!(matches!(form.get_data().unwrap(), Value::Array(_)));
    assert_equals(&Value::from(PhpArray::new()), &form.get_data().unwrap());
    assert_equals(
        &Value::from(PhpArray::new()),
        &form.get_norm_data().unwrap(),
    );
    // View data is always an array
    assert_same(
        &Value::from(PhpArray::new()),
        &form.get_view_data().unwrap(),
    );
}

#[rstest]
fn testSetDataEmptyArraySubmitNullMultiple(case: Case) {
    set_data_submit_null_multiple(&case, Value::from(PhpArray::new()));
}

#[rstest]
fn testSetDataNonEmptyArraySubmitNullMultiple(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    case.persist(&[&entity1]);
    set_data_submit_null_multiple(&case, list(&[&entity1]));
}

#[rstest]
fn testSubmitNullUsesDefaultEmptyData(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    case.persist(&[&entity1]);
    let form = case.create_unnamed(single_ident_options(&php_array!["empty_data" => "1"]));
    form.submit(Value::Null, true).unwrap();
    assert_same(&Value::from("1"), &form.get_view_data().unwrap());
    assert_same(&object(&entity1), &form.get_norm_data().unwrap());
    assert_same(&object(&entity1), &form.get_data().unwrap());
}

#[rstest]
fn testSubmitNullMultipleUsesDefaultEmptyData(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    case.persist(&[&entity1]);
    let form = case.create_unnamed(single_ident_options(&php_array![
        "multiple" => true,
        "empty_data" => php_array!["1"],
    ]));
    form.submit(Value::Null, true).unwrap();
    assert_same(
        &Value::from(php_array!["1"]),
        &form.get_view_data().unwrap(),
    );
    assert_collection(&[&entity1], &form.get_norm_data().unwrap());
    assert_collection(&[&entity1], &form.get_data().unwrap());
}

/// `$form->add($name, TESTED_TYPE, $options)`.
fn add(form: &FormRef, name: &str, options: &PhpArray) {
    form.add(
        FormChild::Name(name.to_owned()),
        Some(TESTED_TYPE),
        &single_ident_options(options),
    )
    .unwrap();
}

#[rstest]
fn testWithSameLoaderAndDifferentChoiceValueCallbacks(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let form = case.create_form(Value::Null);
    add(&form, "entity_one", &PhpArray::new());
    let choice_value = Callable::new(|arguments| {
        let choice = arguments.first().cloned().unwrap_or(Value::Null);
        Ok(if choice.is_truthy() {
            property(&choice, "name")
        } else {
            Value::from("")
        })
    });
    add(
        &form,
        "entity_two",
        &php_array!["choice_value" => choice_value.to_value()],
    );
    let view = form.create_view(None).unwrap();

    let one = var(&child_view(&view, "entity_one"), "choices");
    assert_same(&Value::from("1"), &choice_value_at(&one, 1_i64));
    assert_same(&Value::from("2"), &choice_value_at(&one, 2_i64));
    let two = var(&child_view(&view, "entity_two"), "choices");
    assert_same(&Value::from("Foo"), &choice_value_at(&two, "Foo"));
    assert_same(&Value::from("Bar"), &choice_value_at(&two, "Bar"));
}

/// `['entity_one' => $entity]`.
fn entity_one(entity: &Object) -> Value {
    Value::from(php_array!["entity_one" => object(entity)])
}

#[rstest]
fn testEmptyChoicesWhenLazy(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let form = case.create_form(Value::Null);
    add(&form, "entity_one", &php_array!["choice_lazy" => true]);
    let view = form.create_view(None).unwrap();
    assert_eq!(0, count(&var(&child_view(&view, "entity_one"), "choices")));
}

#[rstest]
fn testLoadedChoicesWhenLazyAndBoundData(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let form = case.create_form(entity_one(&entity1));
    add(&form, "entity_one", &php_array!["choice_lazy" => true]);
    let view = form.create_view(None).unwrap();
    let choices = var(&child_view(&view, "entity_one"), "choices");
    assert_eq!(1, count(&choices));
    assert_same(&Value::from("1"), &choice_value_at(&choices, 1_i64));
}

#[rstest]
fn testLoadedChoicesWhenLazyAndSubmittedData(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let form = case.create_form(Value::Null);
    add(&form, "entity_one", &php_array!["choice_lazy" => true]);
    form.submit(Value::from(php_array!["entity_one" => "2"]), true)
        .unwrap();
    let view = form.create_view(None).unwrap();
    let choices = var(&child_view(&view, "entity_one"), "choices");
    assert_eq!(1, count(&choices));
    assert_same(&Value::from("2"), &choice_value_at(&choices, 2_i64));
}

#[rstest]
fn testEmptyChoicesWhenLazyAndEmptyDataIsSubmitted(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let form = case.create_form(entity_one(&entity1));
    add(&form, "entity_one", &php_array!["choice_lazy" => true]);
    form.submit(Value::from(PhpArray::new()), true).unwrap();
    let view = form.create_view(None).unwrap();
    assert_eq!(0, count(&var(&child_view(&view, "entity_one"), "choices")));
}

#[rstest]
fn testErrorOnSubmitInvalidValuesWhenLazyAndCustomQueryBuilder(case: Case) {
    let entity1 = entity("SingleIntIdEntity", 1, "Foo");
    let entity2 = entity("SingleIntIdEntity", 2, "Bar");
    case.persist(&[&entity1, &entity2]);
    let qb = query_builder(case.select_from(&single_ident_class()), |qb| {
        qb.r#where(vec![Value::from("e.id = 2")])?;
        Ok(())
    });
    let form = case.create_form(entity_one(&entity2));
    add(
        &form,
        "entity_one",
        &php_array!["query_builder" => qb, "choice_lazy" => true],
    );
    form.submit(Value::from(php_array!["entity_one" => "1"]), true)
        .unwrap();
    let view = form.create_view(None).unwrap();

    assert_eq!(0, count(&var(&child_view(&view, "entity_one"), "choices")));
    let errors = form.get_errors(true, true).unwrap();
    assert_eq!(1, errors.count());
    let error = errors.iter().next().and_then(|item| item.error()).unwrap();
    assert_eq!("The selected choice is invalid.", error.get_message());
}

/// The `QueryBuilder` object of an application, which answers by name.
#[derive(Debug)]
struct OwnQueryBuilder;

impl PhpObject for OwnQueryBuilder {
    fn class(&self) -> &'static str {
        "Doctrine\\ORM\\QueryBuilder"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

#[test]
fn the_builder_of_an_application_is_read() {
    values::register_query_builder(|value| {
        value.as_object()?.downcast_ref::<OwnQueryBuilder>()?;
        Some(Arc::new(|| Err(Thrown::new("LogicException", "read", 0))))
    });
    let own = Value::new_object(OwnQueryBuilder);

    let make = QueryBuilderObject::make_of(&own).unwrap();

    assert_eq!(make().err().unwrap().message, "read");
}

/// The `QueryBuilder` object of an application for a builder that it gets.
struct WrittenQueryBuilder(MakeQueryBuilder);

impl std::fmt::Debug for WrittenQueryBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WrittenQueryBuilder")
            .finish_non_exhaustive()
    }
}

impl PhpObject for WrittenQueryBuilder {
    fn class(&self) -> &'static str {
        "Doctrine\\ORM\\QueryBuilder"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The builders of the other tests of this program get the object too, and
/// work as before.
#[test]
fn an_application_gives_its_own_builder() {
    values::register_query_builder(|value| {
        let object = value.as_object()?.downcast_ref::<WrittenQueryBuilder>()?;
        Some(Arc::clone(&object.0))
    });
    values::make_query_builders_with(|make| Value::new_object(WrittenQueryBuilder(make)));

    let builder = QueryBuilderObject::value(Arc::new(|| Err(Thrown::new("Error", "made", 0))));

    let object = builder.as_object().unwrap();
    assert!(object.downcast_ref::<WrittenQueryBuilder>().is_some());
    let make = QueryBuilderObject::make_of(&builder).unwrap();
    assert_eq!(make().err().unwrap().message, "made");
}
