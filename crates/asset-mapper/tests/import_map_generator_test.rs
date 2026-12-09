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

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_asset_mapper::import_map::{
    ImportMapEntries, ImportMapEntry, ImportMapGenerator, ImportMapType, JavaScriptImport,
};
use symfony_asset_mapper::{CompiledAssetMapperConfig, MappedAsset, MappedAssetArgs};
use symfony_filesystem::Path;

use crate::common::{FnAssetMapper, FnImportMapConfig, TestResult, s};

/// `createStub(CompiledAssetMapperConfigReader::class)`, or a mock whose
/// `configExists($filename)` is true and `loadConfig()` answers `data`;
/// it counts the calls (`expects($this->once())`).
#[derive(Default)]
struct CompiledConfig {
    cached: Option<(Vec<u8>, Value)>,
    calls: Mutex<Vec<(&'static str, Vec<u8>)>>,
}

impl CompiledConfig {
    fn cached(filename: &str, data: Value) -> Self {
        Self {
            cached: Some((filename.as_bytes().to_vec(), data)),
            calls: Mutex::default(),
        }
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
        self.cached
            .as_ref()
            .is_some_and(|(cached, _)| cached == filename)
    }

    fn load_config(&self, filename: &[u8]) -> symfony_asset_mapper::Result<Value> {
        self.record("loadConfig", filename);
        Ok(self
            .cached
            .as_ref()
            .map_or_else(Value::default, |(_, data)| data.clone()))
    }

    fn save_config(
        &self,
        _filename: &[u8],
        _data: &Value,
    ) -> symfony_asset_mapper::Result<Vec<u8>> {
        Ok(Vec::new())
    }

    fn remove_config(&self, _filename: &[u8]) -> symfony_asset_mapper::Result<()> {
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
    compiled: Arc<CompiledConfig>,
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
    let manager = generator(FnAssetMapper::default(), Arc::default(), config);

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
    let manager = generator(asset_mapper, Arc::default(), config);

    let actual_import_map_data = manager.get_import_map_data(&[b"entry2", b"entry1"])?;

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
            Arc::default(),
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
        Arc::default(),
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
    assert_eq!(resolved, Some(2));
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
        Arc::default(),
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
    assert_eq!(resolved, Some(2));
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
        Arc::clone(&compiled),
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
            Arc::default(),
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
        Arc::clone(&compiled),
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
