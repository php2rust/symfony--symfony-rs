//! `VarExporter::export()` of values with objects against PHP's code
//! (`tests/data/objects.json`, `oracle/recorders/var_exporter_objects.php`):
//! `stdClass` objects (nested, shared, with integer property names) and a
//! class with `__serialize()`/`__unserialize()` (`Pair`), alone, holding
//! objects, and held by objects. Each code is read back
//! (`deepclone_from_array()`) and exported again.
//!
//! Upstream: none

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::object::{EnumCase, StdClass};
use php2rs_compatibility_tools::value::value::{Object, new_object, same_object};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value, php_array};
use php2rs_rustfony_var_exporter::VarExporter;
use php2rs_rustfony_var_exporter::deep_clone::{self, Restored, State};
use php2rs_rustfony_var_exporter::php_file::Parser;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The recorder's `final class Pair` (`__serialize()` gives
/// `[$first, $second]`).
#[derive(Debug)]
struct Pair {
    first: String,
    second: PhpArray,
}

impl PhpObject for Pair {
    fn class(&self) -> &'static str {
        "Pair"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        deep_clone::register_class(
            "Pair",
            Arc::new(|object: &Object| {
                let pair = object.downcast_ref::<Pair>()?;
                Some(State::Unserialize(PhpArray::list([
                    Value::from(pair.first.as_str()),
                    Value::Array(pair.second.clone()),
                ])))
            }),
            Arc::new(|restored| {
                let Restored::Unserialize(data) = restored else {
                    return Err(php2rs_rustfony_var_exporter::Error("no state".to_owned()));
                };
                let first = match data.get(&Key::Int(0)) {
                    Some(Value::String(s)) => s.to_string_lossy().into_owned(),
                    _ => String::new(),
                };
                let second = match data.get(&Key::Int(1)) {
                    Some(Value::Array(a)) => a.clone(),
                    _ => PhpArray::new(),
                };
                Ok(new_object(Pair { first, second }))
            }),
        );
    });
}

fn pair(first: &str, second: PhpArray) -> Value {
    Value::Object(new_object(Pair {
        first: first.to_owned(),
        second,
    }))
}

fn std(properties: PhpArray) -> Value {
    StdClass::object(properties)
}

/// The recorder's value named `name`.
fn case(name: &str) -> Option<Value> {
    let shared = std(php_array!["v" => 1]);
    let inner = pair("inner", PhpArray::new());
    Some(match name {
        "std" => std(php_array!["a" => 1, "b" => "x"]),
        "std-empty" => std(PhpArray::new()),
        "std-nested" => std(php_array![
            "child" => std(php_array!["v" => 1]),
            "n" => Value::Null,
            "list" => php_array![1, php_array![2]],
        ]),
        "shared" => Value::Array(php_array![
            0 => shared.clone(),
            1 => shared.clone(),
            "k" => php_array![shared],
        ]),
        "pair" => pair("<path d=\"M0 0\"/>", php_array!["viewBox" => "0 0 24 24"]),
        "pair-with-objects" => pair(
            "x",
            php_array!["o" => std(php_array!["v" => 1]), "p" => inner],
        ),
        "pairs-in-std" => std(php_array![
            "p1" => pair("a", PhpArray::new()),
            "p2" => pair("b", PhpArray::new()),
            "list" => php_array![pair("c", PhpArray::new()), inner],
        ]),
        "mixed-list" => Value::Array(php_array![
            1,
            "a",
            std(PhpArray::new()),
            php_array![2, std(php_array!["z" => php_array![3]])],
            "multi\nline",
        ]),
        "std-int-names" => std(php_array!["0" => "zero", "x" => php_array![true]]),
        "pair-shared-std" => {
            Value::Array(php_array![pair("s", php_array![shared.clone()]), shared])
        }
        _ => return None,
    })
}

fn recorded() -> Result<serde_json::Map<String, serde_json::Value>, Box<dyn std::error::Error>> {
    let json: serde_json::Value = serde_json::from_str(include_str!("data/objects.json"))?;
    Ok(json.as_object().ok_or("an object of cases")?.clone())
}

/// The value of `\deepclone_from_array(...)` code.
fn read_back(code: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let mut parser = Parser::new(code.as_bytes());
    let payload = parser
        .deepclone_payload()
        .ok_or("a deepclone_from_array() call")?
        .map_err(|e| e.message)?;
    Ok(deep_clone::from_array(&payload)?)
}

#[test]
fn export_matches_php() -> TestResult {
    register();
    let cases = recorded()?;
    assert_eq!(cases.len(), 10);
    for (name, expected) in &cases {
        let value = case(name).ok_or_else(|| format!("no case {name}"))?;
        let (code, is_static) = VarExporter::export_static(&value)?;
        assert_eq!(
            String::from_utf8(code)?,
            expected["code"].as_str().ok_or("code")?,
            "{name}"
        );
        assert_eq!(Some(is_static), expected["static"].as_bool(), "{name}");
    }
    Ok(())
}

#[test]
fn exported_code_reads_back_to_an_equal_value() -> TestResult {
    register();
    for (name, expected) in recorded()? {
        let code = expected["code"].as_str().ok_or("code")?;
        let value = read_back(code)?;
        assert_eq!(VarExporter::export(&value)?, code, "{name}");
    }
    Ok(())
}

#[test]
fn reading_back_keeps_shared_objects_shared() -> TestResult {
    register();
    let cases = recorded()?;
    let Value::Array(array) = read_back(cases["shared"]["code"].as_str().ok_or("code")?)? else {
        return Err("an array".into());
    };
    let (Some(Value::Object(a)), Some(Value::Object(b))) =
        (array.get(&Key::Int(0)), array.get(&Key::Int(1)))
    else {
        return Err("two objects".into());
    };
    assert!(same_object(a, b));
    Ok(())
}

#[test]
fn enum_cases_are_static() -> TestResult {
    let case = Value::Object(new_object(EnumCase::new(
        "Symfony\\Component\\VarExporter\\Tests\\Fixtures\\FooUnitEnum",
        "Bar",
        None,
    )));
    let (code, is_static) = VarExporter::export_static(&Value::Array(php_array![case]))?;
    assert!(is_static);
    assert_eq!(
        String::from_utf8(code)?,
        "[\n    \\Symfony\\Component\\VarExporter\\Tests\\Fixtures\\FooUnitEnum::Bar,\n]"
    );
    Ok(())
}

#[test]
fn an_object_of_an_unknown_class_is_not_instantiable() {
    #[derive(Debug)]
    struct Unknown;
    impl PhpObject for Unknown {
        fn class(&self) -> &'static str {
            "App\\Unknown"
        }
        fn properties(&self) -> PhpArray {
            PhpArray::new()
        }
    }
    let error = VarExporter::export(&Value::Object(new_object(Unknown)));
    assert_eq!(
        error.map_err(|e| e.0),
        Err("Type \"App\\Unknown\" is not instantiable.".to_owned())
    );
}

#[test]
fn reading_an_unknown_class_fails() {
    let payload = php_array![
        "classes" => "App\\Missing",
        "objectMeta" => 1,
        "prepared" => 0,
    ];
    assert_eq!(
        deep_clone::from_array(&payload).map_err(|e| e.0),
        Err("Class \"App\\Missing\" not found.".to_owned())
    );
}
