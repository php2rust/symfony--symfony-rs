//! `VarExporter::export()` against PHP's answers for values without
//! objects (`tests/data/export.json`, `oracle/recorders/var_exporter.php`):
//! scalars, strings with new lines, NUL bytes and bidirectional controls,
//! lists, sparse and string keys, nested arrays, arrays past the
//! 20-item single-line budget, and an importmap.php configuration.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, unserialize};
use php2rs_rustfony_var_exporter::VarExporter;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn export_matches_php() -> TestResult {
    let json: serde_json::Value = serde_json::from_str(include_str!("data/export.json"))?;
    let cases = json.as_array().ok_or("a list of cases")?;
    assert!(cases.len() > 100, "{} cases", cases.len());
    for case in cases {
        let serialized = case["value"].as_str().ok_or("value")?;
        let expected = case["code"].as_str().ok_or("code")?;
        let value = unserialize(serialized.as_bytes(), &Classes::new(), &Registry::default())
            .ok_or("unserialize")?;
        assert_eq!(VarExporter::export(&value)?, expected, "{serialized}");
    }
    Ok(())
}
