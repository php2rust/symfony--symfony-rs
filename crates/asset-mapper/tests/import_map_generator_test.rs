//! Port of ImportMap/ImportMapGeneratorTest.php.
//!
//! The provider rows build `MappedAsset` objects, so they are written here
//! as upstream writes them. `assertEquals()` on the data ignores the key
//! order (PHPUnit compares associative arrays by key); `assertSame()` and
//! the explicit order check keep it.
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/ImportMapGeneratorTest.php

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_asset_mapper::import_map::{
    ENTRIES_ALL, ENTRIES_REACHABLE, ImportMapEntries, ImportMapEntry, ImportMapGenerator,
    ImportMapType, JavaScriptImport,
};
use php2rs_rustfony_asset_mapper::{
    Class, CompiledAssetMapperConfig, CompiledAssetMapperConfigReader, MappedAsset, MappedAssetArgs,
};
use rstest::rstest;
use symfony_filesystem::Path;

use crate::common::{
    FnAssetMapper, FnImportMapConfig, ScratchDir, TestResult, fixture, s, set_launcher,
};

/// `createStub(CompiledAssetMapperConfigReader::class)`, or a mock whose
/// `configExists($filename)` is true and `loadConfig()` answers `data`;
/// it counts the calls (`expects($this->once())`).
#[derive(Default)]
struct CompiledConfig {
    files: Mutex<Vec<(Vec<u8>, Value)>>,
    calls: Mutex<Vec<(&'static str, Vec<u8>)>>,
}

impl CompiledConfig {
    fn cached(filename: &str, data: Value) -> Self {
        let config = Self::default();
        config.set(filename, data);
        config
    }

    /// `$compiled[$filename] = $data`.
    fn set(&self, filename: &str, data: Value) {
        let mut files = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        files.retain(|(name, _)| name != filename.as_bytes());
        files.push((filename.as_bytes().to_vec(), data));
    }

    fn file(&self, filename: &[u8]) -> Option<Value> {
        self.files
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|(name, _)| name == filename)
            .map(|(_, data)| data.clone())
    }

    fn calls(&self) -> Vec<(&'static str, Vec<u8>)> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn record(&self, method: &'static str, filename: &[u8]) {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((method, filename.to_vec()));
    }
}

impl CompiledAssetMapperConfig for CompiledConfig {
    fn config_exists(&self, filename: &[u8]) -> bool {
        self.record("configExists", filename);
        self.file(filename).is_some()
    }

    fn load_config(&self, filename: &[u8]) -> php2rs_rustfony_asset_mapper::Result<Value> {
        self.record("loadConfig", filename);
        Ok(self.file(filename).unwrap_or_default())
    }

    fn save_config(
        &self,
        _filename: &[u8],
        _data: &Value,
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<u8>> {
        Ok(Vec::new())
    }

    fn remove_config(&self, _filename: &[u8]) -> php2rs_rustfony_asset_mapper::Result<()> {
        Ok(())
    }
}

/// The optional arguments of `new MappedAsset(...)` the tests use.
#[derive(Default)]
struct Asset {
    source_path: Option<&'static str>,
    public_path_without_digest: Option<&'static str>,
    public_path: Option<&'static str>,
    java_script_imports: Vec<JavaScriptImport>,
    content: Option<&'static str>,
}

fn asset(logical_path: &str, args: Asset) -> Arc<MappedAsset> {
    Arc::new(MappedAsset::with(
        logical_path,
        MappedAssetArgs {
            source_path: args.source_path.map(|p| p.as_bytes().to_vec()),
            public_path_without_digest: args
                .public_path_without_digest
                .map(|p| p.as_bytes().to_vec()),
            public_path: args.public_path.map(|p| p.as_bytes().to_vec()),
            java_script_imports: args.java_script_imports,
            content: args.content.map(|c| c.as_bytes().to_vec()),
            ..MappedAssetArgs::default()
        },
    ))
}

/// `new JavaScriptImport($importName, assetLogicalPath: $asset->logicalPath,
/// assetSourcePath: $asset->sourcePath, isLazy: $lazy,
/// addImplicitlyToImportMap: $implicit)`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the isLazy and addImplicitlyToImportMap arguments of upstream's calls"
)]
fn import(name: &str, of: &MappedAsset, lazy: bool, implicit: bool) -> JavaScriptImport {
    JavaScriptImport::new(
        name,
        of.logical_path.clone(),
        of.source_path().map_or_else(|_| Vec::new(), <[u8]>::to_vec),
    )
    .lazy(lazy)
    .implicit(implicit)
}

/// `createLocalEntry($importName, path: $path, type: $type,
/// isEntrypoint: $isEntrypoint)`.
fn local(import_name: &str, path: &str, r#type: ImportMapType, entrypoint: bool) -> ImportMapEntry {
    ImportMapEntry::create_local(import_name, r#type, path, entrypoint)
}

/// `createRemoteEntry($importName, version: $version, path: $path)`.
fn remote(import_name: &str, version: &str, path: &str) -> ImportMapEntry {
    ImportMapEntry::create_remote(
        import_name,
        ImportMapType::Js,
        path,
        version,
        import_name,
        false,
    )
}

/// Collapses `..` and `.` segments, as the mocked
/// `getAssetFromSourcePath()` does.
fn un_collapse_path(path: &[u8]) -> Vec<u8> {
    let mut parts: Vec<&[u8]> = Vec::new();
    for part in path.split(|&b| b == b'/') {
        if part == b".." {
            parts.pop();
            continue;
        }
        if part != b"." {
            parts.push(part);
        }
    }
    parts.join(&b'/')
}

type Resolved = Arc<Mutex<HashMap<Vec<u8>, usize>>>;

/// `mockAssetMapper($mappedAssets, $resolvedAssets)`.
fn mock_asset_mapper(mapped_assets: Vec<Arc<MappedAsset>>, resolved: &Resolved) -> FnAssetMapper {
    let by_logical = mapped_assets.clone();
    let resolved = Arc::clone(resolved);
    FnAssetMapper::default()
        .on_get_asset(move |logical_path| {
            *resolved
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(logical_path.to_vec())
                .or_default() += 1;
            Ok(by_logical
                .iter()
                .find(|asset| asset.logical_path == logical_path)
                .cloned())
        })
        .on_source_path(move |source_path| {
            let source_path = un_collapse_path(source_path);
            Ok(mapped_assets
                .iter()
                .find(|asset| {
                    asset
                        .source_path()
                        .is_ok_and(|p| un_collapse_path(p) == source_path)
                })
                .cloned())
        })
}

/// `mockImportMap($importMapEntries)` on a config reader stub;
/// `convertPathToFilesystemPath()` is mocked when `root` is given.
fn mock_import_map(entries: Vec<ImportMapEntry>, fake_root: bool) -> FnImportMapConfig {
    let entries = ImportMapEntries::new(entries);
    let lookup = entries.clone();
    let config = FnImportMapConfig::default()
        .with_entries(entries)
        .on_find_root(move |name| lookup.get(name).ok().cloned());
    if fake_root {
        config.on_convert_path(|path| {
            if !path.starts_with(b".") {
                return Ok(path.to_vec());
            }
            Ok(Path::join(&[b"/fake/root", path])?)
        })
    } else {
        config
    }
}

/// `createImportMapGenerator()`.
fn generator(
    asset_mapper: FnAssetMapper,
    compiled: Arc<dyn CompiledAssetMapperConfig>,
    config: FnImportMapConfig,
) -> ImportMapGenerator {
    ImportMapGenerator::new(Arc::new(asset_mapper), compiled, Arc::new(config))
}

/// An importmap data row: `['path' => ..., 'type' => ..., 'preload' => true]`.
fn row(path: &str, r#type: &str, preload: bool) -> Value {
    let mut data = PhpArray::new();
    data.insert(Key::from_bytes(b"path"), string(path));
    data.insert(Key::from_bytes(b"type"), string(r#type));
    if preload {
        data.insert(Key::from_bytes(b"preload"), Value::Bool(true));
    }
    Value::Array(data)
}

fn string(text: &str) -> Value {
    Value::from(PhpString::from(text.as_bytes().to_vec()))
}

fn map(rows: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in rows {
        array.insert(Key::from_bytes(key.as_bytes()), value);
    }
    array
}

fn key_text(key: &Key) -> String {
    match key {
        Key::Int(index) => index.to_string(),
        Key::Str(name) => s(name.as_bytes()),
    }
}

/// `assertEquals()` on the data: the keys in any order, at every level.
fn loose(array: &PhpArray) -> BTreeMap<String, String> {
    array
        .iter()
        .map(|(key, value)| {
            let text = match value {
                Value::Array(inner) => format!("{:?}", loose(inner)),
                other => format!("{other:?}"),
            };
            (key_text(key), text)
        })
        .collect()
}

fn keys(array: &PhpArray) -> Vec<String> {
    array.keys().map(key_text).collect()
}

fn strings(array: &PhpArray) -> Vec<String> {
    array
        .values()
        .map(|value| match value {
            Value::String(text) => s(text.as_bytes()),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn testGetEntrypointNames() -> TestResult {
    let config = mock_import_map(
        vec![
            local("entry1", "/any", ImportMapType::Js, true),
            local("entry2", "/any", ImportMapType::Js, true),
            local("not_entrypoint", "/any", ImportMapType::Js, false),
        ],
        false,
    );
    let manager = generator(
        FnAssetMapper::default(),
        Arc::<CompiledConfig>::default(),
        config,
    );

    assert_eq!(
        manager.get_entrypoint_names()?,
        vec![b"entry1".to_vec(), b"entry2".to_vec()]
    );
    Ok(())
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "upstream's test, one statement per asset"
)]
fn testGetImportMapData() -> TestResult {
    let config = mock_import_map(
        vec![
            local("entry1", "entry1.js", ImportMapType::Js, true),
            local("entry2", "entry2.js", ImportMapType::Js, true),
            local("entry3", "entry3.js", ImportMapType::Js, true),
            local(
                "normal_js_file",
                "normal_js_file.js",
                ImportMapType::Js,
                false,
            ),
            local(
                "css_in_importmap",
                "styles/css_in_importmap.css",
                ImportMapType::Css,
                false,
            ),
            local(
                "never_imported_css",
                "styles/never_imported_css.css",
                ImportMapType::Css,
                false,
            ),
        ],
        false,
    );

    let digested =
        |logical: &str, source: &'static str, public: &'static str, digest: &'static str| {
            asset(
                logical,
                Asset {
                    source_path: Some(source),
                    public_path_without_digest: Some(public),
                    public_path: Some(digest),
                    ..Asset::default()
                },
            )
        };
    let imported_file1 = digested(
        "imported_file1.js",
        "/path/to/imported_file1.js",
        "/assets/imported_file1.js",
        "/assets/imported_file1-d1g35t.js",
    );
    let imported_file2 = digested(
        "imported_file2.js",
        "/path/to/imported_file2.js",
        "/assets/imported_file2.js",
        "/assets/imported_file2-d1g35t.js",
    );
    let imported_file3 = digested(
        "imported_file3.js",
        "/path/to/imported_file3.js",
        "/assets/imported_file3.js",
        "/assets/imported_file3-d1g35t.js",
    );
    let normal_js_file = digested(
        "normal_js_file.js",
        "/path/to/normal_js_file.js",
        "/assets/normal_js_file.js",
        "/assets/normal_js_file-d1g35t.js",
    );
    let imported_css1 = digested(
        "styles/file1.css",
        "/path/to/styles/file1.css",
        "/assets/styles/file1.css",
        "/assets/styles/file1-d1g35t.css",
    );
    let imported_css2 = digested(
        "styles/file2.css",
        "/path/to/styles/file2.css",
        "/assets/styles/file2.css",
        "/assets/styles/file2-d1g35t.css",
    );
    let imported_css_in_importmap = digested(
        "styles/css_in_importmap.css",
        "/path/to/styles/css_in_importmap.css",
        "/assets/styles/css_in_importmap.css",
        "/assets/styles/css_in_importmap-d1g35t.css",
    );
    let never_imported_css = digested(
        "styles/never_imported_css.css",
        "/path/to/styles/never_imported_css.css",
        "/assets/styles/never_imported_css.css",
        "/assets/styles/never_imported_css-d1g35t.css",
    );
    let entry = |logical: &str, source: &'static str, public: &'static str, imports| {
        asset(
            logical,
            Asset {
                source_path: Some(source),
                public_path: Some(public),
                java_script_imports: imports,
                ..Asset::default()
            },
        )
    };
    let asset_mapper = mock_asset_mapper(
        vec![
            entry(
                "entry1.js",
                "/path/to/entry1.js",
                "/assets/entry1-d1g35t.js",
                vec![
                    import("/assets/imported_file1.js", &imported_file1, false, true),
                    import("/assets/styles/file1.css", &imported_css1, false, true),
                    import("normal_js_file", &normal_js_file, false, false),
                ],
            ),
            entry(
                "entry2.js",
                "/path/to/entry2.js",
                "/assets/entry2-d1g35t.js",
                vec![
                    import("/assets/imported_file2.js", &imported_file2, false, true),
                    import("css_in_importmap", &imported_css_in_importmap, false, false),
                    import("/assets/styles/file2.css", &imported_css2, false, true),
                ],
            ),
            entry(
                "entry3.js",
                "/path/to/entry3.js",
                "/assets/entry3-d1g35t.js",
                vec![import(
                    "/assets/imported_file3.js",
                    &imported_file3,
                    false,
                    false,
                )],
            ),
            imported_file1,
            imported_file2,
            // $importedFile3,
            normal_js_file,
            imported_css1,
            imported_css2,
            imported_css_in_importmap,
            never_imported_css,
        ],
        &Resolved::default(),
    );
    let manager = generator(asset_mapper, Arc::<CompiledConfig>::default(), config);

    let actual_import_map_data = manager.get_import_map_data(&[b"entry2", b"entry1"], None)?;

    let expected = map(vec![
        // Rendered entry points are preloaded
        ("entry1", row("/assets/entry1-d1g35t.js", "js", true)),
        (
            "/assets/imported_file1.js",
            row("/assets/imported_file1-d1g35t.js", "js", true),
        ),
        // Rendered entry points are preloaded
        ("entry2", row("/assets/entry2-d1g35t.js", "js", true)),
        (
            "/assets/imported_file2.js",
            row("/assets/imported_file2-d1g35t.js", "js", true),
        ),
        // preloaded as it's a non-lazy dependency of an entry
        (
            "normal_js_file",
            row("/assets/normal_js_file-d1g35t.js", "js", true),
        ),
        (
            "/assets/styles/file1.css",
            row("/assets/styles/file1-d1g35t.css", "css", true),
        ),
        (
            "/assets/styles/file2.css",
            row("/assets/styles/file2-d1g35t.css", "css", true),
        ),
        (
            "css_in_importmap",
            row("/assets/styles/css_in_importmap-d1g35t.css", "css", true),
        ),
        // No preload (entry point not "rendered")
        ("entry3", row("/assets/entry3-d1g35t.js", "js", false)),
        (
            "never_imported_css",
            row("/assets/styles/never_imported_css-d1g35t.css", "css", false),
        ),
    ]);
    assert_eq!(loose(&actual_import_map_data), loose(&expected));

    // now check the order
    assert_eq!(
        keys(&actual_import_map_data),
        [
            // entry2 & its dependencies
            "entry2",
            "/assets/imported_file2.js",
            "css_in_importmap", // in the importmap, but brought earlier because it's a dependency of entry2
            "/assets/styles/file2.css",
            // entry1 & its dependencies
            "entry1",
            "/assets/imported_file1.js",
            "/assets/styles/file1.css",
            "normal_js_file",
            // importmap entries never imported
            "entry3",
            "never_imported_css",
        ]
    );
    Ok(())
}

/// A `getRawImportMapDataTests` row.
struct RawCase {
    entries: Vec<ImportMapEntry>,
    assets: Vec<Arc<MappedAsset>>,
    expected: Vec<(&'static str, &'static str, &'static str)>,
}

fn simple_asset() -> Arc<MappedAsset> {
    asset(
        "simple.js",
        Asset {
            source_path: Some("/path/to/simple.js"),
            public_path_without_digest: Some("/assets/simple.js"),
            public_path: Some("/assets/simple-d1g3st.js"),
            ..Asset::default()
        },
    )
}

fn eager_imports_simple_asset() -> Arc<MappedAsset> {
    let simple = simple_asset();
    asset(
        "imports_simple.js",
        Asset {
            source_path: Some("/path/to/imports_simple.js"),
            public_path_without_digest: Some("/assets/imports_simple.js"),
            public_path: Some("/assets/imports_simple-d1g3st.js"),
            java_script_imports: vec![import("/assets/simple.js", &simple, false, true)],
            ..Asset::default()
        },
    )
}

fn app(public_path: &'static str, imports: Vec<JavaScriptImport>) -> Arc<MappedAsset> {
    asset(
        "app.js",
        Asset {
            public_path: Some(public_path),
            java_script_imports: imports,
            ..Asset::default()
        },
    )
}

/// `getRawImportMapDataTests()`.
#[expect(clippy::too_many_lines, reason = "upstream's provider rows")]
fn raw_import_map_data_tests() -> Vec<(&'static str, RawCase)> {
    let js = ImportMapType::Js;
    let simple = simple_asset();
    let eager = eager_imports_simple_asset();
    vec![
        (
            "it returns remote downloaded entry",
            RawCase {
                entries: vec![remote(
                    "@hotwired/stimulus",
                    "1.2.3",
                    "/assets/vendor/stimulus.js",
                )],
                assets: vec![asset(
                    "vendor/@hotwired/stimulus.js",
                    Asset {
                        source_path: Some("/assets/vendor/stimulus.js"),
                        public_path: Some("/assets/vendor/@hotwired/stimulus-d1g35t.js"),
                        ..Asset::default()
                    },
                )],
                expected: vec![(
                    "@hotwired/stimulus",
                    "/assets/vendor/@hotwired/stimulus-d1g35t.js",
                    "js",
                )],
            },
        ),
        (
            "it returns basic local javascript file",
            RawCase {
                entries: vec![local("app", "app.js", js, false)],
                assets: vec![app("/assets/app-d13g35t.js", vec![])],
                expected: vec![("app", "/assets/app-d13g35t.js", "js")],
            },
        ),
        (
            "it returns basic local css file",
            RawCase {
                entries: vec![local(
                    "app.css",
                    "styles/app.css",
                    ImportMapType::Css,
                    false,
                )],
                assets: vec![asset(
                    "styles/app.css",
                    Asset {
                        public_path: Some("/assets/styles/app-d13g35t.css"),
                        ..Asset::default()
                    },
                )],
                expected: vec![("app.css", "/assets/styles/app-d13g35t.css", "css")],
            },
        ),
        (
            "it adds dependency to the importmap",
            RawCase {
                entries: vec![local("app", "app.js", js, false)],
                assets: vec![
                    app(
                        "/assets/app-d1g3st.js",
                        vec![import("/assets/simple.js", &simple, false, true)],
                    ),
                    Arc::clone(&simple),
                ],
                expected: vec![
                    ("app", "/assets/app-d1g3st.js", "js"),
                    ("/assets/simple.js", "/assets/simple-d1g3st.js", "js"),
                ],
            },
        ),
        (
            "it adds dependency to the importmap from a remote asset",
            RawCase {
                entries: vec![remote("bootstrap", "1.2.3", "/assets/vendor/bootstrap.js")],
                assets: vec![
                    asset(
                        "app.js",
                        Asset {
                            source_path: Some("/assets/vendor/bootstrap.js"),
                            public_path: Some("/assets/vendor/bootstrap-d1g3st.js"),
                            java_script_imports: vec![import(
                                "/assets/simple.js",
                                &simple,
                                false,
                                true,
                            )],
                            ..Asset::default()
                        },
                    ),
                    Arc::clone(&simple),
                ],
                expected: vec![
                    ("bootstrap", "/assets/vendor/bootstrap-d1g3st.js", "js"),
                    ("/assets/simple.js", "/assets/simple-d1g3st.js", "js"),
                ],
            },
        ),
        (
            "it processes imports recursively",
            RawCase {
                entries: vec![local("app", "app.js", js, false)],
                assets: vec![
                    app(
                        "/assets/app-d1g3st.js",
                        vec![import("/assets/imports_simple.js", &eager, true, true)],
                    ),
                    Arc::clone(&eager),
                    Arc::clone(&simple),
                ],
                expected: vec![
                    ("app", "/assets/app-d1g3st.js", "js"),
                    (
                        "/assets/imports_simple.js",
                        "/assets/imports_simple-d1g3st.js",
                        "js",
                    ),
                    ("/assets/simple.js", "/assets/simple-d1g3st.js", "js"),
                ],
            },
        ),
        (
            "it process can skip adding one importmap entry but still add a child",
            RawCase {
                entries: vec![
                    local("app", "app.js", js, false),
                    local("imports_simple", "imports_simple.js", js, false),
                ],
                assets: vec![
                    app(
                        "/assets/app-d1g3st.js",
                        vec![
                            JavaScriptImport::new(
                                "imports_simple",
                                eager.logical_path.clone(),
                                eager.logical_path.clone(),
                            )
                            .lazy(true),
                        ],
                    ),
                    Arc::clone(&eager),
                    Arc::clone(&simple),
                ],
                expected: vec![
                    ("app", "/assets/app-d1g3st.js", "js"),
                    ("/assets/simple.js", "/assets/simple-d1g3st.js", "js"),
                    ("imports_simple", "/assets/imports_simple-d1g3st.js", "js"),
                ],
            },
        ),
        (
            "imports with a module name are not added to the importmap",
            RawCase {
                entries: vec![local("app", "app.js", js, false)],
                assets: vec![
                    app(
                        "/assets/app-d1g3st.js",
                        vec![import("simple", &simple, false, false)],
                    ),
                    Arc::clone(&simple),
                ],
                expected: vec![("app", "/assets/app-d1g3st.js", "js")],
            },
        ),
        (
            "it does not process dependencies of CSS files",
            RawCase {
                entries: vec![local("app.css", "app.css", ImportMapType::Css, false)],
                assets: vec![asset(
                    "app.css",
                    Asset {
                        public_path: Some("/assets/app-d1g3st.css"),
                        java_script_imports: vec![import(
                            "/assets/simple.js",
                            &simple,
                            false,
                            false,
                        )],
                        ..Asset::default()
                    },
                )],
                expected: vec![("app.css", "/assets/app-d1g3st.css", "css")],
            },
        ),
        (
            "it handles a relative path file",
            RawCase {
                entries: vec![local("app", "./assets/app.js", js, false)],
                // /fake/root is the mocked root directory
                assets: vec![asset(
                    "app.js",
                    Asset {
                        source_path: Some("/fake/root/assets/app.js"),
                        public_path: Some("/assets/app-d1g3st.js"),
                        ..Asset::default()
                    },
                )],
                expected: vec![("app", "/assets/app-d1g3st.js", "js")],
            },
        ),
        (
            "it handles an absolute path file",
            RawCase {
                entries: vec![local("app", "/some/path/assets/app.js", js, false)],
                assets: vec![asset(
                    "app.js",
                    Asset {
                        source_path: Some("/some/path/assets/app.js"),
                        public_path: Some("/assets/app-d1g3st.js"),
                        ..Asset::default()
                    },
                )],
                expected: vec![("app", "/assets/app-d1g3st.js", "js")],
            },
        ),
    ]
}

#[test]
fn testGetRawImportMapData() -> TestResult {
    let cases = raw_import_map_data_tests();
    assert_eq!(cases.len(), 11);
    for (name, case) in cases {
        let manager = generator(
            mock_asset_mapper(case.assets, &Resolved::default()),
            Arc::<CompiledConfig>::default(),
            mock_import_map(case.entries, true),
        );
        let expected = map(case
            .expected
            .into_iter()
            .map(|(key, path, r#type)| (key, row(path, r#type, false)))
            .collect());

        assert_eq!(
            loose(&manager.get_raw_import_map_data()?),
            loose(&expected),
            "{name}"
        );
    }
    Ok(())
}

/// `assertSame()` on raw data: the order counts.
fn ordered(array: &PhpArray) -> Vec<(String, String)> {
    array
        .iter()
        .map(|(key, value)| (key_text(key), format!("{value:?}")))
        .collect()
}

#[test]
fn testGetRawImportMapDataExpandsBareImportedEntriesOnce() -> TestResult {
    let js = ImportMapType::Js;
    let config = mock_import_map(
        vec![
            local("app", "app.js", js, false),
            local("module-a", "module-a.js", js, false),
            local("module-b", "module-b.js", js, false),
            local("shared", "shared.js", js, false),
        ],
        false,
    );
    let bare =
        |name: &str, logical: &str, source: &str| JavaScriptImport::new(name, logical, source);
    let mapped_assets = vec![
        app(
            "/assets/app-d1g3st.js",
            vec![
                bare("module-a", "module-a.js", "/path/to/module-a.js"),
                bare("module-b", "module-b.js", "/path/to/module-b.js"),
            ],
        ),
        asset(
            "module-a.js",
            Asset {
                public_path: Some("/assets/module-a-d1g3st.js"),
                java_script_imports: vec![bare("shared", "shared.js", "/path/to/shared.js")],
                ..Asset::default()
            },
        ),
        asset(
            "module-b.js",
            Asset {
                public_path: Some("/assets/module-b-d1g3st.js"),
                java_script_imports: vec![bare("shared", "shared.js", "/path/to/shared.js")],
                ..Asset::default()
            },
        ),
        asset(
            "shared.js",
            Asset {
                public_path: Some("/assets/shared-d1g3st.js"),
                ..Asset::default()
            },
        ),
    ];
    let resolved_assets = Resolved::default();
    let manager = generator(
        mock_asset_mapper(mapped_assets, &resolved_assets),
        Arc::<CompiledConfig>::default(),
        config,
    );

    let expected = map(vec![
        ("app", row("/assets/app-d1g3st.js", "js", false)),
        ("module-a", row("/assets/module-a-d1g3st.js", "js", false)),
        ("module-b", row("/assets/module-b-d1g3st.js", "js", false)),
        ("shared", row("/assets/shared-d1g3st.js", "js", false)),
    ]);
    assert_eq!(
        ordered(&manager.get_raw_import_map_data()?),
        ordered(&expected)
    );
    let resolved = resolved_assets
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(b"shared.js".as_slice())
        .copied();
    assert_eq!(resolved, Some(1));
    Ok(())
}

#[test]
fn testGetRawImportMapDataDoesNotExpandInterRootBareImportsTwice() -> TestResult {
    let js = ImportMapType::Js;
    let config = mock_import_map(
        vec![
            local("app", "app.js", js, false),
            local("admin", "admin.js", js, false),
        ],
        false,
    );
    let mapped_assets = vec![
        app(
            "/assets/app-d1g3st.js",
            vec![JavaScriptImport::new(
                "admin",
                "admin.js",
                "/path/to/admin.js",
            )],
        ),
        asset(
            "admin.js",
            Asset {
                public_path: Some("/assets/admin-d1g3st.js"),
                ..Asset::default()
            },
        ),
    ];
    let resolved_assets = Resolved::default();
    let manager = generator(
        mock_asset_mapper(mapped_assets, &resolved_assets),
        Arc::<CompiledConfig>::default(),
        config,
    );

    let expected = map(vec![
        ("app", row("/assets/app-d1g3st.js", "js", false)),
        ("admin", row("/assets/admin-d1g3st.js", "js", false)),
    ]);
    assert_eq!(
        ordered(&manager.get_raw_import_map_data()?),
        ordered(&expected)
    );
    let resolved = resolved_assets
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(b"admin.js".as_slice())
        .copied();
    assert_eq!(resolved, Some(1));
    Ok(())
}

#[test]
fn testGetRawImportDataUsesCacheFile() -> TestResult {
    let mut app_data = PhpArray::new();
    app_data.insert(Key::from_bytes(b"path"), string("app.js"));
    app_data.insert(Key::from_bytes(b"entrypoint"), Value::Bool(true));
    let mut stimulus = PhpArray::new();
    stimulus.insert(
        Key::from_bytes(b"path"),
        string("https://anyurl.com/stimulus"),
    );
    let importmap_data = map(vec![
        ("app", Value::Array(app_data)),
        ("@hotwired/stimulus", Value::Array(stimulus)),
    ]);
    let compiled = Arc::new(CompiledConfig::cached(
        "importmap.json",
        Value::Array(importmap_data.clone()),
    ));
    let manager = generator(
        FnAssetMapper::default(),
        Arc::clone(&compiled) as _,
        FnImportMapConfig::default(),
    );

    assert_eq!(
        loose(&manager.get_raw_import_map_data()?),
        loose(&importmap_data)
    );
    assert_eq!(
        compiled.calls(),
        vec![
            ("configExists", b"importmap.json".to_vec()),
            ("loadConfig", b"importmap.json".to_vec()),
        ]
    );
    Ok(())
}

/// A `getEagerEntrypointImportsTests` row.
type EagerCase = (
    &'static str,
    Arc<MappedAsset>,
    Vec<&'static str>,
    Vec<Arc<MappedAsset>>,
);

/// `getEagerEntrypointImportsTests()`: (name, entry asset, expected,
/// other mapped assets).
#[expect(clippy::too_many_lines, reason = "upstream's provider rows")]
fn eager_entrypoint_imports_tests() -> Vec<EagerCase> {
    let entry = |imports| {
        asset(
            "app.js",
            Asset {
                public_path: Some("/assets/app.js"),
                java_script_imports: imports,
                ..Asset::default()
            },
        )
    };
    let simple_asset = asset(
        "simple.js",
        Asset {
            source_path: Some("/path/to/simple.js"),
            public_path_without_digest: Some("/assets/simple.js"),
            ..Asset::default()
        },
    );
    let imports_simple_asset = asset(
        "imports_simple.js",
        Asset {
            source_path: Some("/path/to/imports_simple.js"),
            public_path_without_digest: Some("/assets/imports_simple.js"),
            java_script_imports: vec![import("/assets/simple.js", &simple_asset, false, false)],
            ..Asset::default()
        },
    );
    let imports_simple_asset2 = asset(
        "imports_simple2.js",
        Asset {
            source_path: Some("/path/to/imports_simple2.js"),
            public_path_without_digest: Some("/assets/imports_simple2.js"),
            java_script_imports: vec![import("/assets/simple.js", &simple_asset, false, false)],
            ..Asset::default()
        },
    );
    vec![
        (
            "an entry with no dependencies",
            entry(vec![]),
            vec![],
            vec![],
        ),
        (
            "an entry with a non-lazy dependency is included",
            entry(vec![import(
                "/assets/simple.js",
                &simple_asset,
                false,
                false,
            )]),
            vec!["/assets/simple.js"], // path is the key in the importmap
            vec![Arc::clone(&simple_asset)],
        ),
        (
            "an entry with a non-lazy dependency with module name is included",
            entry(vec![import("simple", &simple_asset, false, false)]),
            vec!["simple"], // path is the key in the importmap
            vec![Arc::clone(&simple_asset)],
        ),
        (
            "an entry with a lazy dependency is not included",
            entry(vec![import(
                "/assets/simple.js",
                &simple_asset,
                true,
                false,
            )]),
            vec![],
            vec![Arc::clone(&simple_asset)],
        ),
        (
            "an entry follows through dependencies recursively",
            entry(vec![import(
                "/assets/imports_simple.js",
                &imports_simple_asset,
                false,
                false,
            )]),
            vec!["/assets/imports_simple.js", "/assets/simple.js"],
            vec![Arc::clone(&simple_asset), Arc::clone(&imports_simple_asset)],
        ),
        (
            "an entry recursive dependencies are deduplicated",
            entry(vec![
                import(
                    "/assets/imports_simple.js",
                    &imports_simple_asset,
                    false,
                    false,
                ),
                import(
                    "/assets/imports_simple2.js",
                    &imports_simple_asset2,
                    false,
                    false,
                ),
            ]),
            vec![
                "/assets/imports_simple.js",
                "/assets/imports_simple2.js",
                "/assets/simple.js",
            ],
            vec![simple_asset, imports_simple_asset, imports_simple_asset2],
        ),
    ]
}

#[test]
fn testFindEagerEntrypointImports() -> TestResult {
    let cases = eager_entrypoint_imports_tests();
    assert_eq!(cases.len(), 6);
    for (name, entry_asset, expected, mapped_assets) in cases {
        // put the entry asset in the importmap
        let config = mock_import_map(
            vec![ImportMapEntry::create_local(
                "the_entrypoint_name",
                ImportMapType::Js,
                entry_asset.logical_path.clone(),
                true,
            )],
            false,
        );
        let mut assets = vec![entry_asset];
        assets.extend(mapped_assets);
        let manager = generator(
            mock_asset_mapper(assets, &Resolved::default()),
            Arc::<CompiledConfig>::default(),
            config,
        );

        assert_eq!(
            strings(&manager.find_eager_entrypoint_imports(b"the_entrypoint_name")?),
            expected,
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn testFindEagerEntrypointImportsUsesCacheFile() -> TestResult {
    let entrypoint_data = PhpArray::list([string("app"), string("/assets/foo.js")]);
    let compiled = Arc::new(CompiledConfig::cached(
        "entrypoint.foo.json",
        Value::Array(entrypoint_data),
    ));
    let manager = generator(
        FnAssetMapper::default(),
        Arc::clone(&compiled) as _,
        FnImportMapConfig::default(),
    );

    assert_eq!(
        strings(&manager.find_eager_entrypoint_imports(b"foo")?),
        ["app", "/assets/foo.js"]
    );
    assert_eq!(
        compiled.calls(),
        vec![
            ("configExists", b"entrypoint.foo.json".to_vec()),
            ("loadConfig", b"entrypoint.foo.json".to_vec()),
        ]
    );
    Ok(())
}

/// A mapped asset with a source path and a public path.
fn mapped(
    logical_path: &str,
    source_path: &'static str,
    public_path: &'static str,
    java_script_imports: Vec<JavaScriptImport>,
) -> Arc<MappedAsset> {
    asset(
        logical_path,
        Asset {
            source_path: Some(source_path),
            public_path: Some(public_path),
            java_script_imports,
            ..Asset::default()
        },
    )
}

/// `new JavaScriptImport($name, assetLogicalPath: $logicalPath,
/// assetSourcePath: $sourcePath, isLazy: $lazy)`.
fn js_import(name: &str, logical_path: &str, source_path: &str, lazy: bool) -> JavaScriptImport {
    JavaScriptImport::new(name, logical_path, source_path).lazy(lazy)
}

fn local_js(import_name: &str, entrypoint: bool) -> ImportMapEntry {
    local(
        import_name,
        &format!("{import_name}.js"),
        ImportMapType::Js,
        entrypoint,
    )
}

#[test]
fn testGetImportMapDataLimitedToTheReachableEntries() -> TestResult {
    let config = mock_import_map(
        vec![
            local_js("login", true),
            local_js("admin", true),
            local_js("lazy_controller", false),
            local_js("lazy_dependency", false),
            local_js("admin_dependency", false),
            local_js("never_imported", false),
            remote("es-module-shims", "1.8.2", "/path/to/es-module-shims.js"),
        ],
        true,
    );
    let assets = vec![
        mapped(
            "login.js",
            "/path/to/login.js",
            "/assets/login-d1g35t.js",
            // the lazy import must stay resolvable through the import map, its own dependencies included
            vec![js_import(
                "lazy_controller",
                "lazy_controller.js",
                "/path/to/lazy_controller.js",
                true,
            )],
        ),
        mapped(
            "admin.js",
            "/path/to/admin.js",
            "/assets/admin-d1g35t.js",
            vec![js_import(
                "admin_dependency",
                "admin_dependency.js",
                "/path/to/admin_dependency.js",
                false,
            )],
        ),
        mapped(
            "lazy_controller.js",
            "/path/to/lazy_controller.js",
            "/assets/lazy_controller-d1g35t.js",
            vec![js_import(
                "lazy_dependency",
                "lazy_dependency.js",
                "/path/to/lazy_dependency.js",
                false,
            )],
        ),
        mapped(
            "lazy_dependency.js",
            "/path/to/lazy_dependency.js",
            "/assets/lazy_dependency-d1g35t.js",
            Vec::new(),
        ),
        mapped(
            "admin_dependency.js",
            "/path/to/admin_dependency.js",
            "/assets/admin_dependency-d1g35t.js",
            Vec::new(),
        ),
        mapped(
            "never_imported.js",
            "/path/to/never_imported.js",
            "/assets/never_imported-d1g35t.js",
            Vec::new(),
        ),
        mapped(
            "es-module-shims.js",
            "/path/to/es-module-shims.js",
            "/assets/es-module-shims-d1g35t.js",
            Vec::new(),
        ),
    ];
    let manager = generator(
        mock_asset_mapper(assets, &Resolved::default()),
        Arc::<CompiledConfig>::default(),
        config,
    )
    .with_options(Vec::new(), ENTRIES_REACHABLE, None)?;

    let actual = manager.get_import_map_data(&[b"login"], Some(b"es-module-shims"))?;

    let expected = map(vec![
        // the entrypoint and its eager imports are preloaded
        ("login", row("/assets/login-d1g35t.js", "js", true)),
        // the lazy import and its own dependencies stay in the map, unpreloaded
        (
            "lazy_controller",
            row("/assets/lazy_controller-d1g35t.js", "js", false),
        ),
        (
            "lazy_dependency",
            row("/assets/lazy_dependency-d1g35t.js", "js", false),
        ),
        // the polyfill is always kept
        (
            "es-module-shims",
            row("/assets/es-module-shims-d1g35t.js", "js", false),
        ),
        // the other entrypoint, its dependencies and the entries imported by nothing are left out
    ]);
    assert_eq!(loose(&actual), loose(&expected));
    Ok(())
}

#[test]
fn testGetImportMapDataLimitedToTheReachableEntriesUsesTheCompiledMetadata() -> TestResult {
    let compiled = Arc::new(CompiledConfig::cached(
        "entrypoint.reachable.app.json",
        Value::Array(PhpArray::list([string("dependency")])),
    ));
    let config = mock_import_map(
        vec![
            local_js("app", true),
            local_js("dependency", false),
            local_js("never_imported", false),
        ],
        false,
    );
    let assets = vec![
        mapped(
            "app.js",
            "/path/to/app.js",
            "/assets/app-d1g35t.js",
            Vec::new(),
        ),
        mapped(
            "dependency.js",
            "/path/to/dependency.js",
            "/assets/dependency-d1g35t.js",
            Vec::new(),
        ),
        mapped(
            "never_imported.js",
            "/path/to/never_imported.js",
            "/assets/never_imported-d1g35t.js",
            Vec::new(),
        ),
    ];
    let manager = generator(
        mock_asset_mapper(assets, &Resolved::default()),
        Arc::clone(&compiled) as _,
        config,
    )
    .with_options(Vec::new(), ENTRIES_REACHABLE, None)?;

    assert_eq!(
        loose(&manager.get_import_map_data(&[b"app"], None)?),
        loose(&map(vec![
            ("app", row("/assets/app-d1g35t.js", "js", true)),
            (
                "dependency",
                row("/assets/dependency-d1g35t.js", "js", false)
            ),
        ]))
    );
    let loaded: Vec<String> = compiled
        .calls()
        .iter()
        .filter(|(method, _)| *method == "loadConfig")
        .map(|(_, file)| s(file))
        .collect();
    assert_eq!(vec!["entrypoint.reachable.app.json"], loaded);
    Ok(())
}

/// `assertSame($expected, $manager->getImportMapData($entrypoints,
/// $polyfill))`.
fn assert_data(
    manager: &ImportMapGenerator,
    entrypoint: &str,
    polyfill: Option<&str>,
    expected: &[(&str, &str, bool)],
) -> TestResult {
    let expected = map(expected
        .iter()
        .map(|(name, path, preload)| (*name, row(path, "js", *preload)))
        .collect());
    let actual =
        manager.get_import_map_data(&[entrypoint.as_bytes()], polyfill.map(str::as_bytes))?;
    assert_eq!(ordered(&expected), ordered(&actual));
    Ok(())
}

#[test]
fn testGetImportMapDataFollowsTheChangesOfTheCompiledFiles() -> TestResult {
    const APP: &str = "/assets/app-d1g35t.js";
    let import_map = |dependency: &str| {
        Value::Array(map(vec![
            ("app", row(APP, "js", false)),
            ("dependency", row(dependency, "js", false)),
        ]))
    };
    let old = "/assets/dependency-d1g35t.js";
    let new = "/assets/dependency-n3wh4sh.js";
    let compiled = Arc::new(CompiledConfig::cached("importmap.json", import_map(old)));
    compiled.set(
        "entrypoint.app.json",
        Value::Array(PhpArray::list([string("dependency")])),
    );
    compiled.set("entrypoint.other.json", Value::Array(PhpArray::new()));
    let manager = generator(
        FnAssetMapper::default(),
        Arc::clone(&compiled) as _,
        FnImportMapConfig::default(),
    );

    let both = [("app", APP, true), ("dependency", old, true)];
    assert_data(&manager, "app", None, &both)?;
    assert_data(&manager, "app", None, &both)?;

    compiled.set("entrypoint.app.json", Value::Array(PhpArray::new()));
    assert_data(
        &manager,
        "app",
        None,
        &[("app", APP, true), ("dependency", old, false)],
    )?;

    compiled.set("importmap.json", import_map(new));
    assert_data(
        &manager,
        "app",
        None,
        &[("app", APP, true), ("dependency", new, false)],
    )?;
    assert_data(
        &manager,
        "other",
        None,
        &[("app", APP, false), ("dependency", new, false)],
    )
}

#[test]
fn testGetImportMapDataFollowsTheChangesOfTheReachableEntries() -> TestResult {
    const APP: &str = "/assets/app-d1g35t.js";
    const LAZY: &str = "/assets/lazy-d1g35t.js";
    let compiled = Arc::new(CompiledConfig::cached(
        "importmap.json",
        Value::Array(map(vec![
            ("app", row(APP, "js", false)),
            ("lazy", row(LAZY, "js", false)),
        ])),
    ));
    compiled.set("entrypoint.app.json", Value::Array(PhpArray::new()));
    compiled.set(
        "entrypoint.reachable.app.json",
        Value::Array(PhpArray::list([string("lazy")])),
    );
    let manager = generator(
        FnAssetMapper::default(),
        Arc::clone(&compiled) as _,
        FnImportMapConfig::default(),
    )
    .with_options(Vec::new(), ENTRIES_REACHABLE, None)?;

    let both = [("app", APP, true), ("lazy", LAZY, false)];
    assert_data(&manager, "app", None, &both)?;

    compiled.set(
        "entrypoint.reachable.app.json",
        Value::Array(PhpArray::new()),
    );
    assert_data(&manager, "app", None, &[("app", APP, true)])?;
    assert_data(&manager, "app", Some("lazy"), &both)
}

/// The `LogicException` of `createImportMapGenerator($algorithms,
/// $entries)`.
fn options_error(algorithms: &[&str], entries: &str) -> String {
    let error = generator(
        FnAssetMapper::default(),
        Arc::<CompiledConfig>::default(),
        FnImportMapConfig::default(),
    )
    .with_options(
        algorithms.iter().map(|a| (*a).to_owned()).collect(),
        entries,
        None,
    )
    .err()
    .unwrap_or_else(|| panic!("the options are accepted"));
    assert_eq!(Class::Logic, error.class());
    error.message_lossy()
}

#[test]
fn testInvalidEntries() {
    let message = options_error(&[], "everything");
    assert!(
        message.contains("Unsupported import map entries \"everything\"."),
        "{message}"
    );
}

#[test]
fn testUnsupportedIntegrityAlgorithmThrows() {
    assert_eq!(
        "Unsupported integrity hash algorithm \"sha1\". Supported ones are \"sha256\", \"sha384\", \"sha512\".",
        options_error(&["sha1"], ENTRIES_ALL)
    );
}

#[rstest]
#[case(
    true,
    "The \"missing-package\" vendor asset is missing. Try running the \"symfony console importmap:install\" command."
)]
#[case(false, " bin/console importmap:install\" command.")]
fn testMissingRemoteAssetSuggestsCurrentLauncher(
    #[case] symfony_cli: bool,
    #[case] expected: &str,
) {
    set_launcher(symfony_cli);
    let config = mock_import_map(
        vec![remote("missing-package", "1.0.0", "/not/there/missing.js")],
        true,
    );
    let manager = generator(
        FnAssetMapper::default(),
        Arc::<CompiledConfig>::default(),
        config,
    );

    let error = manager
        .get_raw_import_map_data()
        .expect_err("the asset is missing");
    assert_eq!(Class::Logic, error.class());
    let message = error.message_lossy();
    assert!(message.contains(expected), "{message}");
}

/// A generator with the entry `app` whose asset is `app.js` with this
/// public path, and a real reader of the compiled files.
fn app_generator(
    compiled: CompiledAssetMapperConfigReader,
    public_path: &'static str,
    entrypoint: bool,
) -> ImportMapGenerator {
    let assets = vec![mapped("app.js", "/path/to/app.js", public_path, Vec::new())];
    generator(
        mock_asset_mapper(assets, &Resolved::default()),
        Arc::new(compiled),
        mock_import_map(vec![local_js("app", entrypoint)], true),
    )
}

/// The raw importmap data when the compiled `importmap.json` has another
/// path than the live configuration.
fn raw_data_with_compiled_file(debug: bool) -> TestResult<PhpArray> {
    let root = ScratchDir::new("generator-compiled");
    let compiled = CompiledAssetMapperConfigReader::new(root.0.clone()).with_debug(debug);
    compiled.save_config(
        b"importmap.json",
        &Value::Array(map(vec![(
            "app",
            row("/assets/app-compiled.js", "js", false),
        )])),
    )?;

    Ok(app_generator(compiled, "/assets/app-live.js", false).get_raw_import_map_data()?)
}

#[test]
fn testGetRawImportMapDataUsesCompiledFileWhenNotDebug() -> TestResult {
    // the live configuration resolves to a different path; the compiled file must win
    assert_eq!(
        ordered(&map(vec![(
            "app",
            row("/assets/app-compiled.js", "js", false)
        )])),
        ordered(&raw_data_with_compiled_file(false)?)
    );
    Ok(())
}

#[test]
fn testGetRawImportMapDataIgnoresCompiledFileInDebug() -> TestResult {
    // debug ignores the compiled importmap.json and recomputes from source
    assert_eq!(
        ordered(&map(vec![("app", row("/assets/app-live.js", "js", false))])),
        ordered(&raw_data_with_compiled_file(true)?)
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

#[rstest]
#[case(false)]
#[case(true)]
fn testGetImportMapDataWarnsWhenTheImportMapIsNotCompiled(#[case] compiled: bool) -> TestResult {
    let root = ScratchDir::new("generator-warns");
    let reader = CompiledAssetMapperConfigReader::new(root.0.clone()).with_debug(false);
    if compiled {
        reader.save_config(
            b"importmap.json",
            &Value::Array(map(vec![(
                "app",
                row("/assets/app-d1g35t.js", "js", false),
            )])),
        )?;
        reader.save_config(b"entrypoint.app.json", &Value::Array(PhpArray::new()))?;
    }

    let logger = Arc::new(Warnings::default());
    let manager = app_generator(reader, "/assets/app-d1g35t.js", true).with_options(
        Vec::new(),
        ENTRIES_ALL,
        Some(Arc::clone(&logger) as _),
    )?;

    assert_data(
        &manager,
        "app",
        None,
        &[("app", "/assets/app-d1g35t.js", true)],
    )?;
    let expected = if compiled {
        Vec::new()
    } else {
        vec![(
            "The import map is computed on each request because \"{file}\" was not found. Run \"asset-map:compile\" when deploying, and deploy the files it generates with the application.".to_owned(),
            psr_log::context([("file", "importmap.json")]),
        )]
    };
    let warnings = logger.0.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(format!("{expected:?}"), format!("{:?}", *warnings));
    drop(warnings);
    Ok(())
}

/// The `app` row of `getRawImportMapData()` for these algorithms; the
/// asset is `Fixtures/dir1/file2.js`, or has this content.
fn raw_app_row(
    algorithms: &[&str],
    content: Option<&'static str>,
) -> Result<Vec<(String, String)>, Box<dyn std::error::Error + Send + Sync>> {
    let app = Arc::new(MappedAsset::with(
        "app.js",
        MappedAssetArgs {
            source_path: Some(fixture("/dir1/file2.js")),
            public_path: Some(b"/assets/app-d13g35t.js".to_vec()),
            content: content.map(|c| c.as_bytes().to_vec()),
            ..MappedAssetArgs::default()
        },
    ));
    let manager = generator(
        mock_asset_mapper(vec![app], &Resolved::default()),
        Arc::<CompiledConfig>::default(),
        mock_import_map(vec![local_js("app", false)], false),
    )
    .with_options(
        algorithms.iter().map(|a| (*a).to_owned()).collect(),
        ENTRIES_ALL,
        None,
    )?;

    let data = manager.get_raw_import_map_data()?;
    assert_eq!(vec!["app"], keys(&data));
    let Some(Value::Array(app)) = data.get(&Key::from_bytes(b"app")) else {
        return Err("no app entry".into());
    };
    Ok(keys(app).into_iter().zip(strings(app)).collect())
}

fn pairs(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    rows.iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

/// `hash_file('sha256', self::FIXTURE_JS)` and with `sha384`, in base 64,
/// from the `openssl` command.
const FIXTURE_SHA256: &str = "sha256-b8bze+0OP5qLVVEG0aUh25UkvNjZXLeugH9Jg7MvSz8=";
const FIXTURE_SHA384: &str =
    "sha384-2cpbxkWC8I4PKAhlQ+LaFmVek6qd8w35xUZ+QRGMzcSvX9SP2EgjLvKSawSmS9J7";

#[test]
fn testGetRawImportMapDataOmitsIntegrityByDefault() -> TestResult {
    assert_eq!(
        pairs(&[("path", "/assets/app-d13g35t.js"), ("type", "js")]),
        raw_app_row(&[], None)?
    );
    Ok(())
}

#[test]
fn testGetRawImportMapDataIncludesAssetIntegrity() -> TestResult {
    assert_eq!(
        pairs(&[
            ("path", "/assets/app-d13g35t.js"),
            ("type", "js"),
            ("integrity", FIXTURE_SHA384),
        ]),
        raw_app_row(&["sha384"], None)?
    );
    Ok(())
}

#[test]
fn testGetRawImportMapDataIncludesEveryConfiguredAlgorithm() -> TestResult {
    assert_eq!(
        Some((
            "integrity".to_owned(),
            format!("{FIXTURE_SHA256} {FIXTURE_SHA384}")
        )),
        raw_app_row(&["sha256", "sha384"], None)?.pop()
    );
    Ok(())
}

#[test]
fn testGetRawImportMapDataHashesTheCompiledContent() -> TestResult {
    assert_eq!(
        Some((
            "integrity".to_owned(),
            "sha384-vZZZzf7OBhuE+NEeP+QMK9+zzq5dvNDdEAEAUoe/kzfRSnd7ZvP2QZZZkeOAAQNw".to_owned()
        )),
        raw_app_row(&["sha384"], Some("compiled();"))?.pop()
    );
    Ok(())
}

#[test]
fn testFindReachableEntrypointImports() -> TestResult {
    let asset_of =
        |name: &str, source: &'static str, public: &'static str, imports: Vec<JavaScriptImport>| {
            asset(
                name,
                Asset {
                    source_path: Some(source),
                    public_path_without_digest: Some(public),
                    java_script_imports: imports,
                    ..Asset::default()
                },
            )
        };
    let deep = |lazy| js_import("/assets/deep.js", "deep.js", "/path/to/deep.js", lazy);
    let assets = vec![
        mapped(
            "app.js",
            "/path/to/app.js",
            "/assets/app.js",
            vec![
                js_import("/assets/eager.js", "eager.js", "/path/to/eager.js", false),
                js_import("/assets/lazy.js", "lazy.js", "/path/to/lazy.js", true),
            ],
        ),
        asset_of(
            "eager.js",
            "/path/to/eager.js",
            "/assets/eager.js",
            vec![deep(true)],
        ),
        asset_of(
            "lazy.js",
            "/path/to/lazy.js",
            "/assets/lazy.js",
            vec![deep(false)],
        ),
        asset_of("deep.js", "/path/to/deep.js", "/assets/deep.js", Vec::new()),
    ];
    let config = mock_import_map(
        vec![local(
            "the_entrypoint_name",
            "app.js",
            ImportMapType::Js,
            true,
        )],
        false,
    );
    let manager = generator(
        mock_asset_mapper(assets, &Resolved::default()),
        Arc::<CompiledConfig>::default(),
        config,
    );

    assert_eq!(
        vec!["/assets/eager.js"],
        strings(&manager.find_eager_entrypoint_imports(b"the_entrypoint_name")?)
    );
    assert_eq!(
        vec!["/assets/eager.js", "/assets/lazy.js", "/assets/deep.js"],
        strings(&manager.find_reachable_entrypoint_imports(b"the_entrypoint_name")?)
    );
    Ok(())
}

#[test]
fn testGetRawImportMapDataResolvesEachEntryOnce() -> TestResult {
    let config = mock_import_map(
        vec![local_js("app", false), local_js("admin", false)],
        false,
    );
    let assets = vec![
        app("/assets/app-d1g3st.js", Vec::new()),
        asset(
            "admin.js",
            Asset {
                public_path: Some("/assets/admin-d1g3st.js"),
                ..Asset::default()
            },
        ),
    ];
    let resolved_assets = Resolved::default();
    let manager = generator(
        mock_asset_mapper(assets, &resolved_assets),
        Arc::<CompiledConfig>::default(),
        config,
    );

    assert_eq!(
        ordered(&map(vec![
            ("app", row("/assets/app-d1g3st.js", "js", false)),
            ("admin", row("/assets/admin-d1g3st.js", "js", false)),
        ])),
        ordered(&manager.get_raw_import_map_data()?)
    );
    let resolved = resolved_assets
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(
        HashMap::from([(b"app.js".to_vec(), 1), (b"admin.js".to_vec(), 1)]),
        resolved
    );
    Ok(())
}
