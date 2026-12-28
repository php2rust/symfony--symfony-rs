//! `asset-map:compile` and `debug:asset-map` against PHP's
//! (`tests/data/compile_debug.json`, recorded by
//! `oracle/recorders/asset_mapper_compile_debug.php`): the display, the
//! status code and the files the compile command writes, on a scratch
//! project. The upstream tests of these commands need a kernel.
//!
//! Upstream: none

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_asset_mapper::command::{AssetMapperCompileCommand, DebugAssetMapperCommand};
use php2rs_rustfony_asset_mapper::event::PreAssetsCompileEvent;
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapConfigReader, ImportMapGenerator, RemotePackageStorage,
};
use php2rs_rustfony_asset_mapper::path::LocalPublicAssetsFilesystem;
use php2rs_rustfony_asset_mapper::{
    AssetMapperInterface, AssetMapperRepository, Assets, CompiledAssetMapperConfigReader,
    MappedAsset, MappedAssetArgs,
};
use serde_json::Value as Json;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _, Listener};

use crate::common::{TestResult, s};

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/compile_debug.json")).unwrap_or_default()
});

const LONG: &str = "lib/a-very-long-directory-name/for-the-shortening-check/module.js";

/// The recorder's `ListMapper`.
struct ListMapper(Vec<Arc<MappedAsset>>);

impl AssetMapperInterface for ListMapper {
    fn get_asset(
        &self,
        logical_path: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<Option<Arc<MappedAsset>>> {
        Ok(self
            .0
            .iter()
            .find(|a| a.logical_path == logical_path)
            .cloned())
    }

    fn all_assets(&self) -> Assets<'_> {
        Box::new(self.0.iter().cloned().map(Ok))
    }

    fn get_asset_from_source_path(
        &self,
        source_path: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<Option<Arc<MappedAsset>>> {
        Ok(self
            .0
            .iter()
            .find(|a| a.source_path().is_ok_and(|path| path == source_path))
            .cloned())
    }

    fn get_public_path(
        &self,
        logical_path: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<Option<Vec<u8>>> {
        Ok(self
            .get_asset(logical_path)?
            .and_then(|a| a.public_path().ok().map(<[u8]>::to_vec)))
    }
}

/// The scratch project. Its path must not hold the names the debug command
/// searches for ("app", "lib"), as the recorder's `/tmp/am-compile-*` does
/// not: the command also searches the absolute source paths.
struct ScratchDir(Vec<u8>);

impl ScratchDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("am-compile-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{name}: {e}"));
        let dir = php2rs_compatibility_tools::value::path::from_path(&dir);
        Self(php2rs_compatibility_tools::value::path::realpath(&dir).unwrap_or(dir))
    }

    fn path(&self, suffix: &str) -> Vec<u8> {
        [self.0.as_slice(), suffix.as_bytes()].concat()
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(s(&self.0));
    }
}

/// `project()`: the scratch project's files and importmap.php.
fn project(name: &str) -> ScratchDir {
    let dir = ScratchDir::new(name);
    for (path, contents) in [
        ("assets/app.js", "console.log('app');\n"),
        ("assets/styles/app.css", "body {}\n"),
        (
            "assets/vendor/lodash/lodash.index.js",
            "export default {};\n",
        ),
        (LONG, "export {};\n"),
    ] {
        let file = s(&dir.path(&format!("/{path}")));
        if let Some(parent) = std::path::Path::new(&file).parent() {
            std::fs::create_dir_all(parent).unwrap_or_default();
        }
        std::fs::write(&file, contents).unwrap_or_default();
    }
    std::fs::write(
        s(&dir.path("/importmap.php")),
        "<?php return ['app' => ['path' => './assets/app.js', 'entrypoint' => true], 'lodash' => ['path' => './assets/vendor/lodash/lodash.index.js']];",
    )
    .unwrap_or_default();
    dir
}

fn asset(
    dir: &ScratchDir,
    logical_path: &str,
    source: &str,
    public_path: &str,
    content: Option<&str>,
    digest: &str,
    is_vendor: bool,
) -> Arc<MappedAsset> {
    let mut without_digest = b"/assets/".to_vec();
    without_digest.extend_from_slice(logical_path.as_bytes());
    Arc::new(MappedAsset::with(
        logical_path.as_bytes(),
        MappedAssetArgs {
            source_path: Some(dir.path(&format!("/{source}"))),
            public_path_without_digest: Some(without_digest),
            public_path: Some(public_path.as_bytes().to_vec()),
            content: content.map(|text| text.as_bytes().to_vec()),
            digest: Some(digest.as_bytes().to_vec()),
            is_vendor,
            ..MappedAssetArgs::default()
        },
    ))
}

/// `mapper($dir)`.
fn mapper(dir: &ScratchDir) -> Arc<ListMapper> {
    let long_public = format!("/assets/{}-0a1.js", &LONG[..LONG.len() - 3]);
    Arc::new(ListMapper(vec![
        asset(
            dir,
            "app.js",
            "assets/app.js",
            "/assets/app-abc123.js",
            Some("console.log('app');\n"),
            "abc123",
            false,
        ),
        asset(
            dir,
            "styles/app.css",
            "assets/styles/app.css",
            "/assets/styles/app-def456.css",
            None,
            "def456",
            false,
        ),
        asset(
            dir,
            "vendor/lodash/lodash.index.js",
            "assets/vendor/lodash/lodash.index.js",
            "/assets/vendor/lodash/lodash.index-789.js",
            Some("export default {};\n"),
            "789",
            true,
        ),
        asset(
            dir,
            LONG,
            LONG,
            &long_public,
            Some("export {};\n"),
            "0a1",
            false,
        ),
    ]))
}

/// `files($dir)`: every file under the directory, relative, with its
/// contents.
fn files(dir: &std::path::Path) -> BTreeMap<String, String> {
    fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if let Ok(relative) = path.strip_prefix(root) {
                out.insert(
                    relative.to_string_lossy().replace('\\', "/"),
                    std::fs::read_to_string(&path).unwrap_or_default(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// The recorded cases: debug mode off without a dispatcher, or on with a
/// listener.
fn compile(case: &str, debug: bool) -> TestResult {
    let listener = debug;
    let dir = project("compile");
    let mapper = mapper(&dir);
    let compiled_config_reader = Arc::new(CompiledAssetMapperConfigReader::new(
        dir.path("/public/assets"),
    ));
    let import_map_config_reader = Arc::new(ImportMapConfigReader::new(
        dir.path("/importmap.php"),
        Arc::new(RemotePackageStorage::new(dir.path("/assets/vendor"))),
    ));
    let dispatcher = listener.then(|| {
        let dispatcher = EventDispatcher::new();
        dispatcher
            .add_listener(
                PreAssetsCompileEvent::CLASS,
                Listener::closure(|event, _, _| {
                    if let Some(event) = event.downcast_mut::<PreAssetsCompileEvent>() {
                        event
                            .get_output()
                            .writeln("The <info>listener</info> ran.")
                            .map_err(|e| -> symfony_event_dispatcher::Throwable { Box::new(e) })?;
                    }
                    Ok(())
                }),
                0,
            )
            .unwrap_or_default();
        Arc::new(dispatcher) as _
    });
    let command = AssetMapperCompileCommand::command(
        compiled_config_reader.clone(),
        mapper.clone(),
        Arc::new(ImportMapGenerator::new(
            mapper,
            compiled_config_reader,
            import_map_config_reader,
        )),
        Arc::new(LocalPublicAssetsFilesystem::new(dir.path("/public"))),
        &dir.0,
        debug,
        dispatcher,
    )?;
    let mut tester = CommandTester::new(command);
    let status = tester.execute(PhpArray::new(), ExecuteOptions::default())?;

    let expected = &DATA["compile"][case];
    assert_eq!(expected["status"].as_i64(), Some(status), "{case}");
    assert_eq!(
        expected["display"].as_str().unwrap_or_default(),
        tester.get_display(true)?,
        "{case}"
    );
    let expected_files: BTreeMap<String, String> =
        serde_json::from_value(expected["files"].clone())?;
    assert_eq!(
        expected_files,
        files(&std::path::PathBuf::from(s(&dir.path("/public")))),
        "{case}"
    );
    Ok(())
}

#[test]
fn compile_command() -> TestResult {
    compile("no debug", false)?;
    compile("debug and a listener", true)
}

#[test]
fn debug_command() -> TestResult {
    let dir = project("debug");
    let runs = DATA["debug"].as_object().cloned().unwrap_or_default();
    assert_eq!(9, runs.len());
    for (case, run) in runs {
        let command = DebugAssetMapperCommand::command(
            mapper(&dir),
            Arc::new(AssetMapperRepository::new(
                vec![
                    (b"assets".to_vec(), Vec::new()),
                    (b"lib".to_vec(), b"lib".to_vec()),
                ],
                dir.0.clone(),
            )),
            &dir.0,
        )?;
        let mut input = PhpArray::new();
        for (key, value) in run["input"].as_object().cloned().unwrap_or_default() {
            let value = match value {
                Json::Bool(flag) => Value::Bool(flag),
                other => Value::from(other.as_str().unwrap_or_default()),
            };
            input.insert(key.as_str(), value);
        }
        let mut tester = CommandTester::new(command);
        let status = tester.execute(input, ExecuteOptions::default())?;
        assert_eq!(run["status"].as_i64(), Some(status), "{case}");
        assert_eq!(
            run["display"].as_str().unwrap_or_default(),
            tester.get_display(true)?,
            "{case}"
        );
    }
    Ok(())
}
