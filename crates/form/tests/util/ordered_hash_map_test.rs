//! Port of OrderedHashMapTest.php. `iterator_to_array($map)` reads the
//! map through its iterator.
//!
//! Upstream: symfony/form Tests/Util/OrderedHashMapTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_form::util::OrderedHashMap;

/// `iterator_to_array($map)`.
fn iterator_to_array(map: &OrderedHashMap<Value>) -> PhpArray {
    let mut array = PhpArray::new();
    let mut it = map.get_iterator();
    it.rewind();
    while it.valid() {
        if let (Some(key), Some(value)) = (it.key(), it.current()) {
            array.insert(Key::from_bytes(key.as_bytes()), value);
        }
        it.next();
    }
    array
}

/// An array literal.
fn array(elements: Vec<(Key, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in elements {
        array.insert(key, value);
    }
    array
}

#[test]
fn testGet() -> Result<(), Thrown> {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(Some(Key::from("first")), Value::Int(1));
    assert_eq!(Value::Int(1), map.offset_get(&Key::from("first"))?);
    Ok(())
}

#[test]
fn testGetNonExistingFails() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    let error = map.offset_get(&Key::from("first")).err();
    assert_eq!(
        Some("OutOfBoundsException"),
        error.as_ref().map(|e| e.class.as_str())
    );
}

#[test]
fn testInsertStringKeys() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(Some(Key::from("first")), Value::Int(1));
    map.offset_set(Some(Key::from("second")), Value::Int(2));
    assert_eq!(
        array(vec![
            (Key::from("first"), Value::Int(1)),
            (Key::from("second"), Value::Int(2))
        ]),
        iterator_to_array(&map)
    );
}

#[test]
fn testInsertNullKeys() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(None, Value::Int(1));
    map.offset_set(Some(Key::from("foo")), Value::Int(2));
    map.offset_set(None, Value::Int(3));
    assert_eq!(
        array(vec![
            (Key::Int(0), Value::Int(1)),
            (Key::from("foo"), Value::Int(2)),
            (Key::Int(1), Value::Int(3))
        ]),
        iterator_to_array(&map)
    );
}

#[test]
fn testInsertLooselyEqualKeys() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(
        Some(Key::from("1 as a string")),
        Value::from("1 as a string"),
    );
    map.offset_set(Some(Key::Int(1)), Value::Int(1));
    assert_eq!(
        array(vec![
            (Key::from("1 as a string"), Value::from("1 as a string")),
            (Key::Int(1), Value::Int(1))
        ]),
        iterator_to_array(&map)
    );
}

#[test]
fn testUpdateDoesNotChangeElementPosition() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(Some(Key::from("first")), Value::Int(1));
    map.offset_set(Some(Key::from("second")), Value::Int(2));
    map.offset_set(Some(Key::from("first")), Value::Int(1));
    assert_eq!(
        array(vec![
            (Key::from("first"), Value::Int(1)),
            (Key::from("second"), Value::Int(2))
        ]),
        iterator_to_array(&map)
    );
}

#[test]
fn testIsset() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(Some(Key::from("first")), Value::Int(1));
    assert!(map.offset_exists(&Key::from("first")));
}

#[test]
fn testIssetReturnsFalseForNonExisting() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    assert!(!map.offset_exists(&Key::from("first")));
}

#[test]
fn testIssetReturnsFalseForNull() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(Some(Key::from("first")), Value::Null);
    assert!(!map.offset_exists(&Key::from("first")));
}

#[test]
fn testUnset() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(Some(Key::from("first")), Value::Int(1));
    map.offset_set(Some(Key::from("second")), Value::Int(2));
    map.offset_unset(&Key::from("first"));
    assert_eq!(
        array(vec![(Key::from("second"), Value::Int(2))]),
        iterator_to_array(&map)
    );
}

#[test]
fn testUnsetFromLooselyEqualKeysHashMap() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(
        Some(Key::from("1 as a string")),
        Value::from("1 as a string"),
    );
    map.offset_set(Some(Key::Int(1)), Value::Int(1));
    map.offset_unset(&Key::Int(1));
    assert_eq!(
        array(vec![(
            Key::from("1 as a string"),
            Value::from("1 as a string")
        )]),
        iterator_to_array(&map)
    );
}

#[test]
fn testUnsetFromLooselyEqualNumericStringKeysHashMap() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(Some(Key::from("01")), Value::from("first"));
    map.offset_set(Some(Key::from("1")), Value::from("second"));
    map.offset_set(Some(Key::from("1e1")), Value::from("third"));
    map.offset_set(Some(Key::from("10")), Value::from("fourth"));

    map.offset_unset(&Key::from("1"));
    map.offset_unset(&Key::from("10"));

    assert_eq!(
        array(vec![
            (Key::from("01"), Value::from("first")),
            (Key::from("1e1"), Value::from("third")),
        ]),
        iterator_to_array(&map)
    );
    assert_eq!(2, map.count());
}

#[test]
fn testUnsetNonExistingSucceeds() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(Some(Key::from("second")), Value::Int(2));
    map.offset_unset(&Key::from("first"));
    assert_eq!(
        array(vec![(Key::from("second"), Value::Int(2))]),
        iterator_to_array(&map)
    );
}

#[test]
fn testEmptyIteration() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    let mut it = map.get_iterator();
    it.rewind();
    assert!(!it.valid());
    assert_eq!(None, it.key());
    assert_eq!(None, it.current());
}

#[test]
fn testIterationSupportsInsertion() {
    let map = OrderedHashMap::<Value>::new(vec![(Key::from("first"), Value::Int(1))]);
    let mut it = map.get_iterator();
    it.rewind();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("first")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    // dynamic modification
    map.offset_set(Some(Key::from("added")), Value::Int(2));
    // iterator is unchanged
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("first")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    // continue iteration
    it.next();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("added")), it.key());
    assert_eq!(Some(Value::Int(2)), it.current());
    // end of map
    it.next();
    assert!(!it.valid());
    assert_eq!(None, it.key());
    assert_eq!(None, it.current());
}

#[test]
fn testIterationSupportsDeletionAndInsertion() {
    let map = OrderedHashMap::<Value>::new(vec![
        (Key::from("first"), Value::Int(1)),
        (Key::from("removed"), Value::Int(2)),
    ]);
    let mut it = map.get_iterator();
    it.rewind();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("first")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    // dynamic modification
    map.offset_unset(&Key::from("removed"));
    map.offset_set(Some(Key::from("added")), Value::Int(3));
    // iterator is unchanged
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("first")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    // continue iteration
    it.next();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("added")), it.key());
    assert_eq!(Some(Value::Int(3)), it.current());
    // end of map
    it.next();
    assert!(!it.valid());
    assert_eq!(None, it.key());
    assert_eq!(None, it.current());
}

#[test]
fn testIterationSupportsDeletionOfCurrentElement() {
    let map = OrderedHashMap::<Value>::new(vec![
        (Key::from("removed"), Value::Int(1)),
        (Key::from("next"), Value::Int(2)),
    ]);
    let mut it = map.get_iterator();
    it.rewind();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("removed")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    map.offset_unset(&Key::from("removed"));
    // iterator is unchanged
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("removed")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    // continue iteration
    it.next();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("next")), it.key());
    assert_eq!(Some(Value::Int(2)), it.current());
    // end of map
    it.next();
    assert!(!it.valid());
    assert_eq!(None, it.key());
    assert_eq!(None, it.current());
}

#[test]
fn testIterationIgnoresReplacementOfCurrentElement() {
    let map = OrderedHashMap::<Value>::new(vec![
        (Key::from("replaced"), Value::Int(1)),
        (Key::from("next"), Value::Int(2)),
    ]);
    let mut it = map.get_iterator();
    it.rewind();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("replaced")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    map.offset_set(Some(Key::from("replaced")), Value::Int(3));
    // iterator is unchanged
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("replaced")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    // continue iteration
    it.next();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("next")), it.key());
    assert_eq!(Some(Value::Int(2)), it.current());
    // end of map
    it.next();
    assert!(!it.valid());
    assert_eq!(None, it.key());
    assert_eq!(None, it.current());
}

#[test]
fn testIterationSupportsDeletionOfCurrentAndLastElement() {
    let map = OrderedHashMap::<Value>::new(vec![(Key::from("removed"), Value::Int(1))]);
    let mut it = map.get_iterator();
    it.rewind();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("removed")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    map.offset_unset(&Key::from("removed"));
    // iterator is unchanged
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("removed")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    // end of map
    it.next();
    assert!(!it.valid());
    assert_eq!(None, it.key());
    assert_eq!(None, it.current());
}

#[test]
fn testIterationIgnoresReplacementOfCurrentAndLastElement() {
    let map = OrderedHashMap::<Value>::new(vec![(Key::from("replaced"), Value::Int(1))]);
    let mut it = map.get_iterator();
    it.rewind();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("replaced")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    map.offset_set(Some(Key::from("replaced")), Value::Int(2));
    // iterator is unchanged
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("replaced")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    // end of map
    it.next();
    assert!(!it.valid());
    assert_eq!(None, it.key());
    assert_eq!(None, it.current());
}

#[test]
fn testIterationSupportsDeletionOfPreviousElement() {
    let map = OrderedHashMap::<Value>::new(vec![
        (Key::from("removed"), Value::Int(1)),
        (Key::from("next"), Value::Int(2)),
        (Key::from("onemore"), Value::Int(3)),
    ]);
    let mut it = map.get_iterator();
    it.rewind();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("removed")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    // continue iteration
    it.next();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("next")), it.key());
    assert_eq!(Some(Value::Int(2)), it.current());
    map.offset_unset(&Key::from("removed"));
    // iterator is unchanged
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("next")), it.key());
    assert_eq!(Some(Value::Int(2)), it.current());
    // continue iteration
    it.next();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("onemore")), it.key());
    assert_eq!(Some(Value::Int(3)), it.current());
    // end of map
    it.next();
    assert!(!it.valid());
    assert_eq!(None, it.key());
    assert_eq!(None, it.current());
}

#[test]
fn testIterationIgnoresReplacementOfPreviousElement() {
    let map = OrderedHashMap::<Value>::new(vec![
        (Key::from("replaced"), Value::Int(1)),
        (Key::from("next"), Value::Int(2)),
        (Key::from("onemore"), Value::Int(3)),
    ]);
    let mut it = map.get_iterator();
    it.rewind();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("replaced")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    // continue iteration
    it.next();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("next")), it.key());
    assert_eq!(Some(Value::Int(2)), it.current());
    map.offset_set(Some(Key::from("replaced")), Value::Int(4));
    // iterator is unchanged
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("next")), it.key());
    assert_eq!(Some(Value::Int(2)), it.current());
    // continue iteration
    it.next();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("onemore")), it.key());
    assert_eq!(Some(Value::Int(3)), it.current());
    // end of map
    it.next();
    assert!(!it.valid());
    assert_eq!(None, it.key());
    assert_eq!(None, it.current());
}

#[test]
fn testIterationSupportsDeletionOfMultiplePreviousElements() {
    let map = OrderedHashMap::<Value>::new(vec![
        (Key::from("removed"), Value::Int(1)),
        (Key::from("alsoremoved"), Value::Int(2)),
        (Key::from("next"), Value::Int(3)),
        (Key::from("onemore"), Value::Int(4)),
    ]);
    let mut it = map.get_iterator();
    it.rewind();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("removed")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    // continue iteration
    it.next();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("alsoremoved")), it.key());
    assert_eq!(Some(Value::Int(2)), it.current());
    // continue iteration
    it.next();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("next")), it.key());
    assert_eq!(Some(Value::Int(3)), it.current());
    map.offset_unset(&Key::from("removed"));
    map.offset_unset(&Key::from("alsoremoved"));
    // iterator is unchanged
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("next")), it.key());
    assert_eq!(Some(Value::Int(3)), it.current());
    // continue iteration
    it.next();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("onemore")), it.key());
    assert_eq!(Some(Value::Int(4)), it.current());
    // end of map
    it.next();
    assert!(!it.valid());
    assert_eq!(None, it.key());
    assert_eq!(None, it.current());
}

#[test]
fn testParallelIteration() {
    let map = OrderedHashMap::<Value>::new(vec![
        (Key::from("first"), Value::Int(1)),
        (Key::from("second"), Value::Int(2)),
    ]);
    let mut it1 = map.get_iterator();
    let mut it2 = map.get_iterator();
    it1.rewind();
    assert!(it1.valid());
    assert_eq!(Some(PhpString::from("first")), it1.key());
    assert_eq!(Some(Value::Int(1)), it1.current());
    it2.rewind();
    assert!(it2.valid());
    assert_eq!(Some(PhpString::from("first")), it2.key());
    assert_eq!(Some(Value::Int(1)), it2.current());
    // 1: continue iteration
    it1.next();
    assert!(it1.valid());
    assert_eq!(Some(PhpString::from("second")), it1.key());
    assert_eq!(Some(Value::Int(2)), it1.current());
    // 2: remains unchanged
    assert!(it2.valid());
    assert_eq!(Some(PhpString::from("first")), it2.key());
    assert_eq!(Some(Value::Int(1)), it2.current());
    // 1: advance to end of map
    it1.next();
    assert!(!it1.valid());
    assert_eq!(None, it1.key());
    assert_eq!(None, it1.current());
    // 2: remains unchanged
    assert!(it2.valid());
    assert_eq!(Some(PhpString::from("first")), it2.key());
    assert_eq!(Some(Value::Int(1)), it2.current());
    // 2: continue iteration
    it2.next();
    assert!(it2.valid());
    assert_eq!(Some(PhpString::from("second")), it2.key());
    assert_eq!(Some(Value::Int(2)), it2.current());
    // 1: remains unchanged
    assert!(!it1.valid());
    assert_eq!(None, it1.key());
    assert_eq!(None, it1.current());
    // 2: advance to end of map
    it2.next();
    assert!(!it2.valid());
    assert_eq!(None, it2.key());
    assert_eq!(None, it2.current());
    // 1: remains unchanged
    assert!(!it1.valid());
    assert_eq!(None, it1.key());
    assert_eq!(None, it1.current());
}

#[test]
fn testKeysAreString() {
    let map = OrderedHashMap::<Value>::new(vec![(Key::Int(1), Value::Int(1))]);
    map.offset_set(Some(Key::Int(2)), Value::Int(2));
    let mut it = map.get_iterator();
    it.rewind();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("1")), it.key());
    assert_eq!(Some(Value::Int(1)), it.current());
    it.next();
    assert!(it.valid());
    assert_eq!(Some(PhpString::from("2")), it.key());
    assert_eq!(Some(Value::Int(2)), it.current());
}

#[test]
fn testCount() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(None, Value::Int(1));
    map.offset_set(Some(Key::from("foo")), Value::Int(2));
    map.offset_unset(&Key::Int(0));
    map.offset_set(None, Value::Int(3));
    assert_eq!(2, map.count());
}

#[test]
fn testAppendDoesNotOverwriteExistingNumericKeysWhenStringKeysExist() -> Result<(), Thrown> {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(Some(Key::Int(0)), Value::from("zero"));
    map.offset_set(Some(Key::Int(1)), Value::from("one"));
    map.offset_set(Some(Key::from("foo")), Value::from("bar"));
    map.offset_set(None, Value::from("new"));
    assert_eq!(Value::from("one"), map.offset_get(&Key::Int(1))?);
    assert_eq!(Value::from("new"), map.offset_get(&Key::Int(2))?);
    Ok(())
}

#[test]
fn testUpdateNullValueDoesNotChangeElementPosition() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(Some(Key::from("first")), Value::Null);
    map.offset_set(Some(Key::from("second")), Value::Int(2));
    map.offset_set(Some(Key::from("first")), Value::Null);
    assert_eq!(
        array(vec![
            (Key::from("first"), Value::Null),
            (Key::from("second"), Value::Int(2))
        ]),
        iterator_to_array(&map)
    );
}

#[test]
fn testUpdateFromNullValueDoesNotChangeElementPosition() {
    let map = OrderedHashMap::<Value>::new(vec![]);
    map.offset_set(Some(Key::from("first")), Value::Null);
    map.offset_set(Some(Key::from("second")), Value::Int(2));
    map.offset_set(Some(Key::from("first")), Value::Int(1));
    assert_eq!(
        array(vec![
            (Key::from("first"), Value::Int(1)),
            (Key::from("second"), Value::Int(2))
        ]),
        iterator_to_array(&map)
    );
}
