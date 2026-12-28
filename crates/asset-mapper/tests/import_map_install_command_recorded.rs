//! `importmap:install` against PHP's output
//! (`tests/data/import_map_install.json`, recorded by
//! `oracle/recorders/asset_mapper_import_map_install.php`): the status, the
//! display (progress bar and result) and the downloaded files, on a
//! scratch importmap.php and a mock CDN that serves each package's `+esm`
//! file.
//!
//! Upstream: none

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_asset_mapper::command::ImportMapInstallCommand;
use php2rs_rustfony_asset_mapper::import_map::resolver::JsDelivrEsmResolver;
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapConfigReader, RemotePackageDownloader, RemotePackageStorage,
};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_http_client::{MockHttpClient, MockResponse, ResponseFactory, Returned};

use crate::common::{ScratchDir, TestResult, s};

type BoxResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

static RECORDED: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/import_map_install.json")).unwrap_or_default()
});

/// The recorder's importmap.php entries of a case (`return [...]` body).
fn entries(case: &str) -> &'static str {
    match case {
        "nothing" => "'app' => ['path' => './assets/app.js', 'entrypoint' => true]",
        "one package" => {
            "'app' => ['path' => './assets/app.js', 'entrypoint' => true], 'lodash' => ['version' => '4.17.21']"
        }
        _ => "'lodash' => ['version' => '4.17.21'], 'json5' => ['version' => '1.0.0']",
    }
}

/// The CDN: `export default "<url>";` for every URL.
fn cdn() -> MockHttpClient {
    MockHttpClient::new(
        ResponseFactory::callback(|_, url: &[u8], _| {
            let mut body = b"export default \"".to_vec();
            body.extend_from_slice(url);
            body.extend_from_slice(b"\";");
            let mut headers = PhpArray::new();
            headers.insert("content-type", "application/javascript".into());
            let mut info = PhpArray::new();
            info.insert(
                "response_headers",
                php2rs_compatibility_tools::value::Value::Array(headers),
            );
            Ok(Returned::from(MockResponse::new(body, info)))
        }),
        None,
    )
}

/// The files under `dir`, by their path from `root`.
fn files(
    root: &std::path::Path,
    dir: &std::path::Path,
    out: &mut BTreeMap<String, String>,
) -> BoxResult<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            files(root, &path, out)?;
        } else {
            let name = path
                .strip_prefix(root)?
                .to_string_lossy()
                .replace('\\', "/");
            out.insert(name, std::fs::read_to_string(&path)?);
        }
    }
    Ok(())
}

/// What the recorder gives for a case.
fn install(case: &str) -> BoxResult<Json> {
    let dir = ScratchDir::new(&format!("install-{}", case.replace(' ', "-")));
    std::fs::create_dir_all(s(&dir.path("/assets/vendor")))?;
    std::fs::write(
        s(&dir.path("/importmap.php")),
        format!("<?php return [{}];", entries(case)),
    )?;
    let storage = Arc::new(RemotePackageStorage::new(dir.path("/assets/vendor")));
    let reader = Arc::new(ImportMapConfigReader::new(
        dir.path("/importmap.php"),
        storage.clone(),
    ));
    let resolver = Arc::new(JsDelivrEsmResolver::new(Some(Arc::new(cdn())))?);
    let downloader = RemotePackageDownloader::new(storage, reader, resolver);

    let mut tester = CommandTester::new(ImportMapInstallCommand::command(
        Arc::new(downloader),
        dir.0.clone(),
    )?);
    let status = tester.execute(PhpArray::new(), ExecuteOptions::default())?;
    let root = std::path::PathBuf::from(s(&dir.0));
    let mut found = BTreeMap::new();
    files(&root, &root.join("assets/vendor"), &mut found)?;

    Ok(json!({
        "status": status,
        "display": tester.get_display(true)?,
        "files": if found.is_empty() { json!([]) } else { json!(found) },
    }))
}

#[rstest]
#[case::nothing("nothing")]
#[case::one_package("one package")]
#[case::two_packages("two packages")]
fn importmap_install_as_php(#[case] case: &str) -> TestResult {
    assert_eq!(install(case)?, RECORDED[case]);
    Ok(())
}
