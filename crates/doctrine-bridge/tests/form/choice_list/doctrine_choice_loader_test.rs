//! Tests/Form/ChoiceList/DoctrineChoiceLoaderTest.php.
//!
//! `[$idReader, 'getIdValue']` value callables are closures bound to the
//! id reader here (form callables are closures).
//!
//! Upstream: symfony/doctrine-bridge Tests/Form/ChoiceList/DoctrineChoiceLoaderTest.php

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_doctrine_bridge::form::choice_list::id_reader::id_reader_value;
use php2rs_rustfony_doctrine_bridge::form::choice_list::{
    DoctrineChoiceLoader, EntityLoaderRef, IdReaderRef,
};
use php2rust_doctrine_orm::mapping::class_metadata::ClassMetadata;
use rstest::{fixture, rstest};
use symfony_form::callable::Callable;
use symfony_form::choice_list::array_choice_list::ArrayChoiceList;
use symfony_form::choice_list::choice_list_interface::ChoiceListInterface;
use symfony_form::choice_list::loader::choice_loader_interface::ChoiceLoaderInterface;

use crate::mocks::{MockEntityLoader, MockIdReader, MockRepository, StubObjectManager};

const CLASS: &str = "stdClass";
const NOT_OPTIMIZABLE: &str = "Not defining the IdReader explicitly as a value callback when the query can be optimized is not supported.";

struct Case {
    om: Arc<StubObjectManager>,
    repository: Arc<MockRepository>,
    id_reader: Arc<MockIdReader>,
    obj1: Value,
    obj2: Value,
    obj3: Value,
}

/// `setUp()`.
#[fixture]
fn case() -> Case {
    let obj1 = StdClass::object(php_array!["name" => "A"]);
    let obj2 = StdClass::object(php_array!["name" => "B"]);
    let obj3 = StdClass::object(php_array!["name" => "C"]);
    let repository = Arc::new(MockRepository {
        all: Mutex::new(vec![object(&obj1), object(&obj2), object(&obj3)]),
        ..MockRepository::default()
    });
    let om = Arc::new(StubObjectManager {
        repository: Arc::clone(&repository),
        metadata: Arc::new(ClassMetadata::new(CLASS, None, None)),
    });
    Case {
        om,
        repository,
        id_reader: Arc::new(MockIdReader {
            single_id: true,
            ..MockIdReader::default()
        }),
        obj1,
        obj2,
        obj3,
    }
}

fn object(value: &Value) -> Object {
    value.as_object().unwrap().clone()
}

fn list(values: &[&Value]) -> PhpArray {
    PhpArray::list(values.iter().map(|v| (*v).clone()))
}

fn strings(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().map(|v| Value::from(*v)))
}

fn assert_same(expected: &PhpArray, actual: &PhpArray) {
    assert!(
        Value::Array(expected.clone()).identical(&Value::Array(actual.clone())),
        "{expected:?} !== {actual:?}"
    );
}

/// `static fn ($choice) => $choice->name`.
fn name() -> Callable {
    Callable::new(|arguments| {
        Ok(arguments[0]
            .as_object()
            .unwrap()
            .properties()
            .get(&"name".into())
            .cloned()
            .unwrap_or_default())
    })
}

/// `[$idReader, 'getIdValue']`.
fn id_value(reader: &Arc<MockIdReader>) -> Callable {
    let shared: IdReaderRef = Arc::clone(reader) as IdReaderRef;
    let this = id_reader_value(Arc::clone(&shared));
    Callable::bound(this, move |arguments| {
        Ok(Value::from(
            shared.get_id_value(arguments.first())?.as_str(),
        ))
    })
}

impl Case {
    fn loader(
        &self,
        id_reader: Option<IdReaderRef>,
        object_loader: Option<EntityLoaderRef>,
    ) -> DoctrineChoiceLoader {
        DoctrineChoiceLoader::new(Arc::clone(&self.om) as _, CLASS, id_reader, object_loader)
            .unwrap()
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "the loader takes an optional id reader"
    )]
    fn id_reader(&self) -> Option<IdReaderRef> {
        Some(Arc::clone(&self.id_reader) as IdReaderRef)
    }
}

#[rstest]
fn testLoadChoiceList(case: Case) {
    let loader = case.loader(case.id_reader(), None);
    let value = name();

    let expected =
        php_array!["A" => case.obj1.clone(), "B" => case.obj2.clone(), "C" => case.obj3.clone()];

    assert_same(
        &expected,
        &loader
            .load_choice_list(Some(&value))
            .unwrap()
            .get_choices()
            .unwrap(),
    );

    // no further loads on subsequent calls

    assert_same(
        &expected,
        &loader
            .load_choice_list(Some(&value))
            .unwrap()
            .get_choices()
            .unwrap(),
    );
    assert_eq!(1, case.repository.find_all_calls());
}

#[rstest]
fn testLoadChoiceListUsesObjectLoaderIfAvailable(case: Case) {
    let object_loader = Arc::new(MockEntityLoader {
        entities: list(&[&case.obj1, &case.obj2, &case.obj3]),
        ..MockEntityLoader::default()
    });
    let loader = case.loader(case.id_reader(), Some(Arc::clone(&object_loader) as _));

    let choice_list =
        ArrayChoiceList::new(&list(&[&case.obj1, &case.obj2, &case.obj3]), None).unwrap();

    let loaded = loader.load_choice_list(None).unwrap();
    assert_same(
        &choice_list.get_choices().unwrap(),
        &loaded.get_choices().unwrap(),
    );
    assert_same(
        &choice_list.get_values().unwrap(),
        &loaded.get_values().unwrap(),
    );

    // no further loads on subsequent calls
    let again = loader.load_choice_list(None).unwrap();
    assert_same(
        &loaded.get_choices().unwrap(),
        &again.get_choices().unwrap(),
    );

    assert_eq!(0, case.repository.find_all_calls());
    assert_eq!(1, object_loader.get_entities_calls.load(Ordering::SeqCst));
}

#[rstest]
fn testLoadValuesForChoices(case: Case) {
    let loader = case.loader(None, None);

    let choices = list(&[&case.obj2, &case.obj3]);
    assert_same(
        &strings(&["1", "2"]),
        &loader.load_values_for_choices(&choices, None).unwrap(),
    );

    // no further loads on subsequent calls

    assert_same(
        &strings(&["1", "2"]),
        &loader.load_values_for_choices(&choices, None).unwrap(),
    );
    assert_eq!(1, case.repository.find_all_calls());
}

#[rstest]
fn testLoadValuesForChoicesDoesNotLoadIfEmptyChoices(case: Case) {
    let loader = case.loader(case.id_reader(), None);

    assert_same(
        &PhpArray::new(),
        &loader
            .load_values_for_choices(&PhpArray::new(), None)
            .unwrap(),
    );
    assert_eq!(0, case.repository.find_all_calls());
}

#[rstest]
fn testLoadValuesForChoicesDoesNotLoadIfSingleIntId(case: Case) {
    let id_reader = Arc::new(MockIdReader {
        single_id: true,
        ..MockIdReader::default()
    });
    let loader = case.loader(Some(Arc::clone(&id_reader) as _), None);

    let error = loader
        .load_values_for_choices(&list(&[&case.obj2]), None)
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Form\\Exception\\LogicException"));
    assert_eq!(NOT_OPTIMIZABLE, error.to_thrown().message.to_string());

    assert_eq!(0, case.repository.find_all_calls());
    assert_eq!(0, id_reader.get_id_value_calls.load(Ordering::SeqCst));
}

#[rstest]
fn testLoadValuesForChoicesDoesNotLoadIfSingleIntIdAndValueGiven(case: Case) {
    let loader = case.loader(case.id_reader(), None);

    assert_same(
        &strings(&["B"]),
        &loader
            .load_values_for_choices(&list(&[&case.obj2]), Some(&name()))
            .unwrap(),
    );
    assert_eq!(0, case.repository.find_all_calls());
}

#[rstest]
fn testLoadValuesForChoicesDoesNotLoadIfValueIsIdReader(case: Case) {
    let id_reader = Arc::new(MockIdReader {
        single_id: true,
        id_values: vec![(case.obj2.clone(), "2".to_owned())],
        ..MockIdReader::default()
    });
    let loader = case.loader(Some(Arc::clone(&id_reader) as _), None);

    let value = id_value(&id_reader);

    assert_same(
        &strings(&["2"]),
        &loader
            .load_values_for_choices(&list(&[&case.obj2]), Some(&value))
            .unwrap(),
    );
    assert_eq!(0, case.repository.find_all_calls());
    assert_eq!(1, id_reader.get_id_value_calls.load(Ordering::SeqCst));
}

#[rstest]
fn testLoadChoicesForValues(case: Case) {
    let loader = case.loader(None, None);

    let values = strings(&["1", "2"]);
    let expected = list(&[&case.obj2, &case.obj3]);
    assert_same(
        &expected,
        &loader.load_choices_for_values(&values, None).unwrap(),
    );

    // no further loads on subsequent calls

    assert_same(
        &expected,
        &loader.load_choices_for_values(&values, None).unwrap(),
    );
    assert_eq!(1, case.repository.find_all_calls());
}

#[rstest]
fn testLoadChoicesForValuesDoesNotLoadIfEmptyValues(case: Case) {
    let loader = case.loader(case.id_reader(), None);

    assert_same(
        &PhpArray::new(),
        &loader
            .load_choices_for_values(&PhpArray::new(), None)
            .unwrap(),
    );
    assert_eq!(0, case.repository.find_all_calls());
}

#[rstest]
fn testLegacyLoadChoicesForValuesLoadsOnlyChoicesIfValueUseIdReader(case: Case) {
    let object_loader = Arc::new(MockEntityLoader::default());
    let id_reader = Arc::new(MockIdReader {
        single_id: true,
        id_field: "idField".to_owned(),
        ..MockIdReader::default()
    });
    let loader = case.loader(
        Some(Arc::clone(&id_reader) as _),
        Some(Arc::clone(&object_loader) as _),
    );

    let error = loader
        .load_choices_for_values(&php_array![4 => "3", 7 => "2"], None)
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Form\\Exception\\LogicException"));
    assert_eq!(NOT_OPTIMIZABLE, error.to_thrown().message.to_string());

    assert_eq!(0, case.repository.find_all_calls());
    assert!(object_loader.by_ids.lock().unwrap().is_empty());
}

#[rstest]
fn testLoadChoicesForValuesLoadsOnlyChoicesIfValueUseIdReader(case: Case) {
    let object_loader = Arc::new(MockEntityLoader {
        entities: list(&[&case.obj2, &case.obj3]),
        ..MockEntityLoader::default()
    });
    let id_reader = Arc::new(MockIdReader {
        single_id: true,
        id_field: "idField".to_owned(),
        id_values: vec![
            (case.obj2.clone(), "2".to_owned()),
            (case.obj3.clone(), "3".to_owned()),
        ],
        ..MockIdReader::default()
    });
    let loader = case.loader(
        Some(Arc::clone(&id_reader) as _),
        Some(Arc::clone(&object_loader) as _),
    );

    let values = php_array![4 => "3", 7 => "2"];
    assert_same(
        &php_array![4 => case.obj3.clone(), 7 => case.obj2.clone()],
        &loader
            .load_choices_for_values(&values, Some(&id_value(&id_reader)))
            .unwrap(),
    );

    assert_eq!(0, case.repository.find_all_calls());
    let calls = object_loader.by_ids.lock().unwrap();
    assert_eq!(1, calls.len());
    assert_eq!("idField", calls[0].0);
    assert_same(&values, &calls[0].1);
}

#[rstest]
fn testLoadChoicesForValuesLoadsAllIfSingleIntIdAndValueGiven(case: Case) {
    let loader = case.loader(case.id_reader(), None);

    assert_same(
        &list(&[&case.obj2]),
        &loader
            .load_choices_for_values(&strings(&["B"]), Some(&name()))
            .unwrap(),
    );
    assert_eq!(1, case.repository.find_all_calls());
}

#[rstest]
fn testLoadChoicesForValuesLoadsOnlyChoicesIfValueIsIdReader(case: Case) {
    let object_loader = Arc::new(MockEntityLoader {
        entities: list(&[&case.obj2, &case.obj3]),
        ..MockEntityLoader::default()
    });
    let id_reader = Arc::new(MockIdReader {
        single_id: true,
        id_field: "idField".to_owned(),
        id_values: vec![
            (case.obj2.clone(), "2".to_owned()),
            (case.obj3.clone(), "3".to_owned()),
        ],
        ..MockIdReader::default()
    });
    let loader = case.loader(
        Some(Arc::clone(&id_reader) as _),
        Some(Arc::clone(&object_loader) as _),
    );

    assert_same(
        &list(&[&case.obj2]),
        &loader
            .load_choices_for_values(&strings(&["2"]), Some(&id_value(&id_reader)))
            .unwrap(),
    );

    assert_eq!(0, case.repository.find_all_calls());
    let calls = object_loader.by_ids.lock().unwrap();
    assert_eq!("idField", calls[0].0);
    assert_same(&strings(&["2"]), &calls[0].1);
}

#[rstest]
fn testPassingIdReaderWithoutSingleIdEntity(case: Case) {
    let id_reader = Arc::new(MockIdReader::default());

    let error = DoctrineChoiceLoader::new(
        Arc::clone(&case.om) as _,
        CLASS,
        Some(Arc::clone(&id_reader) as _),
        Some(Arc::new(MockEntityLoader::default()) as _),
    )
    .unwrap_err()
    .to_thrown();
    assert_eq!("InvalidArgumentException", error.class);
    assert_eq!(
        "The \"$idReader\" argument of \"Symfony\\Bridge\\Doctrine\\Form\\ChoiceList\\DoctrineChoiceLoader::__construct\" must be null when the query cannot be optimized because of composite id fields.",
        error.message.to_string()
    );
    assert_eq!(1, id_reader.is_single_id_calls.load(Ordering::SeqCst));
    assert_eq!(0, case.repository.find_all_calls());
}
