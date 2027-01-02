//! The properties that an expression reads from an object with `__get()`,
//! compared with PHP (`oracle/recorders/expression_language_properties.php`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_expression_language::ExpressionLanguage;
use rstest::rstest;
use serde_json::{Value as Json, json};

/// The recorder's `Bag`.
#[derive(Debug)]
struct Bag;

impl PhpObject for Bag {
    fn class(&self) -> &'static str {
        "Bag"
    }

    fn properties(&self) -> PhpArray {
        php_array!["own" => "own", "empty" => Value::Null, "\0*\0hidden" => "hidden"]
    }

    fn methods(&self) -> Vec<String> {
        vec!["__get".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        assert_eq!(name, "__get");
        let entry = arguments[0].to_php_string().unwrap();
        Some(match entry.as_bytes() {
            b"wrong" => Err(Thrown::new("LogicException", "No such entry.", 0)),
            b"answer" => Ok(42.into()),
            b"hidden" => Ok("by __get()".into()),
            _ => Ok(Value::Null),
        })
    }
}

fn to_json(value: &Value) -> Json {
    match value {
        Value::Int(number) => json!(number),
        Value::String(text) => json!(text.to_string_lossy()),
        _ => Json::Null,
    }
}

#[rstest]
#[case::own("own")]
#[case::null("empty")]
#[case::protected("hidden")]
#[case::magic("answer")]
#[case::unknown("none")]
#[case::exception("wrong")]
fn a_property_is_that_of_php(#[case] name: &str) {
    let recorded: Json = serde_json::from_str(include_str!("data/properties.json")).unwrap();
    let values = php_array!["bag" => Value::new_object(Bag)];
    let given = ExpressionLanguage::new().evaluate(&*format!("bag.{name}"), &values);
    let given = match given {
        Ok(value) => json!({ "value": to_json(&value) }),
        Err(error) => json!({ "error": error.message().to_string_lossy() }),
    };
    assert_eq!(given, recorded[name]);
}
