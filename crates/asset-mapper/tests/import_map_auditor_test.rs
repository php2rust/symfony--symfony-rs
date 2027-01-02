//! Port of ImportMap/ImportMapAuditorTest.php.
//!
//! The version range provider is recorded from PHP
//! (tests/data/providers.json). Upstream names each entry
//! `'could_by_anything'.md5($packageSpecifier.$version)`; any unique import
//! name does the same here.
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/ImportMapAuditorTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::url::rawurldecode;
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

/// `createAdvisory($ghsaId, $package)`, in a list.
fn create_advisory(ghsa_id: &str, package: &str) -> Value {
    list(vec![array(vec![
        ("ghsa_id", Value::from(ghsa_id)),
        ("cve_id", Value::Null),
        (
            "url",
            Value::from(format!("https://api.github.com/advisories/{ghsa_id}")),
        ),
        ("summary", Value::from("A short summary of the advisory.")),
        ("severity", Value::from("critical")),
        (
            "vulnerabilities",
            list(vec![vulnerability(
                "npm",
                package,
                Some(b"< 4.0.0"),
                "4.0.0",
            )]),
        ),
    ])])
}

type Urls = Arc<Mutex<Vec<String>>>;

/// An auditor whose client answers `respond($url)`; the requested URLs are
/// recorded.
fn recording_auditor(
    entries: Vec<ImportMapEntry>,
    respond: impl Fn(&str) -> (Value, Option<String>) + Send + Sync + 'static,
) -> BoxResult<(ImportMapAuditor, Urls)> {
    let urls = Urls::default();
    let requested = Arc::clone(&urls);
    let factory = ResponseFactory::callback(move |_, url, _| {
        let url = s(url);
        let (advisories, link) = respond(&url);
        requested
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(url);
        let mut info = PhpArray::new();
        if let Some(link) = link {
            info.insert("response_headers", array(vec![("Link", Value::from(link))]));
        }
        Ok(JsonMockResponse::new(&advisories, info)?.into())
    });
    let auditor = ImportMapAuditor::new(
        Arc::new(FnImportMapConfig::default().with_entries(ImportMapEntries::new(entries))),
        Some(Arc::new(MockHttpClient::new(factory, None))),
    )?;
    Ok((auditor, urls))
}

#[test]
fn testAuditReadsAllThePages() -> TestResult {
    const NEXT_URL: &str =
        "https://api.github.com/advisories?affects=json5%401.0.0&per_page=100&after=cursor";
    let (auditor, urls) = recording_auditor(vec![create_remote_entry("json5", b"1.0.0")], |url| {
        if url == NEXT_URL {
            (
                    create_advisory("GHSA-2", "json5"),
                    Some("<https://api.github.com/advisories?affects=json5%401.0.0&per_page=100&before=cursor>; rel=\"prev\"".to_owned()),
                )
        } else {
            (
                create_advisory("GHSA-1", "json5"),
                Some(format!(
                    "<https://api.github.com/advisories?per_page=100&before=cursor>; rel=\"prev\", <{NEXT_URL}>; rel=\"next\""
                )),
            )
        }
    })?;

    let audit = auditor.audit()?;

    let ids: Vec<String> = audit[0]
        .vulnerabilities
        .iter()
        .map(|vulnerability| s(&vulnerability.ghsa_id))
        .collect();
    assert_eq!(vec!["GHSA-1", "GHSA-2"], ids);
    let urls = urls.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(2, urls.len());
    assert!(urls[0].contains("per_page=100"));
    Ok(())
}

#[test]
fn testAuditReportsAPackageWithSeveralEntriesOnce() -> TestResult {
    let (auditor, urls) = recording_auditor(
        vec![
            create_remote_entry("bootstrap", b"3.0.0"),
            create_remote_entry("bootstrap/dist/css/bootstrap.min.css", b"3.0.0"),
        ],
        |_| (create_advisory("GHSA-1", "bootstrap"), None),
    )?;

    let audit = auditor.audit()?;

    let urls = urls.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(1, urls.len());
    assert_eq!(
        1,
        s(&rawurldecode(urls[0].as_bytes()))
            .matches("bootstrap@3.0.0")
            .count()
    );
    assert_eq!(1, audit.len());
    assert_eq!(1, audit[0].vulnerabilities.len());
    Ok(())
}

#[test]
fn testAuditSplitsLongListsOfPackages() -> TestResult {
    let entries = (0..250)
        .map(|i| create_remote_entry(&format!("@fortawesome/free-solid-svg-icons-{i}"), b"1.0.0"))
        .collect();
    // an advisory can be about packages that are not in the same request
    let (auditor, urls) = recording_auditor(entries, |_| {
        (
            create_advisory("GHSA-1", "@fortawesome/free-solid-svg-icons-249"),
            None,
        )
    })?;

    let audit = auditor.audit()?;

    assert_eq!(250, audit.len());
    assert_eq!(1, audit[249].vulnerabilities.len());
    let urls = urls.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(3, urls.len());
    assert!(urls.iter().all(|url| url.len() < 8000));
    let affects: usize = urls
        .iter()
        .map(|url| {
            s(&rawurldecode(url.as_bytes()))
                .matches("@fortawesome/")
                .count()
        })
        .sum();
    assert_eq!(250, affects);
    Ok(())
}
