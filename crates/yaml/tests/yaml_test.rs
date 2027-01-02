//! YamlTest.php at symfony/yaml 3ea6ccdf20fb24765487c6e2dfc80c4b29121466.
//!
//! Each test has its upstream name and replays every call the upstream
//! test makes to the parser and the dumper, for each of its data-provider
//! rows, from `tests/data/yaml_test.json` (common/replay.rs says how).
//!
//! Upstream: symfony/yaml Tests/YamlTest.php

use std::sync::LazyLock;

use common::replay::{self, TestResult};
use serde_json::Value as Json;

use crate::common;

fn recording() -> &'static Json {
    static DATA: LazyLock<Json> =
        LazyLock::new(|| replay::load(include_str!("data/yaml_test.json")));
    &DATA
}

fn replay(test: &str) -> TestResult {
    replay::replay(recording(), test)
}

const REPLAYED: &[&str] = &[
    "testNegativeIndentationThrowsException",
    "testParseAllowsConfiguringTheMaximumNestingLevel",
    "testParseAndDump",
    "testParseFileAllowsConfiguringTheMaximumCollectionAliasCount",
    "testZeroIndentationThrowsException",
];

#[test]
fn every_upstream_test_is_here() {
    assert_eq!(replay::names(recording()), REPLAYED);
}

#[test]
fn testNegativeIndentationThrowsException() -> TestResult {
    replay("testNegativeIndentationThrowsException")
}

#[test]
fn testParseAllowsConfiguringTheMaximumNestingLevel() -> TestResult {
    replay("testParseAllowsConfiguringTheMaximumNestingLevel")
}

#[test]
fn testParseAndDump() -> TestResult {
    replay("testParseAndDump")
}

#[test]
fn testParseFileAllowsConfiguringTheMaximumCollectionAliasCount() -> TestResult {
    replay("testParseFileAllowsConfiguringTheMaximumCollectionAliasCount")
}

#[test]
fn testZeroIndentationThrowsException() -> TestResult {
    replay("testZeroIndentationThrowsException")
}
