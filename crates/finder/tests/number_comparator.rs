//! NumberComparatorTest.php at symfony/finder
//! 56d63a0e663c8369e06d3a53db022426afc9246a. Names and assertions are
//! PHPUnit's; provider rows are replayed from tests/data/providers.json.
//!
//! Upstream: symfony/finder Tests/Comparator/NumberComparatorTest.php

use common::{TestResult, bytes, provider};
use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_finder::NumberComparator;
use php2rs_rustfony_finder::php::Scalar;

use crate::common;

fn list(v: &Value) -> Vec<Value> {
    match v {
        Value::Array(a) => a.values().cloned().collect(),
        other => panic!("not a list: {other:?}"),
    }
}

fn scalar(v: &Value) -> Scalar {
    match v {
        Value::Int(i) => Scalar::Int(*i),
        Value::String(s) => Scalar::String(s.as_bytes().to_vec()),
        other => panic!("not a scalar: {other:?}"),
    }
}

#[test]
fn testConstructor() {
    let rows = provider("NumberComparatorTest", "testConstructor");
    assert_eq!(rows.len(), 1);
    for (_, args) in rows {
        for s in list(&args[0]) {
            assert!(NumberComparator::new(Some(&bytes(&s))).is_ok(), "{s:?}");
        }
        for f in list(&args[1]) {
            let input = match &f {
                Value::Null => None,
                v => Some(bytes(v)),
            };
            let e = NumberComparator::new(input.as_deref()).err();
            assert!(
                e.is_some_and(|e| e.is_instance_of("InvalidArgumentException")),
                r"__construct() throws an \InvalidArgumentException if the test expression is not valid. ({f:?})"
            );
        }
    }
}

#[test]
fn testTest() -> TestResult {
    let rows = provider("NumberComparatorTest", "testTest");
    assert_eq!(rows.len(), 18);
    for (_, args) in rows {
        let c = NumberComparator::new(Some(&bytes(&args[0])))?;
        for m in list(&args[1]) {
            assert!(
                c.test(scalar(&m)),
                "->test() tests a string against the expression"
            );
        }
        for m in list(&args[2]) {
            assert!(
                !c.test(scalar(&m)),
                "->test() tests a string against the expression"
            );
        }
    }
    Ok(())
}
