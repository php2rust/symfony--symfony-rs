//! The commands' output against PHP's (`tests/data/commands.json`, recorded
//! by `oracle/recorders/asset_mapper_commands.php`): `importmap:outdated`,
//! `importmap:audit`, `importmap:remove` and `assets:compress` on mock HTTP
//! responses and a scratch importmap.php.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_asset_mapper::command::{
    CompressAssetsCommand, ImportMapAuditCommand, ImportMapOutdatedCommand, ImportMapRemoveCommand,
};
use php2rs_rustfony_asset_mapper::compressor::CompressorInterface;
use php2rs_rustfony_asset_mapper::import_map::resolver::JsDelivrEsmResolver;
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapAuditor, ImportMapConfigReader, ImportMapManager, ImportMapUpdateChecker,
    RemotePackageDownloader, RemotePackageStorage,
};
use serde_json::Value as Json;
use symfony_console::command::command::Command;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_http_client::{
    JsonMockResponse, MockHttpClient, MockResponse, ResponseFactory, Returned,
};

use crate::common::{FnAssetMapper, ScratchDir, TestResult, s};

type BoxResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn recorded(case: &str) -> Json {
    let data: Json = serde_json::from_str(include_str!("data/commands.json")).unwrap_or_default();
    data[case].clone()
}

/// A scratch directory with this importmap.php (its `return [...]` body).
fn scratch(name: &str, entries: &str) -> ScratchDir {
    let dir = ScratchDir::new(name);
    std::fs::create_dir_all(s(&dir.path("/assets/vendor"))).unwrap_or_default();
    std::fs::write(
        s(&dir.path("/importmap.php")),
        format!("<?php return [{entries}];"),
    )
    .unwrap_or_default();
    dir
}

fn config_reader(dir: &ScratchDir) -> Arc<ImportMapConfigReader> {
    Arc::new(ImportMapConfigReader::new(
        dir.path("/importmap.php"),
        Arc::new(RemotePackageStorage::new(dir.path("/assets/vendor"))),
    ))
}

/// Runs the command; checks its status and display against the case.
fn run(case: &str, command: Command, input: &[(&str, Value)]) -> TestResult {
    let mut tester = CommandTester::new(command);
    let mut array = PhpArray::new();
    for (key, value) in input {
        array.insert(*key, value.clone());
    }
    let status = tester.execute(array, ExecuteOptions::default())?;
    let expected = recorded(case);
    assert_eq!(expected["status"].as_i64(), Some(status), "{case}");
    assert_eq!(
        expected["display"].as_str().unwrap_or("<none>"),
        tester.get_display(true)?,
        "{case}"
    );
    Ok(())
}

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

/// The npm registry: these latest versions, else a 404.
fn registry() -> MockHttpClient {
    MockHttpClient::new(
        ResponseFactory::callback(|_, url: &[u8], _| {
            let latest = match url.strip_prefix(b"https://registry.npmjs.org/".as_slice()) {
                Some(b"@hotwired/stimulus") => "4.0.1",
                Some(b"json5") => "1.2.0",
                Some(b"bootstrap") => "5.3.2",
                Some(b"lodash") => "4.17.21",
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
        }),
        None,
    )
}

const OUTDATED_ENTRIES: &str = "
    'app' => ['path' => './assets/app.js', 'entrypoint' => true],
    '@hotwired/stimulus' => ['version' => '3.2.1'],
    'json5' => ['version' => '1.0.0'],
    'bootstrap' => ['version' => '5.3.1'],
    'bootstrap/dist/css/bootstrap.min.css' => ['version' => '5.3.1', 'type' => 'css'],
    'lodash' => ['version' => '4.17.21'],
";

fn outdated(dir: &ScratchDir) -> BoxResult<Command> {
    let checker = ImportMapUpdateChecker::new(config_reader(dir), Some(Arc::new(registry())))?;
    Ok(ImportMapOutdatedCommand::command(Arc::new(checker))?)
}

#[test]
fn outdated_command() -> TestResult {
    let none = scratch("outdated-none", "");
    let up_to_date = scratch(
        "outdated-up-to-date",
        "'lodash' => ['version' => '4.17.21']",
    );
    let updates = scratch("outdated-updates", OUTDATED_ENTRIES);
    run("outdated: no packages", outdated(&none)?, &[])?;
    run(
        "outdated: no packages, json",
        outdated(&none)?,
        &[("--format", Value::from("json"))],
    )?;
    run("outdated: up to date", outdated(&up_to_date)?, &[])?;
    run("outdated: updates", outdated(&updates)?, &[])?;
    run(
        "outdated: updates, json",
        outdated(&updates)?,
        &[("--format", Value::from("json"))],
    )?;
    run(
        "outdated: one package",
        outdated(&updates)?,
        &[("packages", list(&["json5"]))],
    )
}

const AUDIT_ENTRIES: &str = "
    'json5' => ['version' => '1.0.0'],
    'lodash' => ['version' => '4.17.21'],
    'bootstrap' => ['version' => '5.3.1'],
";

/// `$advisory($severity, $name, $patched, $cve)`.
fn advisory(severity: &str, name: &str, patched: Option<&str>, cve: Option<&str>) -> Json {
    serde_json::json!({
        "ghsa_id": format!("GHSA-{severity}"),
        "cve_id": cve,
        "url": format!("https://github.com/advisories/GHSA-{severity}"),
        "summary": format!("A {severity} issue in {name}."),
        "severity": severity,
        "vulnerabilities": [{
            "package": {"ecosystem": "npm", "name": name},
            "vulnerable_version_range": "< 9.0.0",
            "first_patched_version": patched,
        }],
    })
}

fn audit(dir: &ScratchDir, advisories: &[Json]) -> BoxResult<Command> {
    let body = php2rs_compatibility_tools::value::json::decode_assoc(
        serde_json::to_string(advisories)?.as_bytes(),
        512,
        false,
    )?;
    let response = JsonMockResponse::new(&body, PhpArray::new())?;
    let client = MockHttpClient::new(ResponseFactory::response(response), None);
    let auditor = ImportMapAuditor::new(config_reader(dir), Some(Arc::new(client)))?;
    Ok(ImportMapAuditCommand::command(Arc::new(auditor))?)
}

#[test]
fn audit_command() -> TestResult {
    let dir = scratch("audit", AUDIT_ENTRIES);
    let one = scratch("audit-one", "'json5' => ['version' => '1.0.0']");
    let advisories = [
        advisory("high", "json5", Some("9.0.0"), Some("CVE-2050-1")),
        advisory("critical", "lodash", None, None),
        advisory("high", "lodash", Some("9.0.0"), Some("CVE-2050-2")),
        advisory("low", "bootstrap", Some("9.0.1"), None),
    ];
    let json = || [("--format", Value::from("json"))];
    run("audit: no vulnerabilities", audit(&dir, &[])?, &[])?;
    run(
        "audit: no vulnerabilities, json",
        audit(&dir, &[])?,
        &json(),
    )?;
    run("audit: vulnerabilities", audit(&dir, &advisories)?, &[])?;
    run(
        "audit: vulnerabilities, json",
        audit(&dir, &advisories)?,
        &json(),
    )?;
    run(
        "audit: one vulnerability",
        audit(&one, &advisories[..1])?,
        &[],
    )?;

    let mut tester = CommandTester::new(audit(&dir, &[])?);
    let mut input = PhpArray::new();
    input.insert("--format", Value::from("xml"));
    let error = tester
        .execute(input, ExecuteOptions::default())
        .expect_err("no exception");
    let expected = recorded("audit: unknown format");
    assert_eq!(expected["class"].as_str(), Some(error.class()));
    assert_eq!(
        expected["message"].as_str().unwrap_or_default(),
        error.to_string()
    );
    Ok(())
}

fn remove(case: &str, packages: &[&str]) -> TestResult {
    let dir = scratch(
        "remove",
        "'app' => ['path' => './assets/app.js'], 'lodash' => ['version' => '4.17.21'], 'json5' => ['version' => '1.0.0']",
    );
    let reader = config_reader(&dir);
    let storage = Arc::new(RemotePackageStorage::new(dir.path("/assets/vendor")));
    let resolver = Arc::new(JsDelivrEsmResolver::new(Some(Arc::new(
        MockHttpClient::new(ResponseFactory::None, None),
    )))?);
    let downloader = RemotePackageDownloader::new(storage, reader.clone(), resolver.clone());
    let manager = ImportMapManager::new(
        Arc::new(FnAssetMapper::default()),
        reader,
        Arc::new(downloader),
        resolver,
    );

    run(
        case,
        ImportMapRemoveCommand::command(Arc::new(manager))?,
        &[("packages", list(packages))],
    )?;
    assert_eq!(
        recorded(case)["importmap.php"].as_str().unwrap_or_default(),
        std::fs::read_to_string(s(&dir.path("/importmap.php")))?,
        "{case}"
    );
    Ok(())
}

#[test]
fn remove_command() -> TestResult {
    remove("remove: one package", &["lodash"])?;
    remove("remove: two packages", &["lodash", "json5"])
}

#[derive(Default)]
struct RecordingCompressor(Mutex<Vec<String>>);

impl CompressorInterface for RecordingCompressor {
    fn compress(&self, path: &[u8]) -> php2rs_rustfony_asset_mapper::Result<()> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(s(path));
        Ok(())
    }
}

#[test]
fn compress_command() -> TestResult {
    let compressor = Arc::new(RecordingCompressor::default());
    run(
        "compress: one file",
        CompressAssetsCommand::command(compressor.clone())?,
        &[("paths", list(&["a.css"]))],
    )?;
    run(
        "compress: two files",
        CompressAssetsCommand::command(compressor.clone())?,
        &[("paths", list(&["a.css", "b.js"]))],
    )?;
    let expected: Vec<String> =
        serde_json::from_value(recorded("compress: two files")["compressed"].clone())?;
    assert_eq!(
        expected,
        *compressor.0.lock().unwrap_or_else(PoisonError::into_inner)
    );
    Ok(())
}
