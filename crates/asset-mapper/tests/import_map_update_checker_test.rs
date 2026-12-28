//! Port of ImportMap/ImportMapUpdateCheckerTest.php.
//!
//! The data provider is recorded from PHP (tests/data/providers.json).
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/ImportMapUpdateCheckerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapEntries, ImportMapEntry, ImportMapType, ImportMapUpdateChecker, PackageUpdateInfo,
};
use rstest::rstest;
use symfony_clock::{MockClock, SharedClock};
use symfony_http_client::{
    JsonMockResponse, MockHttpClient, MockResponse, ResponseFactory, Returned,
};

use crate::common::{FnImportMapConfig, TestResult, bytes, provider, s};

/// `responseFactory()`: the npm registry metadata of some packages, else a
/// 404.
fn response_factory(
    method: &str,
    url: &[u8],
    _: &PhpArray,
) -> symfony_http_client::Result<Returned> {
    assert_eq!("GET", method);
    let latest = match url {
        b"https://registry.npmjs.org/@hotwired/stimulus" => "4.0.1", // Major update
        b"https://registry.npmjs.org/json5" => "1.2.0",              // Minor update
        b"https://registry.npmjs.org/bootstrap" => "5.3.2",          // Patch update
        b"https://registry.npmjs.org/lodash" => "4.17.21",           // no update
        b"https://registry.npmjs.org/next-beta" => "2.0.0-beta.4",
        b"https://registry.npmjs.org/next-beta-nodot" => "5.0.0-beta2",
        b"https://registry.npmjs.org/next-release" => "2.0.0",
        b"https://registry.npmjs.org/next-patch" => "1.2.10",
        b"https://registry.npmjs.org/next-preview" => "11.0.0",
        b"https://registry.npmjs.org/next-numeric" => "1.2.3",
        b"https://registry.npmjs.org/zero-minor" => "0.187.0",
        b"https://registry.npmjs.org/zero-patch" => "0.186.1",
        b"https://registry.npmjs.org/zero-zero-patch" => "0.0.4",
        _ => {
            let mut info = PhpArray::new();
            info.insert("http_code", Value::Int(404));
            return Ok(Returned::from(MockResponse::new(
                b"Not found".to_vec(),
                info,
            )));
        }
    };
    let mut tags = PhpArray::new();
    tags.insert("latest", Value::from(latest));
    let mut body = PhpArray::new();
    body.insert("dist-tags", Value::Array(tags));
    Ok(Returned::from(JsonMockResponse::new(
        &Value::Array(body),
        PhpArray::new(),
    )?))
}

type BoxResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn update_checker(entries: ImportMapEntries) -> BoxResult<ImportMapUpdateChecker> {
    let http_client = MockHttpClient::new(ResponseFactory::callback(response_factory), None);
    Ok(ImportMapUpdateChecker::new(
        Arc::new(FnImportMapConfig::default().with_entries(entries)),
        Some(Arc::new(http_client)),
    )?)
}

fn create_remote_entry(
    import_name: &str,
    version: &str,
    r#type: ImportMapType,
    package_specifier: &str,
) -> ImportMapEntry {
    ImportMapEntry::create_remote(
        import_name.as_bytes().to_vec(),
        r#type,
        b"/vendor/any-path.js".to_vec(),
        version.as_bytes().to_vec(),
        package_specifier.as_bytes().to_vec(),
        false,
    )
}

fn info(package: &str, current: &str, latest: &str, update_type: &str) -> PackageUpdateInfo {
    PackageUpdateInfo::new(
        package,
        current,
        Some(latest.as_bytes()),
        Some(update_type.as_bytes()),
    )
}

#[test]
fn testGetAvailableUpdates() -> TestResult {
    let checker = update_checker(ImportMapEntries::new([
        create_remote_entry(
            "@hotwired/stimulus",
            "3.2.1",
            ImportMapType::Js,
            "@hotwired/stimulus",
        ),
        create_remote_entry("json5", "1.0.0", ImportMapType::Js, "json5"),
        create_remote_entry("bootstrap", "5.3.1", ImportMapType::Js, "bootstrap"),
        create_remote_entry(
            "bootstrap/dist/css/bootstrap.min.css",
            "5.3.1",
            ImportMapType::Css,
            "bootstrap",
        ),
        create_remote_entry("lodash", "4.17.21", ImportMapType::Js, "lodash"),
        // Local package won't appear in update list
        ImportMapEntry::create_local(
            b"app".to_vec(),
            ImportMapType::Js,
            b"assets/app.js".to_vec(),
            false,
        ),
    ]))?;

    let updates = checker.get_available_updates(&[])?;

    let expected = vec![
        (
            b"@hotwired/stimulus".to_vec(),
            info("@hotwired/stimulus", "3.2.1", "4.0.1", "major"),
        ),
        (b"json5".to_vec(), info("json5", "1.0.0", "1.2.0", "minor")),
        (
            b"bootstrap".to_vec(),
            info("bootstrap", "5.3.1", "5.3.2", "patch"),
        ),
        (
            b"bootstrap/dist/css/bootstrap.min.css".to_vec(),
            info("bootstrap", "5.3.1", "5.3.2", "patch"),
        ),
        (
            b"lodash".to_vec(),
            info("lodash", "4.17.21", "4.17.21", "up-to-date"),
        ),
    ];
    assert_eq!(expected, updates);
    Ok(())
}

/// A public property of a recorded object.
fn prop(object: &Value, name: &str) -> Value {
    let Value::Object(object) = object else {
        panic!("not an object: {object:?}");
    };
    object
        .properties()
        .get(&Key::from_bytes(name.as_bytes()))
        .cloned()
        .unwrap_or(Value::Null)
}

fn values(array: &Value) -> Vec<(Key, Value)> {
    match array {
        Value::Array(array) => array.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        other => panic!("not an array: {other:?}"),
    }
}

/// A recorded `ImportMapEntry`.
fn recorded_entry(object: &Value) -> ImportMapEntry {
    let r#type = ImportMapType::try_from_value(&bytes(&prop(&prop(object, "type"), "value")))
        .unwrap_or_else(|| panic!("no type: {object:?}"));
    ImportMapEntry::create_remote(
        bytes(&prop(object, "importName")),
        r#type,
        bytes(&prop(object, "path")),
        bytes(&prop(object, "version")),
        bytes(&prop(object, "packageModuleSpecifier")),
        prop(object, "isEntrypoint").is_truthy(),
    )
}

/// A recorded `PackageUpdateInfo`.
fn recorded_info(object: &Value) -> PackageUpdateInfo {
    PackageUpdateInfo::new(
        bytes(&prop(object, "packageName")),
        bytes(&prop(object, "currentVersion")),
        Some(bytes(&prop(object, "latestVersion")).as_slice()),
        Some(bytes(&prop(object, "updateType")).as_slice()),
    )
}

fn key_bytes(key: &Key) -> Vec<u8> {
    match key {
        Key::Int(n) => n.to_string().into_bytes(),
        Key::Str(name) => name.as_bytes().to_vec(),
    }
}

#[test]
fn testGetAvailableUpdatesForSinglePackage() -> TestResult {
    for (name, row) in provider(
        "ImportMapUpdateCheckerTest",
        "testGetAvailableUpdatesForSinglePackage",
    ) {
        let [entries, expected_update_info, expected_exception] = row.as_slice() else {
            panic!("row {name}: {row:?}");
        };
        let entries: Vec<ImportMapEntry> = values(entries)
            .iter()
            .map(|(_, entry)| recorded_entry(entry))
            .collect();
        let import_names: Vec<Vec<u8>> = entries.iter().map(|e| e.import_name.clone()).collect();
        let import_names: Vec<&[u8]> = import_names.iter().map(Vec::as_slice).collect();
        let checker = update_checker(ImportMapEntries::new(entries))?;

        let result = checker.get_available_updates(&import_names);
        if let Value::Object(exception) = expected_exception {
            let error = result.expect_err(&format!("row {name}: no exception"));
            assert_eq!(exception.class(), error.class().name(), "row {name}");
        } else {
            let expected: Vec<(Vec<u8>, PackageUpdateInfo)> = values(expected_update_info)
                .iter()
                .map(|(key, info)| (key_bytes(key), recorded_info(info)))
                .collect();
            assert_eq!(expected, result?, "row {name}");
        }
    }
    Ok(())
}

const SEVEN_DAYS_IN_SECONDS: i64 = 604_800;
const NOW: &str = "2026-01-20T00:00:00Z";

/// `new MockClock(self::NOW)`.
fn mock_clock() -> BoxResult<SharedClock> {
    Ok(Arc::new(MockClock::new(NOW, None)?))
}

/// The updates of bootstrap 5.3.1 for the registry answer `metadata`.
fn updates_of_bootstrap(
    metadata: &serde_json::Value,
    clock: Option<SharedClock>,
    logger: Option<Arc<dyn psr_log::LoggerInterface>>,
) -> BoxResult<Vec<(Vec<u8>, PackageUpdateInfo)>> {
    let entries = ImportMapEntries::new([create_remote_entry(
        "bootstrap",
        "5.3.1",
        ImportMapType::Js,
        "bootstrap",
    )]);
    let response = MockResponse::new(metadata.to_string().into_bytes(), PhpArray::new());
    let checker = ImportMapUpdateChecker::new(
        Arc::new(FnImportMapConfig::default().with_entries(entries)),
        Some(Arc::new(MockHttpClient::new(
            ResponseFactory::response(response),
            None,
        ))),
    )?
    .with_minimum_release_age(clock, SEVEN_DAYS_IN_SECONDS, logger);
    Ok(checker.get_available_updates(&[])?)
}

/// `['bootstrap' => new PackageUpdateInfo('bootstrap', '5.3.1', $latest,
/// $updateType, $withheld)]`.
fn bootstrap_update(
    latest: &str,
    update_type: &str,
    withheld: &str,
) -> Vec<(Vec<u8>, PackageUpdateInfo)> {
    vec![(
        b"bootstrap".to_vec(),
        info("bootstrap", "5.3.1", latest, update_type)
            .with_withheld_version(Some(withheld.as_bytes())),
    )]
}

#[rstest]
#[case(true)]
#[case(false)]
fn testGetAvailableUpdatesHonorsMinimumReleaseAge(#[case] with_clock: bool) -> TestResult {
    let clock = mock_clock()?;
    let _mocked = php2rs_compatibility_tools::value::clock::mock(clock.now().get_timestamp());

    // Boundary is NOW - 7 days = 2026-01-13: 5.3.3 (1 day old) is too recent, 5.3.2 (10 days old) wins
    // and 5.3.3 is reported as withheld.
    let metadata = serde_json::json!({
        "dist-tags": {"latest": "5.3.3"},
        "versions": {"5.3.1": [], "5.3.2": [], "5.3.3": []},
        "time": {
            "created": "2024-01-01T00:00:00.000Z",
            "modified": NOW,
            "5.3.1": "2025-12-21T00:00:00Z",
            "5.3.2": "2026-01-10T00:00:00Z",
            "5.3.3": "2026-01-19T00:00:00Z",
        },
    });

    assert_eq!(
        bootstrap_update("5.3.2", "patch", "5.3.3"),
        updates_of_bootstrap(&metadata, with_clock.then_some(clock), None)?
    );
    Ok(())
}

#[test]
fn testGetAvailableUpdatesSkipsPrereleasesAndUnpublishedVersions() -> TestResult {
    // Newest eligible-by-age entries must all be rejected: 5.4.0 is inside the cooldown,
    // 5.4.0-rc.1 is a prerelease, 5.3.9-canary.1 is a prerelease that sorts BELOW latest
    // (which `parseStability()` alone would accept), 6.0.0-canary.1 sorts above the
    // declared latest, and 9.9.9 is unpublished. Only the stable 5.3.2 survives.
    let metadata = serde_json::json!({
        "dist-tags": {"latest": "5.4.0"},
        "versions": {
            "5.3.1": [], "5.3.2": [], "5.3.9-canary.1": [], "5.4.0": [], "5.4.0-rc.1": [],
            "6.0.0-canary.1": [],
        },
        "time": {
            "created": "2024-01-01T00:00:00.000Z",
            "modified": NOW,
            "5.3.1": "2025-12-20T00:00:00Z",
            "5.3.2": "2025-12-25T00:00:00Z",
            "5.3.9-canary.1": "2026-01-01T00:00:00Z",
            "5.4.0-rc.1": "2026-01-02T00:00:00Z",
            "6.0.0-canary.1": "2026-01-03T00:00:00Z",
            // unpublished: present in time, absent from versions
            "9.9.9": "2026-01-04T00:00:00Z",
            // stable but inside the cooldown window
            "5.4.0": "2026-01-19T00:00:00Z",
        },
    });

    assert_eq!(
        bootstrap_update("5.3.2", "patch", "5.4.0"),
        updates_of_bootstrap(&metadata, Some(mock_clock()?), None)?
    );
    Ok(())
}

/// `createMock(LoggerInterface::class)`: records the warnings.
#[derive(Default)]
struct Warnings(Mutex<Vec<(String, psr_log::Context)>>);

impl psr_log::LoggerInterface for Warnings {
    fn log(&self, level: psr_log::LogLevel, message: &str, context: psr_log::Context) {
        assert_eq!(psr_log::LogLevel::Warning, level);
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((message.to_owned(), context));
    }
}

#[test]
fn testGetAvailableUpdatesReportsPackageWithNoEligibleVersionAsUpToDateAndWarns() -> TestResult {
    // Every published stable version is inside the cooldown window: nothing is eligible.
    let metadata = serde_json::json!({
        "dist-tags": {"latest": "5.3.2"},
        "versions": {"5.3.1": [], "5.3.2": []},
        "time": {
            "created": "2024-01-01T00:00:00.000Z",
            "modified": NOW,
            "5.3.1": "2026-01-18T00:00:00Z",
            "5.3.2": "2026-01-19T00:00:00Z",
        },
    });
    let logger = Arc::new(Warnings::default());

    assert_eq!(
        bootstrap_update("5.3.1", "up-to-date", "5.3.2"),
        updates_of_bootstrap(
            &metadata,
            Some(mock_clock()?),
            Some(Arc::clone(&logger) as _)
        )?
    );
    let warnings = logger.0.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(1, warnings.len());
    let (message, context) = &warnings[0];
    assert!(message.contains("minimum release age"), "{message}");
    assert!(context.iter().any(|(key, _)| key == "package"));
    drop(warnings);
    Ok(())
}

#[test]
fn testGetAvailableUpdatesSkipsPackageWhenLatestTagIsMissing() -> TestResult {
    // Without a declared `dist-tags.latest` there is no safe upper bound: skip the package.
    let metadata = serde_json::json!({
        "versions": {"5.3.1": [], "5.3.2": []},
        "time": {
            "created": "2024-01-01T00:00:00.000Z",
            "modified": NOW,
            "5.3.1": "2025-12-20T00:00:00Z",
            "5.3.2": "2025-12-25T00:00:00Z",
        },
    });

    let updates = updates_of_bootstrap(&metadata, Some(mock_clock()?), None)?;
    assert_eq!(
        Vec::<String>::new(),
        updates.iter().map(|(name, _)| s(name)).collect::<Vec<_>>()
    );
    Ok(())
}
