//! `importmap:require` and `importmap:update` with a real
//! `ImportMapVersionChecker` against PHP's (`tests/data/version_problems.json`,
//! recorded by `oracle/recorders/asset_mapper_version_problems.php`): the
//! version problems they print, their other messages, and the exception
//! of a failed metadata request. As in the recorder, the manager is a
//! stub, the registry a `MockHttpClient` and the importmap a scratch
//! directory.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_asset_mapper::command::{ImportMapRequireCommand, ImportMapUpdateCommand};
use php2rs_rustfony_asset_mapper::import_map::resolver::JsDelivrEsmResolver;
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapConfigReader, ImportMapEntries, ImportMapEntry, ImportMapPackageManager,
    ImportMapType, ImportMapVersionChecker, PackageRequireOptions, RemotePackageDownloader,
    RemotePackageStorage,
};
use serde_json::Value as Json;
use symfony_console::ConsoleError;
use symfony_console::command::command::Command;
use symfony_console::env::set_server;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_http_client::{
    JsonMockResponse, MockHttpClient, MockResponse, ResponseFactory, Returned,
};

use crate::common::{ScratchDir, TestResult, s};

type BoxResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn recorded(case: &str) -> Json {
    let data: Json =
        serde_json::from_str(include_str!("data/version_problems.json")).unwrap_or_default();
    data[case].clone()
}

/// The registry: these package metadata (JSON) by URL path, else a 404.
fn registry(metadata: &'static [(&'static str, &'static str)]) -> MockHttpClient {
    MockHttpClient::new(
        ResponseFactory::callback(move |_, url: &[u8], _| {
            let path = url
                .strip_prefix(b"https://registry.npmjs.org/")
                .unwrap_or(url);
            if let Some((_, json)) = metadata.iter().find(|(name, _)| name.as_bytes() == path) {
                let value = php2rs_compatibility_tools::value::json::decode_assoc(
                    json.as_bytes(),
                    512,
                    false,
                )
                .unwrap_or(Value::Null);
                return Ok(Returned::from(JsonMockResponse::new(
                    &value,
                    PhpArray::new(),
                )?));
            }
            let mut info = PhpArray::new();
            info.insert("http_code", Value::Int(404));
            Ok(Returned::from(MockResponse::new(
                br#"{"error":"Not found"}"#.to_vec(),
                info,
            )))
        }),
        None,
    )
}

/// A version checker on a scratch importmap.php and installed.php.
fn checker(
    name: &str,
    metadata: &'static [(&'static str, &'static str)],
) -> BoxResult<(ScratchDir, Arc<ImportMapVersionChecker>)> {
    let dir = ScratchDir::new(&format!("versions-{name}"));
    std::fs::create_dir_all(s(&dir.path("/assets/vendor")))?;
    std::fs::write(
        s(&dir.path("/importmap.php")),
        "<?php return [\
            'app' => ['path' => './assets/app.js', 'entrypoint' => true], \
            'foo' => ['version' => '1.0.0'], \
            'bar' => ['version' => '1.5.0'], \
            'baz' => ['version' => '2.0.0', 'package_specifier' => 'baz-package'], \
            'local' => ['path' => './assets/local.js']];",
    )?;
    std::fs::write(
        s(&dir.path("/assets/vendor/installed.php")),
        "<?php return [\
            'foo' => ['version' => '1.0.0', 'dependencies' => ['bar', 'qux', 'local']], \
            'bar' => ['version' => '1.5.0', 'dependencies' => ['baz', 'missing']], \
            'baz' => ['version' => '2.0.0', 'dependencies' => []]];",
    )?;
    let storage = Arc::new(RemotePackageStorage::new(dir.path("/assets/vendor")));
    let reader = Arc::new(ImportMapConfigReader::new(
        dir.path("/importmap.php"),
        storage.clone(),
    ));
    let resolver = Arc::new(JsDelivrEsmResolver::new(Some(Arc::new(
        MockHttpClient::new(ResponseFactory::None, None),
    )))?);
    let downloader = Arc::new(RemotePackageDownloader::new(
        storage,
        reader.clone(),
        resolver,
    ));
    let checker =
        ImportMapVersionChecker::new(reader, downloader, Some(Arc::new(registry(metadata))))?;
    Ok((dir, Arc::new(checker)))
}

/// A manager whose `requirePackages()` and `update()` return these
/// entries.
struct Manager(Vec<ImportMapEntry>);

impl ImportMapPackageManager for Manager {
    fn require(
        &self,
        _packages: Vec<PackageRequireOptions>,
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<ImportMapEntry>> {
        Ok(self.0.clone())
    }

    fn require_packages(
        &self,
        _packages_to_require: Vec<PackageRequireOptions>,
        _import_map_entries: &mut ImportMapEntries,
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<ImportMapEntry>> {
        Ok(self.0.clone())
    }

    fn update(
        &self,
        _packages: &[&[u8]],
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<ImportMapEntry>> {
        Ok(self.0.clone())
    }
}

fn manager(entries: &[(&str, &str)]) -> Arc<Manager> {
    Arc::new(Manager(
        entries
            .iter()
            .map(|(name, version)| {
                ImportMapEntry::create_remote(
                    name.as_bytes().to_vec(),
                    ImportMapType::Js,
                    format!("/project/assets/vendor/{name}/{name}.index.js").into_bytes(),
                    version.as_bytes().to_vec(),
                    name.as_bytes().to_vec(),
                    false,
                )
            })
            .collect(),
    ))
}

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

/// Runs the command; checks its status and display, or its exception,
/// against the case.
fn run(
    case: &str,
    command: Command,
    input: &[(&str, Value)],
    verbosity: Option<i64>,
) -> TestResult {
    let mut tester = CommandTester::new(command);
    let mut array = PhpArray::new();
    for (key, value) in input {
        array.insert(*key, value.clone());
    }
    let expected = recorded(case);
    let options = ExecuteOptions {
        verbosity,
        ..ExecuteOptions::default()
    };
    // the messages name the console program
    set_server("PHP_SELF", Some("bin/console"));
    set_server("SCRIPT_FILENAME", Some("bin/console"));
    match tester.execute(array, options) {
        Ok(status) => {
            assert_eq!(expected["status"].as_i64(), Some(status), "{case}");
            assert_eq!(
                expected["display"].as_str().unwrap_or("<none>"),
                tester.get_display(true)?,
                "{case}"
            );
        }
        Err(ConsoleError::Other { class, message }) => {
            assert_eq!(expected["class"].as_str(), Some(class.as_str()), "{case}");
            assert_eq!(
                expected["message"].as_str(),
                Some(message.as_str()),
                "{case}"
            );
        }
        Err(e) => panic!("{case}: {e}"),
    }
    Ok(())
}

const PROBLEMS: &[(&str, &str)] = &[
    (
        "foo/1.0.0",
        r#"{"dependencies":{"bar":"^2.0.0"},"peerDependencies":{"qux":"^1.0","local":"^3"}}"#,
    ),
    (
        "bar/1.5.0",
        r#"{"dependencies":{"baz-package":"~2.0","missing":"latest"}}"#,
    ),
];
const SATISFIED: &[(&str, &str)] = &[
    (
        "foo/1.0.0",
        r#"{"dependencies":{"bar":"1.x || 2.x","qux":"next"}}"#,
    ),
    (
        "bar/1.5.0",
        r#"{"peerDependencies":{"baz-package":"2.0.0 - 3"}}"#,
    ),
];
const NUMBERS: &[(&str, &str)] = &[
    ("foo/1.0.0", r#"{"dependencies":{"bar":1}}"#),
    ("bar/1.5.0", r#"{"dependencies":{"baz-package":"v2.x"}}"#),
];
const FAILING: &[(&str, &str)] = &[("bar/1.5.0", r#"{"dependencies":{"baz-package":"^1"}}"#)];

#[test]
fn require_prints_version_problems() -> TestResult {
    let (_dir, version_checker) = checker("require", PROBLEMS)?;
    run(
        "require: problems",
        ImportMapRequireCommand::command(
            manager(&[("lodash", "4.17.21")]),
            version_checker.clone(),
            b"/project",
        )?,
        &[
            ("packages", list(&["lodash"])),
            ("--dry-run", Value::Bool(true)),
        ],
        None,
    )?;
    run(
        "require: verbose",
        ImportMapRequireCommand::command(
            manager(&[("lodash", "4.17.21"), ("json5", "1.0.0")]),
            version_checker.clone(),
            b"/project",
        )?,
        &[
            ("packages", list(&["lodash", "json5"])),
            ("--dry-run", Value::Bool(true)),
        ],
        Some(64),
    )?;
    run(
        "require: path with two packages",
        ImportMapRequireCommand::command(manager(&[]), version_checker.clone(), b"/project")?,
        &[
            ("packages", list(&["a", "b"])),
            ("--path", Value::from("./x.js")),
        ],
        None,
    )?;
    run(
        "require: invalid name",
        ImportMapRequireCommand::command(manager(&[]), version_checker, b"/project")?,
        &[("packages", list(&["@"]))],
        None,
    )
}

#[test]
fn update_prints_version_problems() -> TestResult {
    let (_satisfied_dir, satisfied) = checker("update-satisfied", SATISFIED)?;
    run(
        "update: all",
        ImportMapUpdateCommand::command(manager(&[]), satisfied.clone())?,
        &[],
        None,
    )?;
    run(
        "update: one package",
        ImportMapUpdateCommand::command(manager(&[("foo", "1.0.0")]), satisfied)?,
        &[("packages", list(&["foo"]))],
        None,
    )?;
    let (_numbers_dir, numbers) = checker("update-numbers", NUMBERS)?;
    run(
        "update: two packages",
        ImportMapUpdateCommand::command(manager(&[("foo", "1.0.0"), ("bar", "1.5.0")]), numbers)?,
        &[("packages", list(&["foo", "bar"]))],
        None,
    )?;
    let (_failing_dir, failing) = checker("update-failing", FAILING)?;
    run(
        "update: metadata error",
        ImportMapUpdateCommand::command(manager(&[]), failing)?,
        &[],
        None,
    )
}
