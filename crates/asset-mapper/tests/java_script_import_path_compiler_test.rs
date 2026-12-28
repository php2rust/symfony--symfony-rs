//! Port of Compiler/JavaScriptImportPathCompilerTest.php.
//!
//! The provider rows are recorded (tests/data/providers.json).
//! `expectExceptionMessage()` is a substring check, as in PHPUnit.
//!
//! Upstream: symfony/asset-mapper Tests/Compiler/JavaScriptImportPathCompilerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_asset_mapper::compiler::{
    AssetCompilerInterface, JavaScriptImportPathCompiler, MissingImportMode,
};
use php2rs_rustfony_asset_mapper::import_map::{ImportMapEntry, ImportMapType};
use php2rs_rustfony_asset_mapper::{Class, Error, MappedAsset, MappedAssetArgs};

use crate::common::{FnAssetMapper, FnImportMapConfig, TestResult, bytes, opt_bytes, provider, s};

/// `new MappedAsset($logicalPath, $sourcePath, publicPathWithoutDigest:
/// $publicPathWithoutDigest)`.
fn asset(
    logical_path: &str,
    source_path: &str,
    public_path_without_digest: Option<&str>,
) -> MappedAsset {
    MappedAsset::with(
        logical_path,
        MappedAssetArgs {
            source_path: Some(source_path.as_bytes().to_vec()),
            public_path_without_digest: public_path_without_digest.map(|p| p.as_bytes().to_vec()),
            ..MappedAssetArgs::default()
        },
    )
}

/// An imported asset: source `/can/be/anything.js`, as the stubs'
/// `?MappedAsset` answer.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the stub callbacks answer an Option"
)]
fn imported(logical_path: &str, public_path_without_digest: &str) -> Option<Arc<MappedAsset>> {
    Some(Arc::new(asset(
        logical_path,
        "/can/be/anything.js",
        Some(public_path_without_digest),
    )))
}

fn remote(import_name: &str, r#type: ImportMapType, path: &str, specifier: &str) -> ImportMapEntry {
    ImportMapEntry::create_remote(import_name, r#type, path, "1.2.3", specifier, false)
}

fn compiler(config: FnImportMapConfig) -> JavaScriptImportPathCompiler {
    JavaScriptImportPathCompiler::new(Arc::new(config), MissingImportMode::default(), None)
}

fn strict_compiler(config: FnImportMapConfig) -> JavaScriptImportPathCompiler {
    JavaScriptImportPathCompiler::new(Arc::new(config), MissingImportMode::Strict, None)
}

/// The provider's `[importName => ['lazy', 'asset', 'add']]`, sorted
/// (`assertEquals()` ignores the key order).
fn expected_imports(v: &Value) -> Vec<(String, bool, String, bool)> {
    let Value::Array(imports) = v else {
        panic!("not an array: {v:?}");
    };
    let mut rows: Vec<(String, bool, String, bool)> = imports
        .iter()
        .map(|(name, row)| {
            let Value::Array(row) = row else {
                panic!("not an array: {row:?}");
            };
            let field = |k: &str| {
                row.get(&php2rs_compatibility_tools::value::Key::from(k))
                    .cloned()
                    .unwrap_or(Value::Null)
            };
            (
                s(&name.bytes()),
                matches!(field("lazy"), Value::Bool(true)),
                s(&bytes(&field("asset"))),
                matches!(field("add"), Value::Bool(true)),
            )
        })
        .collect();
    rows.sort();
    rows
}

#[test]
fn testCompileFindsCorrectImports() -> TestResult {
    let config = FnImportMapConfig::default()
        .on_find_root(|import_name| match import_name {
            b"module_in_importmap_local_asset" => Some(ImportMapEntry::create_local(
                "module_in_importmap_local_asset",
                ImportMapType::Js,
                "module_in_importmap_local_asset.js",
                false,
            )),
            b"module_in_importmap_remote" => Some(remote(
                "module_in_importmap_remote",
                ImportMapType::Js,
                "./vendor/module_in_importmap_remote.js",
                "could_be_anything",
            )),
            b"@popperjs/core" => Some(remote(
                "@popperjs/core",
                ImportMapType::Js,
                "/project/assets/vendor/@popperjs/core.js",
                "could_be_anything",
            )),
            _ => None,
        })
        .on_convert_path(|path| match path {
            b"./vendor/module_in_importmap_remote.js" => {
                Ok(b"/project/assets/vendor/module_in_importmap_remote.js".to_vec())
            }
            b"/project/assets/vendor/@popperjs/core.js" => Ok(path.to_vec()),
            _ => Err(Error::new(
                Class::PhpRuntime,
                format!("Unexpected path \"{}\"", s(path)),
            )),
        });
    let compiler = compiler(config);

    let asset_mapper = FnAssetMapper::default()
        .on_get_asset(|path| {
            Ok(match path {
                b"module_in_importmap_local_asset.js" => imported(
                    "module_in_importmap_local_asset.js",
                    "/assets/module_in_importmap_local_asset.js",
                ),
                _ => None,
            })
        })
        .on_source_path(|path| {
            Ok(match path {
                b"/project/assets/foo.js" => imported("foo.js", "/assets/foo.js"),
                b"/project/assets/bootstrap.js" => imported("bootstrap.js", "/assets/bootstrap.js"),
                b"/project/assets/other.js" => imported("other.js", "/assets/other.js"),
                b"/project/assets/subdir/foo.js" => {
                    imported("subdir/foo.js", "/assets/subdir/foo.js")
                }
                b"/project/assets/styles/app.css" => {
                    imported("styles/app.css", "/assets/styles/app.css")
                }
                b"/project/assets/styles/app.scss" => {
                    imported("styles/app.scss", "/assets/styles/app.scss")
                }
                b"/project/assets/styles.css" => imported("styles.css", "/assets/styles.css"),
                b"/project/assets/vendor/module_in_importmap_remote.js" => imported(
                    "module_in_importmap_remote.js",
                    "/assets/module_in_importmap_remote.js",
                ),
                b"/project/assets/vendor/@popperjs/core.js" => imported(
                    "assets/vendor/@popperjs/core.js",
                    "/assets/@popperjs/core.js",
                ),
                _ => None,
            })
        });

    for (name, args) in provider(
        "JavaScriptImportPathCompilerTest",
        "testCompileFindsCorrectImports",
    ) {
        let input = bytes(&args[0]);
        let asset = asset("app.js", "/project/assets/app.js", Some("/assets/app.js"));

        // compile - and check that content doesn't change
        let output = compiler.compile(&input, &asset, &asset_mapper)?;
        assert_eq!(s(&output), s(&input), "{name}");
        let mut actual_imports: Vec<(String, bool, String, bool)> = Vec::new();
        for import in asset.java_script_imports() {
            let row = (
                s(&import.import_name),
                import.is_lazy,
                s(&import.asset_logical_path),
                import.add_implicitly_to_import_map,
            );
            // $actualImports[$import->importName] = ...: the last one wins
            actual_imports.retain(|r| r.0 != row.0);
            actual_imports.push(row);
        }
        actual_imports.sort();

        assert_eq!(actual_imports, expected_imports(&args[1]), "{name}");
    }
    Ok(())
}

#[test]
fn testCompileFindsRelativePathsViaSourcePath() -> TestResult {
    let input_asset = asset("app.js", "/project/assets/app.js", Some("/assets/app.js"));

    let asset_mapper = FnAssetMapper::default().on_source_path(|path| match path {
        b"/project/assets/other.js" => Ok(imported("other.js", "/assets/other.js")),
        b"/project/assets/subdir/foo.js" => Ok(imported("subdir/foo.js", "/assets/subdir/foo.js")),
        b"/project/root_asset.js" => Ok(imported("root_asset.js", "/assets/root_asset.js")),
        _ => Err(Error::new(
            Class::PhpRuntime,
            format!("Unexpected source path \"{}\"", s(path)),
        )),
    });

    let input = b"import './other.js';\nimport './subdir/foo.js';\nimport '../root_asset.js';";

    let compiler = compiler(FnImportMapConfig::default());
    compiler.compile(input, &input_asset, &asset_mapper)?;
    let imports = input_asset.java_script_imports();
    assert_eq!(imports.len(), 3);
    assert_eq!(imports[0].asset_logical_path, b"other.js");
    assert_eq!(imports[1].asset_logical_path, b"subdir/foo.js");
    assert_eq!(imports[2].asset_logical_path, b"root_asset.js");
    Ok(())
}

#[test]
fn testImportPathsCanUpdateForDifferentPublicPath() -> TestResult {
    for (name, args) in provider(
        "JavaScriptImportPathCompilerTest",
        "testImportPathsCanUpdateForDifferentPublicPath",
    ) {
        let (input, input_asset_public_path, imported_public_path, expected_output) = (
            bytes(&args[0]),
            s(&bytes(&args[1])),
            s(&bytes(&args[2])),
            bytes(&args[3]),
        );
        let asset = asset(
            "app.js",
            "/path/to/assets/app.js",
            Some(&input_asset_public_path),
        );

        let imported_asset = imported("anything", &imported_public_path);
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let asset_mapper = FnAssetMapper::default().on_source_path(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
            Ok(imported_asset.clone())
        });

        let compiler = compiler(FnImportMapConfig::default());
        let output = compiler.compile(&input, &asset, &asset_mapper)?;
        assert_eq!(s(&output), s(&expected_output), "{name}");
        assert_eq!(calls.load(Ordering::SeqCst), 1, "{name}: expects(once())");
    }
    Ok(())
}

#[test]
fn testCompileHandlesCircularRelativeAssets() -> TestResult {
    let app_asset = asset("app.js", "/project/assets/app.js", Some("/assets/app.js"));
    let other_asset = Arc::new(asset(
        "other.js",
        "/project/assets/other.js",
        Some("/assets/other.js"),
    ));

    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    let thrown = Arc::clone(&other_asset);
    let asset_mapper = FnAssetMapper::default().on_source_path(move |path| {
        log.lock().map(|mut l| l.push(path.to_vec())).ok();
        Err(Error::circular(Arc::clone(&thrown), ""))
    });

    let compiler = compiler(FnImportMapConfig::default());
    let input = br#"import "./other.js";"#;
    compiler.compile(input, &app_asset, &asset_mapper)?;
    let imports = app_asset.java_script_imports();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].asset_logical_path, other_asset.logical_path);
    assert_eq!(
        seen.lock().map_or_else(|_| Vec::new(), |l| l.clone()),
        [b"/project/assets/other.js".to_vec()]
    );
    Ok(())
}

#[test]
fn testCompileHandlesCircularBareImportAssets() -> TestResult {
    let bootstrap_asset = asset(
        "bootstrap",
        "anythingbootstrap",
        Some("/assets/bootstrap.js"),
    );
    let popper_asset = Arc::new(asset(
        "@popperjs/core",
        "/path/to/vendor/@popperjs/core.js",
        Some("/assets/popper.js"),
    ));

    let finds = Arc::new(AtomicUsize::new(0));
    let find_count = Arc::clone(&finds);
    let config = FnImportMapConfig::default()
        .on_find_root(move |name| {
            find_count.fetch_add(1, Ordering::SeqCst);
            assert_eq!(name, b"@popperjs/core");
            Some(remote(
                "@popperjs/core",
                ImportMapType::Js,
                "./vendor/@popperjs/core.js",
                "could_be_anything",
            ))
        })
        .on_convert_path(|path| {
            Ok(match path {
                b"./vendor/@popperjs/core.js" => b"/path/to/vendor/@popperjs/core.js".to_vec(),
                _ => Vec::new(),
            })
        });

    let thrown = Arc::clone(&popper_asset);
    let asset_mapper = FnAssetMapper::default().on_source_path(move |path| {
        assert_eq!(path, b"/path/to/vendor/@popperjs/core.js");
        Err(Error::circular(Arc::clone(&thrown), ""))
    });

    let compiler = compiler(config);
    let input = br#"import "@popperjs/core";"#;
    compiler.compile(input, &bootstrap_asset, &asset_mapper)?;
    let imports = bootstrap_asset.java_script_imports();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].asset_logical_path, popper_asset.logical_path);
    assert_eq!(finds.load(Ordering::SeqCst), 1);
    Ok(())
}

#[test]
fn testCompileIgnoresSelfReferencingBareImportAssets() -> TestResult {
    let bootstrap_asset = Arc::new(asset("foo.js", "foo.js", Some("foo.js")));

    let config = FnImportMapConfig::default()
        .on_find_root(|name| {
            assert_eq!(name, b"foobar");
            Some(remote("foobar", ImportMapType::Js, "foo.js", "foobar"))
        })
        .on_convert_path(|path| {
            Ok(if path == b"foo.js" {
                b"foo.js".to_vec()
            } else {
                Vec::new()
            })
        });

    let returned = Arc::clone(&bootstrap_asset);
    let asset_mapper = FnAssetMapper::default().on_source_path(move |path| {
        assert_eq!(path, b"foo.js");
        Ok(Some(Arc::clone(&returned)))
    });

    let compiler = compiler(config);
    let input = br#"import { foo } from "foobar";"#;
    compiler.compile(input, &bootstrap_asset, &asset_mapper)?;
    assert_eq!(bootstrap_asset.dependencies().len(), 0);
    assert_eq!(bootstrap_asset.file_dependencies().len(), 0);
    assert_eq!(bootstrap_asset.java_script_imports().len(), 0);
    Ok(())
}

#[test]
fn testCompileDoesNotWarnOnBareCssImportPresentInImportmap() -> TestResult {
    let app_asset = MappedAsset::with(
        "app.js",
        MappedAssetArgs {
            source_path: Some(b"/path/to/app.js".to_vec()),
            ..MappedAssetArgs::default()
        },
    );
    let css_asset = Arc::new(asset(
        "some-package/styles.css",
        "/path/to/vendor/some-package/styles.css",
        Some("/assets/some-package/styles.css"),
    ));

    let config = FnImportMapConfig::default()
        .on_find_root(|name| {
            assert_eq!(name, b"some-package/styles.css");
            Some(remote(
                "some-package/styles.css",
                ImportMapType::Css,
                "./vendor/some-package/styles.css",
                "could_be_anything",
            ))
        })
        .on_convert_path(|path| {
            Ok(match path {
                b"./vendor/some-package/styles.css" => {
                    b"/path/to/vendor/some-package/styles.css".to_vec()
                }
                _ => Vec::new(),
            })
        });

    let returned = Arc::clone(&css_asset);
    let asset_mapper = FnAssetMapper::default().on_source_path(move |path| {
        assert_eq!(path, b"/path/to/vendor/some-package/styles.css");
        Ok(Some(Arc::clone(&returned)))
    });

    let compiler = strict_compiler(config);
    let input = b"import 'some-package/styles.css';";
    assert_eq!(
        s(&compiler.compile(input, &app_asset, &asset_mapper)?),
        s(input)
    );
    assert_eq!(app_asset.java_script_imports().len(), 1);
    Ok(())
}

#[test]
fn testMissingImportMode() -> TestResult {
    let asset_mapper = FnAssetMapper::default().on_source_path(|source_path| {
        Ok(match source_path {
            b"/path/to/other.js" => imported("other.js", "/assets/other.js"),
            _ => None,
        })
    });
    for (name, args) in provider("JavaScriptImportPathCompilerTest", "testMissingImportMode") {
        let (source_logical_name, input, expected_exception_message) =
            (bytes(&args[0]), bytes(&args[1]), opt_bytes(&args[2]));

        let asset = MappedAsset::with(
            source_logical_name,
            MappedAssetArgs {
                source_path: Some(b"/path/to/app.js".to_vec()),
                ..MappedAssetArgs::default()
            },
        );

        let compiler = strict_compiler(FnImportMapConfig::default());
        let result = compiler.compile(&input, &asset, &asset_mapper);
        match expected_exception_message {
            Some(message) => {
                let e = result
                    .err()
                    .unwrap_or_else(|| panic!("{name}: no exception"));
                assert_eq!(e.class(), Class::Runtime, "{name}");
                assert!(
                    e.message_lossy().contains(&s(&message)),
                    "{name}: {}",
                    e.message_lossy()
                );
            }
            None => assert_eq!(s(&result?), s(&input), "{name}"),
        }
    }
    Ok(())
}

#[test]
fn testErrorMessageAvoidsCircularException() -> TestResult {
    let asset_mapper = FnAssetMapper::default().on_get_asset(|logical_path| {
        if logical_path == b"htmx.js" {
            return Err(Error::circular(Arc::new(MappedAsset::new("htmx.js")), ""));
        }
        Ok(None)
    });

    let asset = MappedAsset::with(
        "htmx.js",
        MappedAssetArgs {
            source_path: Some(b"/path/to/app.js".to_vec()),
            ..MappedAssetArgs::default()
        },
    );
    let compiler = compiler(FnImportMapConfig::default());
    let content = br#"//** @type {import("./htmx").HtmxApi} */"#;
    let output = compiler.compile(content, &asset, &asset_mapper)?;
    // To form a good exception message, the compiler will check for the
    // htmx.js asset, which will throw a CircularAssetsException. This
    // should not be caught.
    assert_eq!(s(&output), s(content));
    Ok(())
}

#[test]
fn testImportPathsCanUpdateForSeveralImports() -> TestResult {
    let asset = asset(
        "app.js",
        "/path/to/assets/app.js",
        Some("/assets/js/app.js"),
    );
    let asset_mapper = FnAssetMapper::default().on_source_path(|path| {
        Ok(match path {
            b"/path/to/assets/other.js" => imported("other.js", "/assets/other.js"),
            b"/path/to/assets/subdir/foo.js" => {
                imported("subdir/foo.js", "/assets/js/subdir/foo.js")
            }
            b"/path/to/assets/bar.js" => imported("bar.js", "/assets/js/vendor/bar.js"),
            _ => None,
        })
    });

    let input = r#"import './other.js';
import foo from './subdir/foo.js';
console.log('./other.js', "./bar.js");
export * from './bar.js';
import('./other.js').then(() => import("./bar.js"));"#;

    let expected_output = r#"import '../other.js';
import foo from './subdir/foo.js';
console.log('./other.js', "./bar.js");
export * from './vendor/bar.js';
import('../other.js').then(() => import("./vendor/bar.js"));"#;

    let compiler = compiler(FnImportMapConfig::default());
    let output = compiler.compile(input.as_bytes(), &asset, &asset_mapper)?;
    assert_eq!(expected_output, s(&output));
    Ok(())
}

#[test]
fn testCompileHandlesCircularBareImportAssetsFoundByLogicalPath() -> TestResult {
    let app_asset = asset("app.js", "/project/assets/app.js", Some("/assets/app.js"));
    let lib_asset = Arc::new(asset(
        "lib.js",
        "/project/assets/lib.js",
        Some("/assets/lib.js"),
    ));
    let config = FnImportMapConfig::default().on_find_root(|_| {
        let entry = ImportMapEntry::create_local("lib", ImportMapType::Js, "lib.js", false);
        Some(entry)
    });
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let asset_mapper = FnAssetMapper::default().on_get_asset(move |path| {
        counter.fetch_add(1, Ordering::SeqCst);
        assert_eq!(b"lib.js", path);
        Err(Error::circular(Arc::clone(&lib_asset), ""))
    });

    compiler(config).compile(br#"import "lib";"#, &app_asset, &asset_mapper)?;

    assert_eq!(1, calls.load(Ordering::SeqCst));
    let imports = app_asset.java_script_imports();
    assert_eq!(1, imports.len());
    assert_eq!("lib.js", s(&imports[0].asset_logical_path));
    Ok(())
}

#[test]
fn testCompileRethrowsCircularReferencesFoundInBareImportAssets() {
    let app_asset = asset("app.js", "/project/assets/app.js", Some("/assets/app.js"));
    let circular_asset = Arc::new(asset(
        "circular1.css",
        "/project/assets/circular1.css",
        Some("/assets/circular1.css"),
    ));
    let config = FnImportMapConfig::default()
        .on_find_root(|_| {
            let entry =
                ImportMapEntry::create_local("styles", ImportMapType::Css, "styles.css", false);
            Some(entry)
        })
        .on_convert_path(|_| Ok(b"styles.css".to_vec()));
    let message = "Circular reference detected while creating asset for \"circular1.css\".";
    let asset_mapper = FnAssetMapper::default()
        .on_get_asset(move |_| Err(Error::circular(Arc::clone(&circular_asset), message)));

    let error = compiler(config)
        .compile(br#"import "styles";"#, &app_asset, &asset_mapper)
        .expect_err("no exception");

    assert_eq!(Class::CircularAssets, error.class());
    assert_eq!(message, error.message_lossy());
}

/// The scanner uses no regular expression: PCRE's limits do not matter.
#[test]
fn testCompileDoesNotDependOnPcreLimits() -> TestResult {
    let asset = asset("app.js", "/project/assets/app.js", Some("/assets/app.js"));
    let content = "foo \"import *  ".repeat(50);
    let output = compiler(FnImportMapConfig::default()).compile(
        content.as_bytes(),
        &asset,
        &FnAssetMapper::default(),
    )?;
    assert_eq!(content, s(&output));
    Ok(())
}
