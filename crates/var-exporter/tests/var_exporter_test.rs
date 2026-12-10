//! Port of Symfony\Component\VarExporter\Tests\VarExporterTest.php:
//! `testUnicodeDirectionality`, `testFlatArrayIndent`, and the cases of
//! `testExport` whose objects this port can describe, against upstream's
//! fixture files (`Tests/Fixtures/<case>.php`): each value is exported,
//! compared with its file, read back and exported again.
//!
//! The fixture classes are described here as PHP's reflection sees them
//! ([`Fixture`]): their properties by scope, without default values, or
//! their `__serialize()` array. `testExport`'s other cases need dates,
//! `ArrayObject`, `SplObjectStorage`, `Serializable`, exceptions, hard
//! references or closures, which are not ported; it stays pending.
//!
//! Upstream: symfony/var-exporter Tests/VarExporterTest.php

use std::sync::{Arc, Once};

use php_value::object::{EnumCase, StdClass};
use php_value::value::{Object, new_object};
use php_value::{PhpArray, PhpObject, Value, php_array};
use symfony_var_exporter::VarExporter;
use symfony_var_exporter::deep_clone::{self, Property, Restored, State};
use symfony_var_exporter::php_file::Parser;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const TESTS: &str = "Symfony\\Component\\VarExporter\\Tests\\";
const FIXTURES: &str = "Symfony\\Component\\VarExporter\\Tests\\Fixtures\\";

/// An object of a fixture class: its class and what reflection reads of
/// it.
#[derive(Debug)]
struct Fixture {
    class: String,
    state: State,
}

impl PhpObject for Fixture {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The fixture classes, with whether each has `__wakeup()`.
const CLASSES: &[(&str, &str, bool)] = &[
    (FIXTURES, "MyWakeup", true),
    (TESTS, "MyPrivateValue", false),
    (TESTS, "MyPrivateChildValue", false),
    (FIXTURES, "FooReadonly", false),
    (TESTS, "ConcreteClass", false),
    (TESTS, "PrivateConstructor", false),
    (FIXTURES, "GoodNight", false),
    (TESTS, "__SerializeButNo__Unserialize", false),
    (TESTS, "__UnserializeButNo__Serialize", false),
    (TESTS, "FinalStdClass", false),
];

fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for &(namespace, name, wakeup) in CLASSES {
            let class = format!("{namespace}{name}");
            let built = class.clone();
            deep_clone::register_class(
                &class,
                Arc::new(|object: &Object| {
                    object
                        .downcast_ref::<Fixture>()
                        .map(|fixture| fixture.state.clone())
                }),
                Arc::new(move |restored| {
                    let state = match restored {
                        Restored::Unserialize(data) => State::Unserialize(data),
                        Restored::Properties(properties) => {
                            State::Properties { properties, wakeup }
                        }
                    };
                    Ok(new_object(Fixture {
                        class: built.clone(),
                        state,
                    }))
                }),
            );
        }
    });
}

fn fixture(class: String, properties: &[(&str, &str, Value)], wakeup: bool) -> Value {
    let properties = properties
        .iter()
        .map(|(scope, name, value)| Property::new(*scope, *name, value.clone()))
        .collect();
    Value::Object(new_object(Fixture {
        class,
        state: State::Properties { properties, wakeup },
    }))
}

/// `provideExport()`'s value for `name`.
fn case(name: &str) -> Option<Value> {
    let tests = |class: &str| format!("{TESTS}{class}");
    let fixtures = |class: &str| format!("{FIXTURES}{class}");
    Some(match name {
        "multiline-string" => Value::Array(php_array!["\0\0\r\nA" => "B\rC\n\n"]),
        "lf-ending-string" => Value::from("'BOOM'\n.var_dump(123)//'"),
        "bool" => Value::Bool(true),
        "simple-array" => Value::Array(php_array![123, php_array!["abc"]]),
        "partially-indexed-array" => {
            Value::Array(php_array![5 => true, 1 => true, 2 => true, 6 => true])
        }
        "wakeup" => {
            // $value->sub = new MyWakeup(); $value->sub->sub = 123;
            // $value->sub->bis = 123; $value->sub->baz = 123; (__sleep():
            // ['sub', 'baz'])
            let sub = fixture(
                fixtures("MyWakeup"),
                &[
                    ("stdClass", "sub", Value::Int(123)),
                    ("stdClass", "baz", Value::Int(123)),
                ],
                true,
            );
            fixture(fixtures("MyWakeup"), &[("stdClass", "sub", sub)], true)
        }
        "private" => {
            let scope = tests("MyPrivateValue");
            let props = [
                (scope.as_str(), "prot", Value::Int(123)),
                (scope.as_str(), "priv", Value::Int(234)),
            ];
            Value::Array(php_array![
                fixture(tests("MyPrivateValue"), &props, false),
                fixture(tests("MyPrivateChildValue"), &props, false),
            ])
        }
        "readonly" => {
            let scope = fixtures("FooReadonly");
            fixture(
                fixtures("FooReadonly"),
                &[
                    (scope.as_str(), "name", Value::from("k")),
                    (scope.as_str(), "value", Value::from("v")),
                ],
                false,
            )
        }
        "abstract-parent" => {
            let scope = tests("AbstractClass");
            fixture(
                tests("ConcreteClass"),
                &[
                    (scope.as_str(), "foo", Value::Int(123)),
                    (scope.as_str(), "bar", Value::Int(234)),
                ],
                false,
            )
        }
        "private-constructor" => fixture(
            tests("PrivateConstructor"),
            &[("stdClass", "prop", Value::from("bar"))],
            false,
        ),
        "var-on-sleep" => {
            let scope = fixtures("GoodNight");
            fixture(
                fixtures("GoodNight"),
                &[
                    ("stdClass", "good", Value::from("night")),
                    (scope.as_str(), "foo", Value::from("afternoon")),
                    (scope.as_str(), "bar", Value::from("morning")),
                ],
                false,
            )
        }
        "__serialize-but-no-__unserialize" => {
            let parent = tests("ParentOf__SerializeButNo__Unserialize");
            let own = tests("__SerializeButNo__Unserialize");
            fixture(
                own.clone(),
                &[
                    (parent.as_str(), "foo", Value::from("foo")),
                    ("stdClass", "baz", Value::from("ccc")),
                    (own.as_str(), "bar", Value::from("ddd")),
                ],
                false,
            )
        }
        "__unserialize-but-no-__serialize" => Value::Object(new_object(Fixture {
            class: tests("__UnserializeButNo__Serialize"),
            state: State::Unserialize(php_array!["foo" => "ccc"]),
        })),
        "final-stdclass" => fixture(tests("FinalStdClass"), &[], false),
        "unit-enum" => Value::Array(php_array![Value::Object(new_object(EnumCase::new(
            fixtures("FooUnitEnum"),
            "Bar",
            None,
        )))]),
        _ => return None,
    })
}

/// The cases, with whether the value is static.
const CASES: &[(&str, bool)] = &[
    ("multiline-string", true),
    ("lf-ending-string", true),
    ("bool", true),
    ("simple-array", true),
    ("partially-indexed-array", true),
    ("wakeup", false),
    ("private", false),
    ("readonly", false),
    ("abstract-parent", false),
    ("private-constructor", false),
    ("var-on-sleep", false),
    ("__serialize-but-no-__unserialize", false),
    ("__unserialize-but-no-__serialize", false),
    ("final-stdclass", false),
    ("unit-enum", true),
];

#[test]
fn export_matches_the_upstream_fixtures() -> TestResult {
    register();
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../upstream/symfony/var-exporter/Tests/Fixtures"
    );
    if std::fs::metadata(dir).is_err() {
        eprintln!("upstream/ not fetched: skipping export_matches_the_upstream_fixtures");
        return Ok(());
    }
    for &(name, static_expected) in CASES {
        let value = case(name).ok_or(name)?;
        let (code, is_static) = VarExporter::export_static(&value)?;
        assert_eq!(is_static, static_expected, "{name}");
        let code = String::from_utf8(code)?;
        let dump = format!("<?php\n\nreturn {code};\n");
        let expected = std::fs::read_to_string(format!("{dir}/{name}.php"))?;
        assert_eq!(dump, expected, "{name}");

        if !is_static {
            let mut parser = Parser::new(code.as_bytes());
            let payload = parser
                .deepclone_payload()
                .ok_or("a deepclone_from_array() call")?
                .map_err(|e| e.message)?;
            let copy = deep_clone::from_array(&payload)?;
            assert_eq!(VarExporter::export(&copy)?, code, "{name}");
        }
    }
    Ok(())
}

#[test]
fn testUnicodeDirectionality() -> TestResult {
    assert_eq!(
        "\"\\0\\r\\u{202A}\\u{202B}\\u{202D}\\u{202E}\\u{2066}\\u{2067}\\u{2068}\\u{202C}\\u{2069}\\n\"",
        VarExporter::export(&Value::from(
            "\0\r\u{202A}\u{202B}\u{202D}\u{202E}\u{2066}\u{2067}\u{2068}\u{202C}\u{2069}\n"
        ))?
    );
    Ok(())
}

#[test]
fn testFlatArrayIndent() -> TestResult {
    let o = StdClass::object(php_array!["msg" => "line1\nline2"]);
    let exported = VarExporter::export(&o)?;

    assert!(
        exported.contains("['line1'.\"\\n\"\n                .'line2']"),
        "{exported}"
    );
    Ok(())
}
