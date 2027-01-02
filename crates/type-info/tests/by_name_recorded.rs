//! The factory methods of `Type` and the methods of the types, called by
//! name, as `oracle/recorders/type_info_by_name.php` recorded them.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::object::{Closure, EnumCase};
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_rustfony_type_info::{Type, TypeIdentifier, TypeValue, class_table};
use rstest::{fixture, rstest};
use serde_json::{Map, Value as Json, json};

const TYPE: &str = "Symfony\\Component\\TypeInfo\\Type";

#[fixture]
fn recorded() -> Json {
    class_table::declare_enum(TypeIdentifier::CLASS, Some(TypeIdentifier::String), &[]);
    serde_json::from_str(include_str!("data/by_name.json")).unwrap()
}

/// A value of the recorder's small language.
fn build(part: &Json) -> Result<Value, Thrown> {
    Ok(match part {
        Json::Null => Value::Null,
        Json::Bool(given) => (*given).into(),
        Json::Number(given) => match given.as_i64() {
            Some(given) => given.into(),
            None => given.as_f64().unwrap().into(),
        },
        Json::String(given) => given.as_str().into(),
        Json::Array(_) => unreachable!("an array is {{\"array\": ...}}"),
        Json::Object(part) => {
            if let Some(name) = part.get("case") {
                return Ok(TypeIdentifier::php_case(name.as_str().unwrap()).unwrap());
            }
            if let Some(entries) = part.get("array") {
                let mut array = PhpArray::new();
                for entry in entries.as_array().unwrap() {
                    let key = match &entry[0] {
                        Json::Number(key) => Key::Int(key.as_i64().unwrap()),
                        key => Key::from(key.as_str().unwrap()),
                    };
                    array.insert(key, build(&entry[1])?);
                }
                return Ok(array.into());
            }
            let call = part["call"].as_array().unwrap();
            let arguments: Vec<Value> = call[1..].iter().map(build).collect::<Result<_, _>>()?;
            let method = call[0].as_str().unwrap();
            TypeValue::call_static(TYPE, method, &arguments).unwrap()?
        }
    })
}

/// A value as the recorder writes it.
fn shown(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(given) => json!(given),
        Value::Int(given) => json!(given),
        Value::Array(given) => {
            let is_list = given.keys().zip(0..).all(|(key, i)| *key == Key::Int(i));
            if is_list {
                given.values().map(shown).collect()
            } else {
                let entries = given.iter();
                let name = |key: &Key| String::from_utf8_lossy(&key.bytes()).into_owned();
                Json::Object(entries.map(|(key, v)| (name(key), shown(v))).collect())
            }
        }
        Value::Object(object) => match object.downcast_ref::<EnumCase>() {
            Some(case) => json!(case.name()),
            None => json!([object.class(), text(value)]),
        },
        other => json!(text(other)),
    }
}

fn text(value: &Value) -> String {
    let text = value.to_php_string_or_stringable().unwrap();
    text.to_string_lossy().into_owned()
}

fn result(given: Result<Value, Thrown>) -> Json {
    given.map_or_else(
        |thrown| {
            let message = thrown.message.to_string_lossy().into_owned();
            let message = (thrown.class != "TypeError").then_some(message);
            json!({"throws": thrown.class, "message": message})
        },
        |value| json!({"gives": shown(&value)}),
    )
}

fn call(ty: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let object = ty.as_object().unwrap();
    let given = object.call_method(method, arguments);
    given.unwrap_or_else(|| panic!("{}::{method}", object.class()))
}

fn closure(run: fn(&Value) -> Value) -> Value {
    Value::new_object(Closure::new(move |arguments: &[Value]| run(&arguments[0])))
}

fn methods(ty: &Value, names: &Map<String, Json>) -> Json {
    let call = |name: &str| match name {
        "traverse_wrapped" => call(ty, "traverse", &[false.into()]),
        "traverse_composite" => call(ty, "traverse", &[true.into(), false.into()]),
        name => call(ty, name, &[]),
    };
    let results = names.keys().map(|name| (name.clone(), result(call(name))));
    Json::Object(results.collect())
}

/// The row of the recorder for the type of `row`.
fn found(row: &Json, recorded: &Json) -> Json {
    let made = build(&row["type"]);
    let mut found = json!({"name": row["name"], "type": row["type"], "made": result(made.clone())});
    let Ok(ty) = made else {
        return found;
    };
    let object = ty.as_object().unwrap();
    let classes = recorded["classes"].as_array().unwrap().iter();
    let is = |class: &&Json| {
        let class = class.as_str().unwrap();
        object.instance_of(&format!("Symfony\\Component\\TypeInfo\\{class}"))
    };
    found["instance_of"] = classes.filter(is).cloned().collect();
    found["methods"] = methods(&ty, row["methods"].as_object().unwrap());
    let identifiers = [
        TypeIdentifier::php_case("INT").unwrap(),
        TypeIdentifier::php_case("OBJECT").unwrap(),
        TypeIdentifier::php_case("NULL").unwrap(),
        "string".into(),
        "DateTimeInterface".into(),
    ];
    found["identified"] = identifiers
        .iter()
        .map(|identifier| {
            shown(&call(&ty, "isIdentifiedBy", std::slice::from_ref(identifier)).unwrap())
        })
        .collect();
    let is_int = closure(|ty| (text(ty) == "int").into());
    found["satisfied"] = shown(&call(&ty, "isSatisfiedBy", &[is_int]).unwrap());
    let to_float = closure(|ty| {
        if text(ty) == "int" {
            TypeValue(Type::float()).value()
        } else {
            ty.clone()
        }
    });
    found["mapped"] = result(call(&ty, "map", &[to_float]));
    let values = recorded["values"].as_array().unwrap().iter();
    found["accepts"] = values
        .map(|value| shown(&call(&ty, "accepts", &[build(value).unwrap()]).unwrap()))
        .collect();
    found
}

#[rstest]
fn the_types_answer_by_name_as_in_php(recorded: Json) {
    let differences: Vec<(Json, &Json)> = recorded["types"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| (found(row, &recorded), row))
        .filter(|(found, row)| found != *row)
        .collect();
    assert_eq!(differences, Vec::new());
}

#[rstest]
#[case::values("values", "identifiers")]
#[case::cases("cases", "cases")]
fn the_identifiers_answer_by_name_as_in_php(
    recorded: Json,
    #[case] method: &str,
    #[case] name: &str,
) {
    let given = TypeValue::call_static(TypeIdentifier::CLASS, method, &[]);
    assert_eq!(shown(&given.unwrap().unwrap()), recorded[name]);
}
