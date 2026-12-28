//! Port of AssetMapperCompilerTest.php.
//!
//! Upstream: symfony/asset-mapper Tests/AssetMapperCompilerTest.php

use std::sync::Arc;

use php2rs_rustfony_asset_mapper::compiler::AssetCompilerInterface;
use php2rs_rustfony_asset_mapper::{
    AssetMapperCompiler, AssetMapperInterface, MappedAsset, MappedAssetArgs,
};

use crate::common::{FnAssetMapper, TestResult};

/// The test's anonymous compilers: supports one extension, appends a
/// suffix.
struct SuffixCompiler {
    extension: &'static [u8],
    suffix: &'static [u8],
}

impl AssetCompilerInterface for SuffixCompiler {
    fn supports(&self, asset: &MappedAsset) -> bool {
        asset.public_extension().is_ok_and(|e| e == self.extension)
    }

    fn compile(
        &self,
        content: &[u8],
        _asset: &MappedAsset,
        _asset_mapper: &dyn AssetMapperInterface,
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<u8>> {
        Ok([content, self.suffix].concat())
    }
}

#[test]
fn testCompile() -> TestResult {
    let compiler1 = SuffixCompiler {
        extension: b"css",
        suffix: b"should_not_be_called",
    };
    let compiler2 = SuffixCompiler {
        extension: b"js",
        suffix: b" compiler2 called",
    };
    let compiler3 = SuffixCompiler {
        extension: b"js",
        suffix: b" compiler3 called",
    };

    let compiler = AssetMapperCompiler::new(
        vec![
            Arc::new(compiler1),
            Arc::new(compiler2),
            Arc::new(compiler3),
        ],
        Box::new(|| Ok(Arc::new(FnAssetMapper::default()))),
    );
    let asset = MappedAsset::with(
        "foo.js",
        MappedAssetArgs {
            public_path_without_digest: Some(b"/assets/foo.js".to_vec()),
            ..MappedAssetArgs::default()
        },
    );
    let actual_contents = compiler.compile(b"starting contents", &asset)?;
    assert_eq!(
        actual_contents,
        b"starting contents compiler2 called compiler3 called"
    );
    Ok(())
}
