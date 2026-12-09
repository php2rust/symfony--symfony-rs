//! Port of Symfony\Component\VarDumper\Tests\Caster\CasterTest.php.
//!
//! `testAnonymousClass`, `testTypeErrorInDebugInfo` and
//! `testClassHierarchy` dump with the `CliDumper`, not ported yet.
//!
//! Upstream: symfony/var-dumper Tests/Caster/CasterTest.php

use php_value::{Key, PhpArray, Value};
use symfony_var_dumper::caster::caster::Caster;

fn key(name: &str) -> Key {
    Key::from_bytes(name.as_bytes())
}

fn reference_array() -> PhpArray {
    let mut a = PhpArray::new();
    a.insert("null", Value::Null);
    a.insert("empty", Value::Bool(false));
    a.insert("public", Value::from("pub"));
    a.insert(key("\0~\0virtual"), Value::from("virt"));
    a.insert(key("\0+\0dynamic"), Value::from("dyn"));
    a.insert(key("\0*\0protected"), Value::from("prot"));
    a.insert(key("\0Foo\0private"), Value::from("priv"));
    a
}

/// `array_diff_assoc($a, $b)`: the entries of `a` that `b` does not hold.
fn array_diff_assoc(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for (k, v) in a.iter() {
        let same = b.get(k).is_some_and(|w| {
            php_value::ops::to_string(v).unwrap() == php_value::ops::to_string(w).unwrap()
        });
        if !same {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

fn subset(names: &[&str]) -> PhpArray {
    let reference = reference_array();
    let mut out = PhpArray::new();
    for name in names {
        out.insert(key(name), reference.get(&key(name)).unwrap().clone());
    }
    out
}

/// `provideFilter()`: the filter, the entries it removes, the listed
/// properties.
fn provide_filter() -> Vec<(i64, PhpArray, Option<Vec<&'static str>>)> {
    vec![
        (0, PhpArray::new(), None),
        (
            Caster::EXCLUDE_PUBLIC,
            subset(&["null", "empty", "public"]),
            None,
        ),
        (Caster::EXCLUDE_NULL, subset(&["null"]), None),
        (Caster::EXCLUDE_EMPTY, subset(&["null", "empty"]), None),
        (Caster::EXCLUDE_VIRTUAL, subset(&["\0~\0virtual"]), None),
        (Caster::EXCLUDE_DYNAMIC, subset(&["\0+\0dynamic"]), None),
        (Caster::EXCLUDE_PROTECTED, subset(&["\0*\0protected"]), None),
        (Caster::EXCLUDE_PRIVATE, subset(&["\0Foo\0private"]), None),
        (
            Caster::EXCLUDE_VERBOSE,
            subset(&["public", "\0*\0protected"]),
            Some(vec!["public", "\0*\0protected"]),
        ),
        (
            Caster::EXCLUDE_NOT_IMPORTANT,
            subset(&[
                "null",
                "empty",
                "\0~\0virtual",
                "\0+\0dynamic",
                "\0Foo\0private",
            ]),
            Some(vec!["public", "\0*\0protected"]),
        ),
        (
            Caster::EXCLUDE_VIRTUAL | Caster::EXCLUDE_DYNAMIC,
            subset(&["\0~\0virtual", "\0+\0dynamic"]),
            None,
        ),
        (
            Caster::EXCLUDE_NOT_IMPORTANT | Caster::EXCLUDE_VERBOSE,
            reference_array(),
            Some(vec!["public", "\0*\0protected"]),
        ),
        (
            Caster::EXCLUDE_NOT_IMPORTANT | Caster::EXCLUDE_EMPTY,
            subset(&[
                "null",
                "empty",
                "\0~\0virtual",
                "\0+\0dynamic",
                "\0*\0protected",
                "\0Foo\0private",
            ]),
            Some(vec!["public", "empty"]),
        ),
        (
            Caster::EXCLUDE_VERBOSE | Caster::EXCLUDE_EMPTY | Caster::EXCLUDE_STRICT,
            subset(&["empty"]),
            Some(vec!["public", "empty"]),
        ),
    ]
}

#[test]
fn testFilter() {
    for (filter, expected_diff, listed_properties) in provide_filter() {
        let listed: Vec<Key> = listed_properties
            .unwrap_or_default()
            .iter()
            .map(|n| key(n))
            .collect();
        let (filtered_array, _) = Caster::filter(&reference_array(), filter, &listed);

        let diff = array_diff_assoc(&reference_array(), &filtered_array);
        assert!(
            Value::Array(diff.clone()).identical(&Value::Array(expected_diff.clone())),
            "filter {filter}: {diff:?} != {expected_diff:?}"
        );
    }
}
