//! `ImportMapVersionChecker::convertNpmConstraint()` against PHP's
//! (`tests/data/npm_constraints.json`, recorded by
//! `oracle/recorders/asset_mapper_npm_constraints.php`), past the cases
//! of the upstream test: odd tilde, hyphen and whitespace forms, and the
//! `TypeError` of `~X.Y` with a two-digit major.
//!
//! Upstream: none

use serde_json::Value as Json;
use symfony_asset_mapper::Class;
use symfony_asset_mapper::import_map::ImportMapVersionChecker;

use crate::common::TestResult;

#[test]
fn convert_npm_constraint_matches_php() -> TestResult {
    let json: &Json = php2rust_test_support::vectors!("npm_constraints.json")?;
    let rows = json.as_array().ok_or("not a list")?;
    assert!(!rows.is_empty());
    for row in rows {
        let constraint = row["constraint"].as_str().ok_or("constraint")?;
        assert_eq!(
            Some(0),
            row["warnings"].as_array().map(Vec::len),
            "{constraint:?}"
        );
        let actual = ImportMapVersionChecker::convert_npm_constraint(constraint.as_bytes());
        if let Some(error) = row.get("error") {
            let Err(e) = actual else {
                panic!("{constraint:?}: no error");
            };
            assert_eq!(error[0], "TypeError", "{constraint:?}");
            assert_eq!(Class::PhpError, e.class(), "{constraint:?}");
            assert_eq!(
                error[1].as_str(),
                Some(e.message_lossy().as_str()),
                "{constraint:?}"
            );
        } else {
            let expected = row["result"].as_str().map(|text| text.as_bytes().to_vec());
            assert_eq!(expected, actual?, "{constraint:?}");
        }
    }
    Ok(())
}
