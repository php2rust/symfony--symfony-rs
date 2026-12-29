//! Port of AssetMapperCompilerTest.php.
//!
//! Upstream: symfony/asset-mapper Tests/AssetMapperCompilerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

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

/// Not in PHP's tests: the compilers are read when an asset is compiled,
/// because one of them may need the asset mapper.
#[test]
fn the_compilers_are_read_at_the_first_use() -> TestResult {
    let reads = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&reads);
    let compiler = AssetMapperCompiler::with_iterator(
        Box::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
            Ok(vec![Arc::new(SuffixCompiler {
                extension: b"js",
                suffix: b" compiled",
            })])
        }),
        Box::new(|| Ok(Arc::new(FnAssetMapper::default()))),
    );
    assert_eq!(reads.load(Ordering::Relaxed), 0);

    let asset = MappedAsset::with(
        "foo.js",
        MappedAssetArgs {
            public_path_without_digest: Some(b"/assets/foo.js".to_vec()),
            ..MappedAssetArgs::default()
        },
    );
    assert!(compiler.supports(&asset)?);
    assert_eq!(compiler.compile(b"content", &asset)?, b"content compiled");
    assert_eq!(reads.load(Ordering::Relaxed), 1);
    Ok(())
}
