//! Port of ImportMap/ImportMapAuditorTest.php.
//!
//! The version range provider is recorded from PHP
//! (tests/data/providers.json). Upstream names each entry
//! `'could_by_anything'.md5($packageSpecifier.$version)`; any unique import
//! name does the same here.
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/ImportMapAuditorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_asset_mapper::Class;
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapAuditor, ImportMapEntries, ImportMapEntry, ImportMapPackageAudit,
    ImportMapPackageAuditVulnerability, ImportMapType,
};
use symfony_http_client::{
    FactoryItem, JsonMockResponse, MockHttpClient, MockResponse, ResponseFactory,
};

use crate::common::{FnImportMapConfig, TestResult, bytes, opt_bytes, provider, s};

type BoxResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const URL: &str =
    "https =>//api.github.com/repos/repo/a-package/security-advisories/GHSA-abcd-1234-efgh";

fn importmap_auditor(
    response: impl Into<FactoryItem>,
    entries: Vec<ImportMapEntry>,
) -> BoxResult<ImportMapAuditor> {
    let http_client = MockHttpClient::new(ResponseFactory::response(response), None);
    Ok(ImportMapAuditor::new(
        Arc::new(FnImportMapConfig::default().with_entries(ImportMapEntries::new(entries))),
        Some(Arc::new(http_client)),
    )?)
}

fn create_remote_entry(package_specifier: &str, version: &[u8]) -> ImportMapEntry {
    let mut import_name = b"could_by_anything".to_vec();
    import_name.extend_from_slice(package_specifier.as_bytes());
    import_name.extend_from_slice(version);
    ImportMapEntry::create_remote(
        import_name,
        ImportMapType::Js,
        b"/any/path".to_vec(),
        version.to_vec(),
        package_specifier.as_bytes().to_vec(),
        false,
    )
}

fn array(pairs: Vec<(&str, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(key, value);
    }
    Value::Array(array)
}

fn list(values: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

fn opt(value: Option<&[u8]>) -> Value {
    value.map_or(Value::Null, |text| {
        Value::from(php2rs_compatibility_tools::value::PhpString::from(
            text.to_vec(),
        ))
    })
}

fn vulnerability(ecosystem: &str, name: &str, range: Option<&[u8]>, patched: &str) -> Value {
    array(vec![
        (
            "package",
            array(vec![
                ("ecosystem", Value::from(ecosystem)),
                ("name", Value::from(name)),
            ]),
        ),
        ("vulnerable_version_range", opt(range)),
        ("first_patched_version", Value::from(patched)),
    ])
}

fn advisories(vulnerabilities: Vec<Value>) -> Value {
    list(vec![array(vec![
        ("ghsa_id", Value::from("GHSA-abcd-1234-efgh")),
        ("cve_id", Value::from("CVE-2050-00000")),
        ("url", Value::from(URL)),
        ("summary", Value::from("A short summary of the advisory.")),
        ("severity", Value::from("critical")),
        ("vulnerabilities", list(vulnerabilities)),
    ])])
}

#[test]
fn testAudit() -> TestResult {
    let response = JsonMockResponse::new(
        &advisories(vec![
            vulnerability("pip", "json5", Some(b">= 1.0.0, < 1.0.1"), "1.0.1"),
            vulnerability("npm", "json5", Some(b">= 1.0.0, < 1.0.1"), "1.0.1"),
            vulnerability(
                "npm",
                "another-package",
                Some(b">= 1.0.0, < 1.0.1"),
                "1.0.2",
            ),
        ]),
        PhpArray::new(),
    )?;
    let auditor = importmap_auditor(
        response,
        vec![
            create_remote_entry("@hotwired/stimulus", b"3.2.1"),
            create_remote_entry("json5/some/file", b"1.0.0"),
            create_remote_entry("lodash", b"4.17.21"),
        ],
    )?;

    let audit = auditor.audit()?;

    assert_eq!(
        vec![
            ImportMapPackageAudit::new("@hotwired/stimulus", Some(b"3.2.1"), vec![]),
            ImportMapPackageAudit::new(
                "json5",
                Some(b"1.0.0"),
                vec![ImportMapPackageAuditVulnerability {
                    ghsa_id: b"GHSA-abcd-1234-efgh".to_vec(),
                    cve_id: Some(b"CVE-2050-00000".to_vec()),
                    url: URL.as_bytes().to_vec(),
                    summary: b"A short summary of the advisory.".to_vec(),
                    severity: b"critical".to_vec(),
                    vulnerable_version_range: Some(b">= 1.0.0, < 1.0.1".to_vec()),
                    first_patched_version: Some(b"1.0.1".to_vec()),
                }],
            ),
            ImportMapPackageAudit::new("lodash", Some(b"4.17.21"), vec![]),
        ],
        audit
    );
    Ok(())
}

#[test]
fn testAuditWithVersionRange() -> TestResult {
    for (name, row) in provider("ImportMapAuditorTest", "testAuditWithVersionRange") {
        let [expect_match, version, version_range] = row.as_slice() else {
            panic!("row {name}: {row:?}");
        };
        let version_range = opt_bytes(version_range);
        let response = JsonMockResponse::new(
            &advisories(vec![vulnerability(
                "npm",
                "json5",
                version_range.as_deref(),
                "1.0.1",
            )]),
            PhpArray::new(),
        )?;
        let auditor = importmap_auditor(
            response,
            vec![create_remote_entry("json5", &bytes(version))],
        )?;

        let audit = auditor.audit()?;

        assert_eq!(
            expect_match.is_truthy(),
            !audit[0].vulnerabilities.is_empty(),
            "row {name}: {} {:?}",
            s(&bytes(version)),
            version_range.as_deref().map(s)
        );
    }
    Ok(())
}

#[test]
fn testAuditError() -> TestResult {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(500));
    let auditor = importmap_auditor(
        MockResponse::new(b"Server error".to_vec(), info),
        vec![create_remote_entry("json5", b"1.0.0")],
    )?;

    let error = auditor.audit().expect_err("no exception");

    assert_eq!(Class::Runtime, error.class());
    assert_eq!(
        "Error 500 auditing packages. Response: Server error",
        error.message_lossy()
    );
    Ok(())
}

#[test]
fn testAuditErrorWithPercentSignInResponse() -> TestResult {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::Int(502));
    let body = br#"<body style="width:100%;">Bad Gateway</body>"#;
    let auditor = importmap_auditor(
        MockResponse::new(body.to_vec(), info),
        vec![create_remote_entry("json5", b"1.0.0")],
    )?;

    let error = auditor.audit().expect_err("no exception");

    assert_eq!(Class::Runtime, error.class());
    assert_eq!(
        "Error 502 auditing packages. Response: <body style=\"width:100%;\">Bad Gateway</body>",
        error.message_lossy()
    );
    Ok(())
}
