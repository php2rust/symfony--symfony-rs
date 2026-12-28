//! The hashes `SignatureHasher::computeSignatureHash()` gives in PHP,
//! recorded by `oracle/recorders/security_core_signature.php`
//! (`scripts/record.sh security-core-signature`) into
//! `tests/data/signature.json`: the Rust hasher gives the same hashes, so
//! login links and remember-me cookies stay valid across the two.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, Fields, TimeZone};
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use php2rs_rustfony_security_core::signature::SignatureHasher;
use php2rs_rustfony_security_core::user::{UserInterface, UserRef};
use serde_json::Value as Json;
use symfony_property_access::PropertyAccess;

/// `SignedUser`: a user whose properties hold the recorded values (read
/// here through getters, which the property accessor finds first).
#[derive(Debug)]
struct SignedUser {
    identifier: String,
    values: Vec<(String, Value)>,
}

impl PhpObject for SignedUser {
    fn class(&self) -> &'static str {
        "SignedUser"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        self.values
            .iter()
            .map(|(name, _)| getter(name))
            .chain(["getUserIdentifier".to_owned(), "getRoles".to_owned()])
            .collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.values
            .iter()
            .find(|(property, _)| getter(property).eq_ignore_ascii_case(name))
            .map(|(_, value)| Ok(value.clone()))
    }
}

impl UserInterface for SignedUser {
    fn get_roles(&self) -> Vec<String> {
        vec!["ROLE_USER".to_owned()]
    }

    fn get_user_identifier(&self) -> String {
        self.identifier.clone()
    }
}

fn getter(property: &str) -> String {
    let mut chars = property.chars();
    let first = chars.next().map(|c| c.to_ascii_uppercase());
    format!(
        "get{}{}",
        first.map_or_default(String::from),
        chars.as_str()
    )
}

/// `Text`: a `\Stringable`.
#[derive(Debug)]
struct Text(String);

impl PhpObject for Text {
    fn class(&self) -> &'static str {
        "Text"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.0.as_str()))
    }

    fn is_stringable(&self) -> bool {
        true
    }
}

fn enum_case(class: &str, cases: &[(&str, Option<Value>)], name: &str) -> Value {
    let cases: Vec<(String, Option<Value>)> = cases
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.clone()))
        .collect();
    let case = EnumCase::declare(class, &cases)
        .into_iter()
        .find(|case| case.name() == name)
        .unwrap();
    Value::Object(case.object())
}

/// `new \DateTimeImmutable($text, new \DateTimeZone($zone))` for a
/// `Y-m-d H:i:s[.u]` text.
fn date(text: &str, zone: &str) -> Value {
    let number = |s: &str| s.parse::<i64>().unwrap();
    let (date, time) = text.split_once(' ').unwrap();
    let date: Vec<i64> = date.split('-').map(number).collect();
    let (time, fraction) = time.split_once('.').unwrap_or((time, "0"));
    let time: Vec<i64> = time.split(':').map(number).collect();
    let fields = Fields {
        year: date[0],
        month: date[1],
        day: date[2],
        hour: time[0],
        minute: time[1],
        second: time[2],
        microsecond: format!("{fraction:0<6}").parse().unwrap(),
    };
    DateTimeImmutable::from_fields(fields, TimeZone::identifier(zone).unwrap()).object()
}

/// The value a recorded `{"type", "value"}` describes.
fn value(json: &Json) -> Value {
    let raw = &json["value"];
    let text = || raw.as_str().unwrap();
    match json["type"].as_str().unwrap() {
        "null" => Value::Null,
        "string" => Value::from(text()),
        "int" => Value::Int(raw.as_i64().unwrap()),
        "float" => Value::Float(raw.as_f64().unwrap()),
        "bool" => Value::Bool(raw.as_bool().unwrap()),
        "array" => Value::Array(PhpArray::list(
            raw.as_array()
                .unwrap()
                .iter()
                .map(|v| Value::from(v.as_str().unwrap())),
        )),
        "unit-enum" => enum_case("Status", &[("Active", None), ("Inactive", None)], text()),
        "string-enum" => enum_case(
            "Role",
            &[
                ("Admin", Some(Value::from("admin"))),
                ("User", Some(Value::from("user"))),
            ],
            text(),
        ),
        "int-enum" => enum_case("Level", &[("One", Some(Value::Int(1)))], text()),
        "date" => date(raw[0].as_str().unwrap(), raw[1].as_str().unwrap()),
        "stringable" => Value::new_object(Text(text().to_owned())),
        other => panic!("unknown type {other}"),
    }
}

fn cases() -> Vec<Json> {
    let data: Json = serde_json::from_str(include_str!("data/signature.json")).unwrap();
    data["cases"].as_array().unwrap().clone()
}

#[test]
fn compute_signature_hash_gives_php_hashes() {
    for case in cases() {
        // PHP's json_encode() writes an empty array of values as `[]`.
        let values: Vec<(String, Value)> = case["values"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, json)| (name.clone(), value(json)))
            .collect();
        let properties = values.iter().map(|(name, _)| name.clone()).collect();
        let user: UserRef = Arc::new(SignedUser {
            identifier: case["identifier"].as_str().unwrap().to_owned(),
            values,
        });
        let hasher = SignatureHasher::new(
            Arc::new(PropertyAccess::create_property_accessor()),
            properties,
            case["secret"].as_str().unwrap().as_bytes(),
            None,
            None,
        )
        .unwrap();

        let result = hasher.compute_signature_hash(&user, case["expires"].as_i64().unwrap());
        if let Some(hash) = case.get("hash") {
            assert_eq!(hash.as_str().unwrap(), result.unwrap(), "{case}");
        } else {
            let e = result.unwrap_err();
            assert!(
                e.is_a(&format!(
                    "\\{}",
                    case["exception"]["class"].as_str().unwrap()
                )),
                "{case}"
            );
            assert_eq!(case["exception"]["message"].as_str().unwrap(), e.message);
        }
    }
}

#[test]
fn accept_signature_hash_takes_php_hashes() {
    let now = php2rs_compatibility_tools::value::clock::time();
    for case in cases() {
        let (Some(hash), Some(expires)) = (case.get("hash"), case["expires"].as_i64()) else {
            continue;
        };
        if expires < now {
            continue;
        }
        let hasher = SignatureHasher::new(
            Arc::new(PropertyAccess::create_property_accessor()),
            Vec::new(),
            case["secret"].as_str().unwrap().as_bytes(),
            None,
            None,
        )
        .unwrap();
        hasher
            .accept_signature_hash(
                case["identifier"].as_str().unwrap(),
                expires,
                hash.as_str().unwrap(),
            )
            .unwrap();
    }
}
