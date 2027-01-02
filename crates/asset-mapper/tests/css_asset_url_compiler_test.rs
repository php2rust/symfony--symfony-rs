//! Port of Compiler/CssAssetUrlCompilerTest.php.
//!
//! The provider rows are recorded (tests/data/providers.json).
//! `expectExceptionMessage()` is a substring check, as in PHPUnit.
//!
//! Upstream: symfony/asset-mapper Tests/Compiler/CssAssetUrlCompilerTest.php

use std::sync::Arc;

use php2rs_rustfony_asset_mapper::compiler::{
    AssetCompilerInterface, CssAssetUrlCompiler, MissingImportMode,
};
use php2rs_rustfony_asset_mapper::{MappedAsset, MappedAssetArgs};

use crate::common::{FnAssetMapper, TestResult, bytes, list, opt_bytes, provider, s};

fn mapped(
    logical_path: &str,
    public_path_without_digest: &str,
    public_path: &str,
) -> Arc<MappedAsset> {
    Arc::new(MappedAsset::with(
        logical_path,
        MappedAssetArgs {
            public_path_without_digest: Some(public_path_without_digest.as_bytes().to_vec()),
            public_path: Some(public_path.as_bytes().to_vec()),
            ..MappedAssetArgs::default()
        },
    ))
}

/// The stub's `getAssetFromSourcePath()`: the images, and more-styles.css
/// (under `$more_styles_dir`).
fn asset_mapper(more_styles: &'static [u8]) -> FnAssetMapper {
    FnAssetMapper::default().on_source_path(move |path| {
        Ok(match path {
            b"/project/assets/images/foo.png" => Some(mapped(
                "images/foo.png",
                "/assets/images/foo.png",
                "/assets/images/foo.123456.png",
            )),
            b"/project/assets/images/foo(1).png" => Some(mapped(
                "images/foo(1).png",
                "/assets/images/foo(1).png",
                "/assets/images/foo(1).123456.png",
            )),
            b"/project/assets/images/foo bar.png" => Some(mapped(
                "images/foo bar.png",
                "/assets/images/foo bar.png",
                "/assets/images/foo bar.123456.png",
            )),
            b"/project/assets/data/foo.png" => Some(mapped(
                "data/foo.png",
                "/assets/data/foo.png",
                "/assets/data/foo.123456.png",
            )),
            b"/project/assets/http/foo.png" => Some(mapped(
                "http/foo.png",
                "/assets/http/foo.png",
                "/assets/http/foo.123456.png",
            )),
            b"/project/assets/datatables.css" => Some(mapped(
                "datatables.css",
                "/assets/datatables.css",
                "/assets/datatables.abcd123.css",
            )),
            p if p == more_styles => Some(mapped(
                "more-styles.css",
                "/assets/more-styles.css",
                "/assets/more-styles.abcd123.css",
            )),
            _ => None,
        })
    })
}

/// `new MappedAsset('styles.css', '/project/assets/styles.css',
/// '/assets/styles.css')`.
fn styles_asset() -> MappedAsset {
    MappedAsset::with(
        "styles.css",
        MappedAssetArgs {
            source_path: Some(b"/project/assets/styles.css".to_vec()),
            public_path_without_digest: Some(b"/assets/styles.css".to_vec()),
            ..MappedAssetArgs::default()
        },
    )
}

#[test]
fn testCompile() -> TestResult {
    let asset_mapper = asset_mapper(b"/project/assets/more-styles.css");
    for (name, args) in provider("CssAssetUrlCompilerTest", "testCompile") {
        let (input, expected_output, expected_dependencies) =
            (bytes(&args[0]), bytes(&args[1]), list(&args[2]));

        let compiler = CssAssetUrlCompiler::default();
        let asset = styles_asset();
        let output = compiler.compile(&input, &asset, &asset_mapper)?;
        assert_eq!(s(&output), s(&expected_output), "{name}");
        let asset_dependency_logical_paths: Vec<Vec<u8>> = asset
            .dependencies()
            .iter()
            .map(|d| d.logical_path.clone())
            .collect();
        assert_eq!(
            asset_dependency_logical_paths, expected_dependencies,
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn testCompileFindsRelativeFilesViaSourcePath() -> TestResult {
    let asset_mapper = asset_mapper(b"/project/more-styles.css");

    let compiler = CssAssetUrlCompiler::default();
    let asset = styles_asset();
    let input = b"body {\n    background: url(\"images/foo.png\");\n}\n@import url(\"../more-styles.css\");";
    let expected_output = "body {\n    background: url(\"images/foo.123456.png\");\n}\n@import url(\"more-styles.abcd123.css\");";
    assert_eq!(
        s(&compiler.compile(input, &asset, &asset_mapper)?),
        expected_output
    );
    Ok(())
}

#[test]
fn testStrictMode() -> TestResult {
    for (name, args) in provider("CssAssetUrlCompilerTest", "testStrictMode") {
        let (source_logical_name, input, expected_exception_message) =
            (bytes(&args[0]), bytes(&args[1]), opt_bytes(&args[2]));

        let asset = MappedAsset::with(
            source_logical_name,
            MappedAssetArgs {
                source_path: Some(b"/path/to/styles.css".to_vec()),
                ..MappedAssetArgs::default()
            },
        );

        let compiler = CssAssetUrlCompiler::new(MissingImportMode::Strict, None);
        let result = compiler.compile(&input, &asset, &FnAssetMapper::default());
        match expected_exception_message {
            Some(message) => {
                let e = result
                    .err()
                    .unwrap_or_else(|| panic!("{name}: no exception"));
                assert!(e.class().is_runtime(), "{name}");
                // expectExceptionMessage() checks a substring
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
