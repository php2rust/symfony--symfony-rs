//! The abstract test cases PropertyAccessorArrayAccessTestCase.php and
//! PropertyAccessorCollectionTestCase.php, with their fixture classes. The
//! concrete test files call these with their container (PHP's
//! `getContainer()`), so that each test keeps its upstream name in its
//! own file. PHPUnit's mocks are fixture classes that record their calls.
//!
//! Upstream: symfony/property-access Tests/PropertyAccessorArrayAccessTestCase.php Tests/PropertyAccessorCollectionTestCase.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_property_access::exception::Class;
use php2rs_rustfony_property_access::{
    PathArg, PropertyAccess, PropertyAccessor, PropertyAccessorInterface,
};

use crate::fixtures::{ClassDef, TESTS_NS, getter, method, s};

/// `getContainer(array $array)` and a way to read a container back.
#[derive(Clone, Copy)]
pub struct Container {
    pub make: fn(PhpArray) -> Value,
    pub contents: fn(&Value) -> PhpArray,
}

fn set_up() -> PropertyAccessor {
    PropertyAccessor::default()
}

fn p(path: &str) -> PathArg<'_> {
    PathArg::String(path)
}

fn entries(entries: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, value.clone());
    }
    array
}

fn int_entries(entries: &[(i64, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, s(value));
    }
    array
}

#[track_caller]
fn assert_same(expected: &Value, actual: &Value) {
    assert!(
        expected.identical(actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `assertEquals()` on two arrays: the same keys with loosely equal
/// values, in any order.
#[track_caller]
fn assert_equals(expected: &PhpArray, actual: &PhpArray) {
    assert_eq!(expected.len(), actual.len(), "{expected:?} != {actual:?}");
    for (key, value) in expected.iter() {
        let other = actual.get(key);
        assert!(
            other.is_some_and(
                |o| php2rs_compatibility_tools::value::compare::loose_equals(value, o)
            ),
            "{expected:?} != {actual:?}"
        );
    }
}

pub fn get_valid_property_paths(c: Container) -> Vec<(Value, &'static str, Value)> {
    vec![
        (
            (c.make)(entries(&[("firstName", s("Bernhard"))])),
            "[firstName]",
            s("Bernhard"),
        ),
        (
            (c.make)(entries(&[(
                "person",
                (c.make)(entries(&[("firstName", s("Bernhard"))])),
            )])),
            "[person][firstName]",
            s("Bernhard"),
        ),
    ]
}

pub fn get_invalid_property_paths(c: Container) -> Vec<(Value, &'static str, Value)> {
    vec![
        (
            (c.make)(entries(&[("firstName", s("Bernhard"))])),
            "firstName",
            s("Bernhard"),
        ),
        (
            (c.make)(entries(&[(
                "person",
                (c.make)(entries(&[("firstName", s("Bernhard"))])),
            )])),
            "person.firstName",
            s("Bernhard"),
        ),
    ]
}

pub fn get_value(c: Container) {
    for (collection, path, value) in get_valid_property_paths(c) {
        assert_same(&value, &set_up().get_value(&collection, p(path)).unwrap());
    }
}

pub fn get_value_fails_if_no_such_index(c: Container) {
    let property_accessor = PropertyAccess::create_property_accessor_builder()
        .enable_exception_on_invalid_index()
        .get_property_accessor();

    let object = (c.make)(entries(&[("firstName", s("Bernhard"))]));

    let error = property_accessor
        .get_value(&object, p("[lastName]"))
        .unwrap_err();
    assert!(error.is_a(&Class::NoSuchIndex.name()), "{error}");
}

pub fn set_value(c: Container) {
    for (mut collection, path, _) in get_valid_property_paths(c) {
        let property_accessor = set_up();
        property_accessor
            .set_value(&mut collection, p(path), s("Updated"))
            .unwrap();

        assert_same(
            &s("Updated"),
            &property_accessor.get_value(&collection, p(path)).unwrap(),
        );
    }
}

pub fn is_readable(c: Container) {
    for (collection, path, _) in get_valid_property_paths(c) {
        assert!(set_up().is_readable(&collection, p(path)).unwrap());
    }
}

pub fn is_writable(c: Container) {
    for (collection, path, _) in get_valid_property_paths(c) {
        assert!(set_up().is_writable(&collection, p(path)).unwrap());
    }
}

pub fn is_not_writable(c: Container) {
    for (collection, path, _) in get_invalid_property_paths(c) {
        assert!(!set_up().is_writable(&collection, p(path)).unwrap());
    }
}

fn class(short: &str) -> ClassInfo {
    ClassInfo::new(&format!("{TESTS_NS}{short}"))
}

/// `PropertyAccessorCollectionTestCase_Car`.
fn car() -> ClassDef {
    let info = class("PropertyAccessorCollectionTestCase_Car")
        .property(crate::fixtures::property(
            "axes",
            php2rs_compatibility_tools::value::reflection::Visibility::Private,
        ))
        .method(method("__construct(axes=)"))
        .method(method("addAxis(axis)"))
        .method(method("removeAxis(axis)"))
        .method(method("getAxes()"));
    ClassDef::new(info)
        .body("__construct", crate::fixtures::setter("axes"))
        .body("addAxis", |this, args| {
            this.push("axes", args.first().cloned().unwrap_or_default())?;
            Ok(Value::Null)
        })
        .body("removeAxis", |this, args| {
            let axis = args.first().cloned().unwrap_or_default();
            match this.get("axes")? {
                Value::Array(mut list) => {
                    let found = list
                        .iter()
                        .find(|(_, v)| v.identical(&axis))
                        .map(|(k, _)| k.clone());
                    if let Some(found) = found {
                        list.remove(&found);
                        this.set("axes", Value::Array(list));
                    }
                }
                Value::Object(collection) => {
                    let pairs = collection.traverse().transpose()?.unwrap_or_default();
                    if let Some((found, _)) = pairs.into_iter().find(|(_, v)| v.identical(&axis)) {
                        collection.offset_unset(&found).transpose()?;
                    }
                }
                _ => {}
            }
            Ok(Value::Null)
        })
        .body("getAxes", getter("axes"))
}

fn car_only_adder() -> ClassDef {
    ClassDef::new(
        class("PropertyAccessorCollectionTestCase_CarOnlyAdder")
            .method(method("addAxis(axis)"))
            .method(method("getAxes()")),
    )
}

fn car_only_remover() -> ClassDef {
    ClassDef::new(
        class("PropertyAccessorCollectionTestCase_CarOnlyRemover")
            .method(method("removeAxis(axis)"))
            .method(method("getAxes()")),
    )
}

fn car_no_adder_and_remover() -> ClassDef {
    ClassDef::new(
        class("PropertyAccessorCollectionTestCase_CarNoAdderAndRemover")
            .method(method("getAxes()")),
    )
}

fn composite_car() -> ClassDef {
    ClassDef::new(
        class("PropertyAccessorCollectionTestCase_CompositeCar")
            .method(method("getStructure()"))
            .method(method("setStructure(structure)")),
    )
}

fn car_structure() -> ClassDef {
    ClassDef::new(
        class("PropertyAccessorCollectionTestCase_CarStructure")
            .method(method("addAxis(axis)"))
            .method(method("removeAxis(axis)"))
            .method(method("getAxes()")),
    )
}

/// `createStub()` / `createMock()`: a subclass of `parent` whose methods
/// do what `bodies` say.
fn mock(parent: &ClassDef) -> ClassDef {
    let short = parent
        .info
        .name
        .rsplit('\\')
        .next()
        .unwrap_or_default()
        .to_owned();
    ClassDef::extending(
        ClassInfo::new(&format!("MockObject_{short}_5f2c1a9b")),
        parent,
    )
}

pub fn set_value_calls_adder_and_remover_for_collections(c: Container) {
    let axes_before = (c.make)(int_entries(&[(1, "second"), (3, "fourth"), (4, "fifth")]));
    let axes_merged = (c.make)(int_entries(&[(1, "first"), (2, "second"), (3, "third")]));
    let axes_after = int_entries(&[(1, "second"), (5, "first"), (6, "third")]);
    let axes_merged_copy = (c.contents)(&axes_merged);

    // Don't use a mock in order to test whether the collections are
    // modified while iterating them
    let mut car = car().value(&[axes_before]);

    set_up()
        .set_value(&mut car, p("axes"), axes_merged.clone())
        .unwrap();

    let Value::Object(o) = &car else {
        unreachable!()
    };
    let axes =
        php2rs_compatibility_tools::value::reflection::engine::call(o, "getAxes", &[]).unwrap();
    assert_equals(&axes_after, &(c.contents)(&axes));

    // The passed collection was not modified
    assert_equals(&axes_merged_copy, &(c.contents)(&axes_merged));
}

pub fn set_value_calls_adder_and_remover_for_nested_collections(c: Container) {
    let calls: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
    let axes_before = (c.make)(int_entries(&[(1, "second"), (3, "fourth")]));
    let axes_after = (c.make)(int_entries(&[(0, "first"), (1, "second"), (2, "third")]));

    let record = |name: &'static str, calls: &Arc<Mutex<Vec<(String, Value)>>>| {
        let calls = calls.clone();
        move |_: &crate::fixtures::This<'_>, args: &[Value]| {
            calls
                .lock()
                .unwrap()
                .push((name.to_owned(), args.first().cloned().unwrap_or_default()));
            Ok(Value::Null)
        }
    };
    let getter_calls = calls.clone();
    let before = axes_before;
    let structure = mock(&car_structure())
        .body("getAxes", move |_, _| {
            getter_calls
                .lock()
                .unwrap()
                .push(("getAxes".to_owned(), Value::Null));
            Ok(before.clone())
        })
        .body("removeAxis", record("removeAxis", &calls))
        .body("addAxis", record("addAxis", &calls))
        .value(&[]);
    let mut car = mock(&composite_car())
        .body("getStructure", move |_, _| Ok(structure.clone()))
        .value(&[]);

    set_up()
        .set_value(&mut car, p("structure.axes"), axes_after)
        .unwrap();

    let calls = calls.lock().unwrap();
    let named = |name: &str| -> Vec<Value> {
        calls
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .collect()
    };
    assert_eq!(1, named("getAxes").len());
    let removed = named("removeAxis");
    assert_eq!(1, removed.len());
    assert_same(&s("fourth"), &removed[0]);
    let added = named("addAxis");
    assert_eq!(2, added.len());
    assert_same(&s("first"), &added[0]);
    assert_same(&s("third"), &added[1]);
}

pub fn set_value_fails_if_no_adder_nor_remover_found(c: Container) {
    let axes_before = (c.make)(int_entries(&[(1, "second"), (3, "fourth")]));
    let axes_after = (c.make)(int_entries(&[(0, "first"), (1, "second"), (2, "third")]));
    let stub =
        mock(&car_no_adder_and_remover()).body("getAxes", move |_, _| Ok(axes_before.clone()));
    let class_name = stub.info.name.clone();
    let mut car = stub.value(&[]);

    let error = set_up()
        .set_value(&mut car, p("axes"), axes_after)
        .unwrap_err();
    assert!(error.is_a(&Class::NoSuchProperty.name()), "{error}");
    assert_eq!(
        format!("Could not determine access type for property \"axes\" in class \"{class_name}\"."),
        error.message
    );
}

pub fn is_writable_returns_true_if_adder_and_remover_exists() {
    let car = car().value(&[]);
    assert!(set_up().is_writable(&car, p("axes")).unwrap());
}

pub fn is_writable_returns_false_if_only_adder_exists() {
    let car = car_only_adder().value(&[]);
    assert!(!set_up().is_writable(&car, p("axes")).unwrap());
}

pub fn is_writable_returns_false_if_only_remover_exists() {
    let car = car_only_remover().value(&[]);
    assert!(!set_up().is_writable(&car, p("axes")).unwrap());
}

pub fn is_writable_returns_false_if_no_adder_nor_remover_exists() {
    let car = car_no_adder_and_remover().value(&[]);
    assert!(!set_up().is_writable(&car, p("axes")).unwrap());
}

pub fn set_value_fails_if_adder_and_remover_exist_but_value_is_not_traversable() {
    let mut car = car().value(&[]);

    let error = set_up()
        .set_value(&mut car, p("axes"), s("Not an array or Traversable"))
        .unwrap_err();
    assert!(error.is_a(&Class::NoSuchProperty.name()), "{error}");
    assert!(
        error.message.contains(&format!(
            "The property \"axes\" in class \"{TESTS_NS}PropertyAccessorCollectionTestCase_Car\" can be defined with the methods \"addAxis()\", \"removeAxis()\" but the new value must be an array or an instance of \\Traversable."
        )),
        "{}",
        error.message
    );
}
