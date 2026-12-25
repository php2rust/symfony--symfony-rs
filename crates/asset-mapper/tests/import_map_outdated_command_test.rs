//! Port of ImportMap/ImportMapOutdatedCommandTest.php.
//!
//! Upstream stubs the update checker (`getAvailableUpdates()` returns
//! null, which `array_filter()` turns into no updates); here a real one
//! reads no entries and sends no request.
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/ImportMapOutdatedCommandTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_asset_mapper::command::ImportMapOutdatedCommand;
use symfony_asset_mapper::import_map::{
    ImportMapEntries, ImportMapEntry, ImportMapType, ImportMapUpdateChecker,
};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_http_client::{MockHttpClient, MockResponse, ResponseFactory};

use crate::common::{FnImportMapConfig, TestResult};

type BoxResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[test]
fn testCommandWhenNoOutdatedPackages() -> TestResult {
    // provideNoOutdatedPackageCases()
    for (name, display, format) in [
        ("default", "No updates found.", None),
        ("txt", "No updates found.", Some("txt")),
        ("json", "[]", Some("json")),
    ] {
        command_when_no_outdated_packages(name, display, format)?;
    }
    Ok(())
}

fn command_when_no_outdated_packages(
    name: &str,
    display: &str,
    format: Option<&str>,
) -> TestResult {
    let update_checker = ImportMapUpdateChecker::new(
        Arc::new(FnImportMapConfig::default()),
        Some(Arc::new(MockHttpClient::new(ResponseFactory::None, None))),
    )?;
    let command = ImportMapOutdatedCommand::command(Arc::new(update_checker))?;

    let mut command_tester = CommandTester::new(command);
    let mut input = PhpArray::new();
    if let Some(format) = format {
        input.insert("--format", Value::from(format));
    }
    command_tester.execute(input, ExecuteOptions::default())?;

    assert_eq!(0, command_tester.get_status_code()?, "{name}");
    assert_eq!(display, command_tester.get_display(true)?.trim(), "{name}");
    Ok(())
}

/// The status and the display of the command for a package that has a major
/// update.
fn command_with_update(package: &[u8], format: &str, decorated: bool) -> BoxResult<(i64, String)> {
    let entry =
        ImportMapEntry::create_remote(package, ImportMapType::Js, "/any", "1.0.0", "pkg", false);
    let metadata = br#"{"dist-tags": {"latest": "2.0.0"}}"#;
    let response = MockResponse::new(metadata.to_vec(), PhpArray::new());
    let update_checker = ImportMapUpdateChecker::new(
        Arc::new(FnImportMapConfig::default().with_entries(ImportMapEntries::new([entry]))),
        Some(Arc::new(MockHttpClient::new(
            ResponseFactory::response(response),
            None,
        ))),
    )?;
    let command = ImportMapOutdatedCommand::command(Arc::new(update_checker))?;

    let mut command_tester = CommandTester::new(command);
    let mut input = PhpArray::new();
    input.insert("--format", Value::from(format));
    command_tester.execute(
        input,
        ExecuteOptions {
            decorated: Some(decorated),
            ..ExecuteOptions::default()
        },
    )?;
    Ok((
        command_tester.get_status_code()?,
        command_tester.get_display(false)?,
    ))
}

#[test]
fn testCommandWithMarkupInJsonFormat() -> TestResult {
    let (status, display) = command_with_update(b"pkg<info>", "json", true)?;

    assert_eq!(1, status);
    let json: serde_json::Value = serde_json::from_str(&display)?;
    assert_eq!("pkg<info>", json[0]["name"]);
    Ok(())
}

#[test]
fn testCommandWithMarkupInTextFormat() -> TestResult {
    let (status, display) = command_with_update(b"pkg<info>", "txt", false)?;

    assert_eq!(1, status);
    assert!(display.contains("pkg<info>"), "{display}");
    Ok(())
}

#[test]
fn testCommandWithInvalidUtf8InJsonFormat() -> TestResult {
    let (_, display) = command_with_update(b"pkg\xFF", "json", false)?;

    let json: serde_json::Value = serde_json::from_str(&display)?;
    assert_eq!("pkg\u{FFFD}", json[0]["name"]);
    Ok(())
}
