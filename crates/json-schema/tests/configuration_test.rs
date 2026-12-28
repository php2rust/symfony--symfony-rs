//! `Configuration`.
//!
//! Upstream: symfony/json-schema Tests/ConfigurationTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_json_schema::{Configuration, Dialect, Options};

use crate::support::{assert_same, strings};

#[test]
fn testDefaults() {
    let config = Configuration::default();
    assert_eq!(Dialect::json_schema_202012(), config.dialect);
    assert_eq!(strings(&[]), config.groups);
    assert_eq!(None, config.attributes);
    assert_eq!(strings(&[]), config.ignored_attributes);
    assert!(config.allow_extra_attributes);
    assert!(config.validation_groups.is_none());
    assert_eq!(None, config.definition_name);
    assert_eq!(None, config.definition_prefix);
    assert_eq!(None, config.format);
    assert_eq!(None, config.direction);
    assert_same(PhpArray::new(), config.context.clone());
}

#[test]
fn testGroupsAndIgnoredAttributesAreSorted() {
    let config = Configuration::new(Options {
        groups: strings(&["write", "read", "write"]),
        ignored_attributes: strings(&["name", "id"]),
        ..Options::default()
    });
    assert_eq!(strings(&["read", "write"]), config.groups);
    assert_eq!(strings(&["id", "name"]), config.ignored_attributes);
}
