//! A property path as PHP code uses it, checked against
//! `tests/data/property_path_object.json`, recorded by
//! `oracle/recorders/property_path_object.php` (`scripts/record.sh
//! property-path-object`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_rustfony_property_access::PropertyPath;
use rstest::rstest;
use serde_json::Value as Json;

fn call(path: &str, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let path = PropertyPath::new(path).unwrap().object();
    let path = path.as_object().unwrap();
    if method == "foreach" {
        let pairs = path.traverse().unwrap()?;
        return Ok(PhpArray::list(pairs.into_iter().map(|(_, value)| value)).into());
    }
    let gives = path.call_method(method, arguments).unwrap()?;
    Ok(match gives.as_object() {
        Some(parent) => format!("path {}", parent.to_php_string().unwrap()).into(),
        None => gives,
    })
}

#[rstest]
fn a_path_answers_as_in_php(
    #[values("page", "filter[page]", "a?.b[c?]")] path: &str,
    #[values(
        "__toString",
        "getLength",
        "getParent",
        "getElements",
        "getElement",
        "isProperty",
        "isIndex",
        "isNullSafe",
        "foreach"
    )]
    method: &str,
) {
    let cases: Vec<Json> =
        serde_json::from_str(include_str!("data/property_path_object.json")).unwrap();
    let cases = cases
        .iter()
        .filter(|case| case["path"] == path && case["method"] == method);
    let (actual, recorded): (Vec<_>, Vec<_>) = cases
        .map(|case| {
            let arguments = case["arguments"].as_array().unwrap();
            let arguments: Vec<Value> = arguments
                .iter()
                .map(|index| index.as_i64().unwrap().into())
                .collect();
            let actual = match call(path, method, &arguments) {
                Ok(value) => Outcome::Value(value),
                Err(thrown) => Outcome::Throws {
                    class: thrown.class,
                    message: thrown.message.to_string(),
                },
            };
            (actual, outcome(&case["outcome"]).unwrap())
        })
        .unzip();
    assert_eq!(actual, recorded);
}
