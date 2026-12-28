//! Port of Compiler/SourceMappingUrlsCompilerTest.php.
//!
//! The provider rows are recorded (tests/data/providers.json).
//!
//! Upstream: symfony/asset-mapper Tests/Compiler/SourceMappingUrlsCompilerTest.php

use std::sync::Arc;

use php2rs_rustfony_asset_mapper::compiler::{AssetCompilerInterface, SourceMappingUrlsCompiler};
use php2rs_rustfony_asset_mapper::{MappedAsset, MappedAssetArgs};

use crate::common::{FnAssetMapper, TestResult, bytes, list, provider, s};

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

#[test]
fn testCompile() -> TestResult {
    let asset_mapper = FnAssetMapper::default().on_source_path(|path| {
        Ok(match path {
            b"/project/assets/foo.js.map" => Some(mapped(
                "foo.js.map",
                "/assets/foo.js.map",
                "/assets/foo.123456.js.map",
            )),
            b"/project/assets/styles/bar.css.map" => Some(mapped(
                "styles/bar.css.map",
                "/assets/styles/bar.css.map",
                "/assets/styles/bar.abcd123.css.map",
            )),
            b"/project/assets/sourcemaps/baz.css.map" => Some(mapped(
                "sourcemaps/baz.css.map",
                "/assets/sourcemaps/baz.css.map",
                "/assets/sourcemaps/baz.987fedc.css.map",
            )),
            _ => None,
        })
    });

    for (name, args) in provider("SourceMappingUrlsCompilerTest", "testCompile") {
        let (source_logical_name, input, expected_output, expected_dependencies) = (
            bytes(&args[0]),
            bytes(&args[1]),
            bytes(&args[2]),
            list(&args[3]),
        );

        let compiler = SourceMappingUrlsCompiler;
        let asset = MappedAsset::with(
            source_logical_name.clone(),
            MappedAssetArgs {
                source_path: Some([b"/project/assets/".as_slice(), &source_logical_name].concat()),
                public_path_without_digest: Some(
                    [b"/assets/".as_slice(), &source_logical_name].concat(),
                ),
                ..MappedAssetArgs::default()
            },
        );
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
