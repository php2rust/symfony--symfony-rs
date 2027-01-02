//! Port of Symfony\Component\VarDumper\Tests\Caster\CasterTest.php.
//!
//! The anonymous classes are declared with their class info, named as
//! PHP names them (`stdClass@anonymous`, a NUL byte, then the file).
//!
//! Upstream: symfony/var-dumper Tests/Caster/CasterTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, Visibility};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_var_dumper::caster::caster::Caster;
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

use crate::common::Fixture;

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
            php2rs_compatibility_tools::value::ops::to_string(v).unwrap()
                == php2rs_compatibility_tools::value::ops::to_string(w).unwrap()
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

fn dump_matches_format(expected: &str, data: &Value) {
    VarDumperTestTrait::new().assert_dump_matches_format(&Value::from(expected), data, 0, "");
}

fn private_foo(class: &str) -> PropertyInfo {
    let mut property = PropertyInfo::new("foo")
        .visibility(Visibility::Private)
        .default_value(Value::from("foo"));
    class.clone_into(&mut property.class);
    property
}

#[test]
fn testAnonymousClass() {
    let class =
        "stdClass@anonymous\0/upstream/Tests/Caster/CasterTest.php(134) : eval()'d code:1$0";
    let info = Arc::new(
        ClassInfo::new(class)
            .extends_name("stdClass")
            .property(private_foo(class)),
    );
    dump_matches_format(
        concat!("stdClass@anonymous {\n", "  -foo: \"foo\"\n", "}"),
        &Fixture::object(&info, &[]),
    );

    let class =
        "Countable@anonymous\0/upstream/Tests/Caster/CasterTest.php(145) : eval()'d code:1$1";
    let info = Arc::new(
        ClassInfo::new(class)
            .implements("Countable")
            .property(private_foo(class)),
    );
    dump_matches_format(
        concat!("Countable@anonymous {\n", "  -foo: \"foo\"\n", "}"),
        &Fixture::object(&info, &[]),
    );
}

/// `new class { public function __debugInfo(): array { ... get_class(null) ... } }`.
#[derive(Debug)]
struct ThrowingDebugInfo;

impl PhpObject for ThrowingDebugInfo {
    fn class(&self) -> &'static str {
        "class@anonymous\0/upstream/Tests/Caster/CasterTest.php:159$0"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__debugInfo".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "__debugInfo").then(|| {
            Err(Thrown::new(
                "TypeError",
                "get_class(): Argument #1 ($object) must be of type object, null given",
                0,
            ))
        })
    }
}

#[test]
fn testTypeErrorInDebugInfo() {
    dump_matches_format("class@anonymous {}", &Value::new_object(ThrowingDebugInfo));
}

#[test]
fn testClassHierarchy() {
    let a_class = "Symfony\\Component\\VarDumper\\Tests\\Caster\\A";
    let b_class = "Symfony\\Component\\VarDumper\\Tests\\Caster\\B";
    let declared = |class: &str, name: &str, visibility: Visibility| {
        let mut p = PropertyInfo::new(name)
            .visibility(visibility)
            .default_value(Value::from(name));
        class.clone_into(&mut p.class);
        p
    };
    let a = ClassInfo::new(a_class)
        .property(declared(a_class, "a", Visibility::Public))
        .property(declared(a_class, "b", Visibility::Protected))
        .property(declared(a_class, "c", Visibility::Private));
    let b = Arc::new(
        ClassInfo::new(b_class)
            .extends(&a)
            .property(declared(b_class, "d", Visibility::Public))
            .property(declared(b_class, "e", Visibility::Protected))
            .property(declared(b_class, "f", Visibility::Private)),
    );

    dump_matches_format(
        concat!(
            "Symfony\\Component\\VarDumper\\Tests\\Caster\\B {\n",
            "  +a: \"a\"\n",
            "  #b: \"b\"\n",
            "  -c: \"c\"\n",
            "  +d: \"d\"\n",
            "  #e: \"e\"\n",
            "  -f: \"f\"\n",
            "}",
        ),
        &Fixture::object(&b, &[]),
    );
}

#[test]
fn testProtectedPropertyMadePublicByChildClass() {
    let a_class = "Symfony\\Component\\VarDumper\\Tests\\Caster\\A";
    let c_class = "Symfony\\Component\\VarDumper\\Tests\\Caster\\C";
    let declared = |class: &str, name: &str, value: &str, visibility: Visibility| {
        let mut p = PropertyInfo::new(name)
            .visibility(visibility)
            .default_value(Value::from(value));
        class.clone_into(&mut p.class);
        p
    };
    let a = ClassInfo::new(a_class)
        .property(declared(a_class, "a", "a", Visibility::Public))
        .property(declared(a_class, "b", "b", Visibility::Protected))
        .property(declared(a_class, "c", "c", Visibility::Private));
    let c = Arc::new(ClassInfo::new(c_class).extends(&a).property(declared(
        c_class,
        "b",
        "public b",
        Visibility::Public,
    )));

    dump_matches_format(
        concat!(
            "Symfony\\Component\\VarDumper\\Tests\\Caster\\C {\n",
            "  +a: \"a\"\n",
            "  -c: \"c\"\n",
            "  +b: \"public b\"\n",
            "}",
        ),
        &Fixture::object(&c, &[]),
    );
}
