//! Port of ArrayShapeTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/ArrayShapeTypeTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_type_info::ty::ArrayShapeType;
use php2rs_rustfony_type_info::{Exception, IsList, Type};

use crate::common::{TestResult, arr, i, item, k, list, s};

#[test]
fn testCannotConstructWithInvalidExtra() {
    let cases = [
        (
            "You must provide a value for \"$extraValueType\" when \"$extraKeyType\" is provided.",
            Some(Type::string()),
            None,
        ),
        (
            "You must provide a value for \"$extraKeyType\" when \"$extraValueType\" is provided.",
            None,
            Some(Type::string()),
        ),
        (
            "\"float\" is not a valid array key type.",
            Some(Type::float()),
            Some(Type::string()),
        ),
    ];
    for (expected_message, extra_key_type, extra_value_type) in cases {
        let e = ArrayShapeType::new(
            vec![(i(1), item(Type::bool(), false))],
            extra_key_type,
            extra_value_type,
        )
        .unwrap_err();
        assert_eq!(
            e.class(),
            "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException"
        );
        assert_eq!(e.message(), expected_message);
    }
}

#[test]
fn testGetCollectionKeyType() -> TestResult {
    let t = ArrayShapeType::new(vec![(i(1), item(Type::bool(), false))], None, None)?;
    assert_eq!(t.as_collection().get_collection_key_type(), Type::int());
    let t = ArrayShapeType::new(vec![(k("foo"), item(Type::bool(), false))], None, None)?;
    assert_eq!(t.as_collection().get_collection_key_type(), Type::string());
    let t = ArrayShapeType::new(
        vec![
            (i(1), item(Type::bool(), false)),
            (k("foo"), item(Type::bool(), false)),
        ],
        None,
        None,
    )?;
    assert_eq!(
        t.as_collection().get_collection_key_type(),
        Type::array_key()
    );
    let t =
        ArrayShapeType::with_list(vec![], Some(Type::int()), Some(Type::string()), IsList::Yes)?;
    assert_eq!(t.as_collection().get_collection_key_type(), Type::int());
    Ok(())
}

#[test]
fn testGetCollectionValueType() -> TestResult {
    let t = ArrayShapeType::new(vec![(i(1), item(Type::bool(), false))], None, None)?;
    assert_eq!(t.as_collection().get_collection_value_type(), Type::bool());
    let t = ArrayShapeType::new(
        vec![
            (k("foo"), item(Type::bool(), false)),
            (k("bar"), item(Type::int(), false)),
        ],
        None,
        None,
    )?;
    assert_eq!(
        t.as_collection().get_collection_value_type(),
        Type::union(vec![Type::int(), Type::bool()])?
    );
    let t = ArrayShapeType::new(
        vec![
            (k("foo"), item(Type::bool(), false)),
            (k("bar"), item(Type::nullable(Type::string())?, false)),
        ],
        None,
        None,
    )?;
    assert_eq!(
        t.as_collection().get_collection_value_type(),
        Type::nullable(Type::union(vec![Type::bool(), Type::string()])?)?
    );
    let t = ArrayShapeType::new(
        vec![
            (k("foo"), item(Type::true_type(), false)),
            (k("bar"), item(Type::false_type(), false)),
        ],
        None,
        None,
    )?;
    assert_eq!(t.as_collection().get_collection_value_type(), Type::bool());
    Ok(())
}

#[test]
fn testGetExtraKeyAndValueTypesReturnCorrectTypes() -> TestResult {
    let t = ArrayShapeType::new(
        vec![(k("foo"), item(Type::bool(), false))],
        Some(Type::string()),
        Some(Type::int()),
    )?;
    assert_eq!(t.get_extra_key_type(), Some(&Type::string()));
    assert_eq!(t.get_extra_value_type(), Some(&Type::int()));
    Ok(())
}

#[test]
fn testAccepts() -> TestResult {
    let yes = Value::Bool(true);
    let t = Type::ArrayShape(ArrayShapeType::new(
        vec![
            (k("foo"), item(Type::bool(), false)),
            (k("bar"), item(Type::string(), true)),
        ],
        None,
        None,
    )?);
    assert!(!t.accepts(&s("string"))?);
    assert!(!t.accepts(&Value::Array(PhpArray::new()))?);
    assert!(!t.accepts(&arr(&[(k("foo"), s("string"))]))?);
    assert!(!t.accepts(&arr(&[(k("foo"), yes.clone()), (k("other"), s("string"))]))?);
    assert!(t.accepts(&arr(&[(k("foo"), yes.clone())]))?);
    assert!(t.accepts(&arr(&[(k("foo"), yes.clone()), (k("bar"), s("string"))]))?);

    let t = Type::ArrayShape(ArrayShapeType::new(
        vec![(k("foo"), item(Type::bool(), false))],
        Some(Type::string()),
        Some(Type::string()),
    )?);
    assert!(t.accepts(&arr(&[(k("foo"), yes.clone()), (k("other"), s("string"))]))?);
    assert!(t.accepts(&arr(&[(k("other"), s("string")), (k("foo"), yes.clone())]))?);
    assert!(!t.accepts(&arr(&[(k("other"), Value::Int(1)), (k("foo"), yes)]))?);
    assert!(!t.accepts(&arr(&[(k("other"), s("string")), (k("foo"), s("foo"))]))?);

    let t = Type::ArrayShape(int_list(Some((Type::int(), Type::string())))?);
    let one = || Value::Int(1);
    assert!(t.accepts(&list(vec![one()]))?);
    assert!(t.accepts(&list(vec![one(), s("string"), s("string")]))?);
    assert!(!t.accepts(&arr(&[(i(0), one()), (k("key"), s("string"))]))?);
    assert!(!t.accepts(&arr(&[(i(1), s("string")), (i(0), one())]))?);
    Ok(())
}

/// `new ArrayShapeType([['type' => Type::int(), 'optional' => false]],
/// $extraKeyType, $extraValueType, true)`.
fn int_list(extra: Option<(Type, Type)>) -> Result<ArrayShapeType, Exception> {
    let (key, value) = extra.unzip();
    ArrayShapeType::with_list(
        vec![(i(0), item(Type::int(), false))],
        key,
        value,
        IsList::Yes,
    )
}

#[test]
fn testIsList() -> TestResult {
    let shape = vec![(i(0), item(Type::int(), false))];
    let t = ArrayShapeType::new(shape, None, None)?;
    assert!(!t.as_collection().is_list());
    assert!(int_list(None)?.as_collection().is_list());
    Ok(())
}

#[test]
fn testToString() -> TestResult {
    let t = ArrayShapeType::new(vec![(i(1), item(Type::bool(), false))], None, None)?;
    assert_eq!(t.to_string(), "array{1: bool}");
    let t = ArrayShapeType::new(
        vec![
            (i(2), item(Type::int(), true)),
            (i(1), item(Type::bool(), false)),
        ],
        None,
        None,
    )?;
    assert_eq!(t.to_string(), "array{1: bool, 2?: int}");
    let t = ArrayShapeType::new(
        vec![
            (k("foo"), item(Type::bool(), false)),
            (k("bar"), item(Type::string(), true)),
        ],
        None,
        None,
    )?;
    assert_eq!(t.to_string(), "array{'bar'?: string, 'foo': bool}");
    let t = ArrayShapeType::new(
        vec![
            (k("it's"), item(Type::bool(), false)),
            (k("a\\"), item(Type::int(), false)),
        ],
        None,
        None,
    )?;
    assert_eq!(t.to_string(), "array{'a\\\\': int, 'it\\'s': bool}");
    let t = ArrayShapeType::new(
        vec![(k("foo"), item(Type::bool(), false))],
        Some(Type::array_key()),
        Some(Type::mixed()),
    )?;
    assert_eq!(t.to_string(), "array{'foo': bool, ...}");
    let t = ArrayShapeType::new(
        vec![(k("foo"), item(Type::bool(), false))],
        Some(Type::int()),
        Some(Type::string()),
    )?;
    assert_eq!(t.to_string(), "array{'foo': bool, ...<int, string>}");
    assert_eq!(int_list(None)?.to_string(), "list{0: int}");
    let t = int_list(Some((Type::int(), Type::string())))?;
    assert_eq!(t.to_string(), "list{0: int, ...<string>}");
    let t = ArrayShapeType::with_list(vec![], Some(Type::int()), Some(Type::mixed()), IsList::Yes)?;
    assert_eq!(t.to_string(), "list{...}");
    Ok(())
}
