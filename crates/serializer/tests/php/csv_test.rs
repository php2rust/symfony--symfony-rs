//! `fgetcsv()` and `fputcsv()` against PHP 8.4.27's answers, recorded by
//! `oracle/recorders/serializer_csv.php` into `tests/data/csv.json`.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_serializer::php::csv::{CsvReader, fputcsv};
use serde_json::Value as Json;

fn data() -> Json {
    serde_json::from_str(include_str!("../data/csv.json")).unwrap()
}

fn byte(json: &Json) -> u8 {
    json.as_str().unwrap().as_bytes()[0]
}

fn bytes(json: &Json) -> Vec<u8> {
    json.as_str().unwrap().as_bytes().to_vec()
}

fn value(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n
            .as_i64()
            .map_or_else(|| Value::Float(n.as_f64().unwrap()), Value::Int),
        Json::String(s) => Value::from(s.as_str()),
        other => panic!("unexpected {other}"),
    }
}

#[test]
fn fgetcsv_reads_records_as_php_does() {
    let data = data();
    for case in data["read"].as_array().unwrap() {
        let input = bytes(&case["input"]);
        let mut reader = CsvReader::new(&input);
        let mut rows = Vec::new();
        while let Some(row) = reader.fgetcsv(byte(&case["delimiter"]), byte(&case["enclosure"])) {
            rows.push(row);
        }
        let expected: Vec<Vec<Option<Vec<u8>>>> = case["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                row.as_array()
                    .unwrap()
                    .iter()
                    .map(|field| field.as_str().map(|s| s.as_bytes().to_vec()))
                    .collect()
            })
            .collect();
        assert_eq!(rows, expected, "{case}");
    }
}

#[test]
fn fputcsv_writes_records_as_php_does() {
    let data = data();
    for case in data["write"].as_array().unwrap() {
        let fields: Vec<Vec<u8>> = case["fields"]
            .as_array()
            .unwrap()
            .iter()
            .map(|field| {
                php2rs_compatibility_tools::value::ops::to_string(&value(field))
                    .unwrap()
                    .as_bytes()
                    .to_vec()
            })
            .collect();
        let out = fputcsv(
            &fields,
            byte(&case["delimiter"]),
            byte(&case["enclosure"]),
            &bytes(&case["eol"]),
        );
        assert_eq!(out, bytes(&case["output"]), "{case}");
    }
}
