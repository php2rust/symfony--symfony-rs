//! Port of ImportMap/ImportMapAuditCommandTest.php.
//!
//! Upstream mocks the auditor; here a real one reads one entry and gets
//! the advisories from a mocked response. A package without a version has
//! an empty one.
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/ImportMapAuditCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_asset_mapper::command::ImportMapAuditCommand;
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapAuditor, ImportMapEntries, ImportMapEntry, ImportMapType,
};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_http_client::{MockHttpClient, MockResponse, ResponseFactory};

use crate::common::{FnImportMapConfig, TestResult};

type BoxResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const ADVISORIES: &str = r#"[{
    "ghsa_id": "GHSA-1234",
    "cve_id": "CVE-1234",
    "url": "https://example.com",
    "summary": "Summary with <comment>tags</comment>",
    "severity": "high",
    "vulnerabilities": [{
        "package": {"ecosystem": "npm", "name": "pkg<info>"},
        "vulnerable_version_range": ">= 1.0",
        "first_patched_version": "1.0.1"
    }]
}]"#;

/// Runs the command for one package and gives its status and display.
fn audit(
    package: &[u8],
    version: &str,
    advisories: &str,
    format: &str,
    decorated: bool,
) -> BoxResult<(i64, String)> {
    let entry =
        ImportMapEntry::create_remote("pkg", ImportMapType::Js, "/any", version, package, false);
    let response = MockResponse::new(advisories.as_bytes().to_vec(), PhpArray::new());
    let auditor = ImportMapAuditor::new(
        Arc::new(FnImportMapConfig::default().with_entries(ImportMapEntries::new([entry]))),
        Some(Arc::new(MockHttpClient::new(
            ResponseFactory::response(response),
            None,
        ))),
    )?;

    let mut command_tester = CommandTester::new(ImportMapAuditCommand::command(Arc::new(auditor))?);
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
fn testAuditJsonWithDecoratedOutput() -> TestResult {
    let (status, display) = audit(b"pkg<info>", "1.0.0", ADVISORIES, "json", true)?;

    assert_eq!(1, status);
    let json: serde_json::Value = serde_json::from_str(&display)?;
    let package = &json["packages"][0];
    assert_eq!("pkg<info>", package["package"]);
    assert_eq!(
        "Summary with <comment>tags</comment>",
        package["vulnerabilities"][0]["summary"]
    );
    Ok(())
}

#[test]
fn testAuditTextWithMarkup() -> TestResult {
    let (status, display) = audit(b"pkg<info>", "1.0.0", ADVISORIES, "txt", false)?;

    assert_eq!(1, status);
    assert!(display.contains("pkg<info>"), "{display}");
    assert!(
        display.contains("Summary with <comment>tags</comment>"),
        "{display}"
    );
    Ok(())
}

#[test]
fn testAuditTextWithMarkupInPackageWithoutVersion() -> TestResult {
    let (_, display) = audit(b"pkg<info>", "", "[]", "txt", false)?;

    assert!(
        display.contains("[WARNING] Unable to retrieve versions for package: pkg<info>"),
        "{display}"
    );
    Ok(())
}

#[test]
fn testAuditJsonWithInvalidUtf8() -> TestResult {
    let (_, display) = audit(b"pkg\xFF", "1.0.0", "[]", "json", false)?;

    let json: serde_json::Value = serde_json::from_str(&display)?;
    assert_eq!("pkg\u{FFFD}", json["packages"][0]["package"]);
    Ok(())
}
