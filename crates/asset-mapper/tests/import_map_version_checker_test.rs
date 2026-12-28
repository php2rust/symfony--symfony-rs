//! Port of ImportMap/ImportMapVersionCheckerTest.php.
//!
//! The data providers are recorded from PHP (tests/data/providers.json).
//! The mocked `RemotePackageDownloader` is [`MockDownloader`]; the
//! `MockHttpClient` gets one callback per expected request, as upstream.
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/ImportMapVersionCheckerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapEntries, ImportMapEntry, ImportMapVersionChecker, PackageDownloader,
    PackageVersionProblem, VersionChecker, compare_versions,
};
use php2rs_rustfony_asset_mapper::{Class, Error};
use symfony_http_client::{FactoryItem, MockHttpClient, MockResponse, ResponseFactory, Returned};

use crate::common::{
    FnImportMapConfig, TestResult, array_values, bytes, list, opt_bytes, prop, provider,
    recorded_entry,
};

/// `createMock(RemotePackageDownloader::class)`: `getDependencies()`
/// returns the test's dependencies, for import names of the entries
/// only, and counts its calls.
struct MockDownloader {
    import_names: Vec<Vec<u8>>,
    dependencies: Vec<(Vec<u8>, Vec<Vec<u8>>)>,
    calls: Mutex<usize>,
}

impl PackageDownloader for MockDownloader {
    fn download_packages(
        &self,
        _progress_callback: Option<
            php2rs_rustfony_asset_mapper::import_map::resolver::ProgressCallback<'_>,
        >,
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<Vec<u8>>> {
        Ok(Vec::new())
    }

    fn get_dependencies(
        &self,
        import_name: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<Vec<u8>>> {
        *self.calls.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        assert!(
            self.import_names
                .iter()
                .any(|name| name.as_slice() == import_name),
            "getDependencies() called with an unknown import name"
        );
        self.dependencies
            .iter()
            .find(|(name, _)| name.as_slice() == import_name)
            .map(|(_, dependencies)| dependencies.clone())
            .ok_or_else(|| {
                Error::new(
                    Class::InvalidArgument,
                    format!(
                        "Missing dependencies in test for \"{}\"",
                        String::from_utf8_lossy(import_name)
                    ),
                )
            })
    }

    fn get_vendor_dir(&self) -> Vec<u8> {
        Vec::new()
    }
}

fn get(array: &Value, key: &str) -> Value {
    match array {
        Value::Array(array) => array
            .get(&Key::from_bytes(key.as_bytes()))
            .cloned()
            .unwrap_or(Value::Null),
        other => panic!("not an array: {other:?}"),
    }
}

/// A recorded `PackageVersionProblem`.
fn recorded_problem(object: &Value) -> PackageVersionProblem {
    PackageVersionProblem::new(
        bytes(&prop(object, "packageName")),
        bytes(&prop(object, "dependencyPackageName")),
        bytes(&prop(object, "requiredVersionConstraint")),
        opt_bytes(&prop(object, "installedVersion")).as_deref(),
    )
}

#[test]
fn testCheckVersions() -> TestResult {
    for (name, row) in provider("ImportMapVersionCheckerTest", "testCheckVersions") {
        let [
            import_map_entries,
            dependencies,
            expected_requests,
            expected_problems,
        ] = row.as_slice()
        else {
            panic!("row {name}: {row:?}");
        };
        let entries: Vec<ImportMapEntry> = array_values(import_map_entries)
            .iter()
            .map(recorded_entry)
            .collect();
        let remote_count = entries.iter().filter(|e| e.is_remote_package()).count();

        let Value::Array(dependencies) = dependencies else {
            panic!("row {name}: dependencies");
        };
        let remote_downloader = Arc::new(MockDownloader {
            import_names: entries.iter().map(|e| e.import_name.clone()).collect(),
            dependencies: dependencies
                .iter()
                .map(|(key, value)| (key.bytes().to_vec(), list(value)))
                .collect(),
            calls: Mutex::new(0),
        });

        let mut responses = Vec::new();
        for expected_request in array_values(expected_requests) {
            let url = bytes(&get(&expected_request, "url"));
            let body = php2rs_compatibility_tools::value::json::encode(
                &get(&expected_request, "response"),
                0,
                512,
            )
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();
            let row_name = name.clone();
            responses.push(FactoryItem::Callback(Arc::new(
                move |_method: &str, request_url: &[u8], _: &PhpArray| {
                    assert!(request_url.ends_with(&url), "row {row_name}");
                    Ok(Returned::from(MockResponse::new(
                        body.clone().into_bytes(),
                        PhpArray::new(),
                    )))
                },
            )));
        }
        let http_client = Arc::new(MockHttpClient::new(
            ResponseFactory::sequence(responses),
            None,
        ));

        let version_checker = ImportMapVersionChecker::new(
            Arc::new(FnImportMapConfig::default().with_entries(ImportMapEntries::new(entries))),
            remote_downloader.clone(),
            Some(http_client.clone()),
        )?;
        let problems = version_checker.check_versions()?;
        let expected: Vec<PackageVersionProblem> = array_values(expected_problems)
            .iter()
            .map(recorded_problem)
            .collect();
        assert_eq!(expected, problems, "row {name}");
        assert_eq!(
            i64::try_from(array_values(expected_requests).len())?,
            http_client.get_requests_count(),
            "row {name}"
        );
        assert_eq!(
            remote_count,
            *remote_downloader
                .calls
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
            "row {name}"
        );
    }
    Ok(())
}

#[test]
fn testNpmSpecificConstraints() -> TestResult {
    for (name, row) in provider("ImportMapVersionCheckerTest", "testNpmSpecificConstraints") {
        let [npm_constraint, expected_composer_constraint] = row.as_slice() else {
            panic!("row {name}: {row:?}");
        };
        assert_eq!(
            opt_bytes(expected_composer_constraint),
            ImportMapVersionChecker::convert_npm_constraint(&bytes(npm_constraint))?,
            "row {name}"
        );
    }
    Ok(())
}

#[test]
fn testCompareVersions() {
    let mut versions = [
        "1.0.0",
        "1.0.0-rc.10",
        "1.0.0-rc.1",
        "1.0.0-preview.7",
        "1.0.0-pre.1",
        "1.0.0-beta.11",
        "1.0.0-beta.2",
        "1.0.0-beta",
        "1.0.0-alpha.beta",
        "1.0.0-alpha.1",
        "1.0.0-alpha",
        "1.0.0-1",
        "0.9.0",
    ];
    versions.sort_by(|a, b| compare_versions(a.as_bytes(), b.as_bytes()));

    assert_eq!(
        [
            "0.9.0",
            "1.0.0-1",
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-pre.1",
            "1.0.0-preview.7",
            "1.0.0-rc.1",
            "1.0.0-rc.10",
            "1.0.0",
        ],
        versions
    );
}
