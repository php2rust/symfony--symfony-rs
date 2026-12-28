//! Port of AssetMapperTest.php.
//!
//! The mocked `MappedAssetFactoryInterface` is `common::MockFactory`; the
//! stubbed `CompiledAssetMapperConfigReader` is a local struct.
//!
//! Upstream: symfony/asset-mapper Tests/AssetMapperTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_asset_mapper::{
    AssetMapper, AssetMapperInterface, AssetMapperRepository, CompiledAssetMapperConfig,
    CompiledAssetMapperConfigReader, MappedAsset, MappedAssetArgs,
};
use symfony_filesystem::Filesystem;

use crate::common::{MockFactory, ScratchDir, TestResult, fixture, paths, real_fixture};

/// `createStub(CompiledAssetMapperConfigReader::class)`.
struct StubConfigReader;

impl CompiledAssetMapperConfig for StubConfigReader {
    fn config_exists(&self, _filename: &[u8]) -> bool {
        true
    }

    fn load_config(&self, _filename: &[u8]) -> php2rs_rustfony_asset_mapper::Result<Value> {
        let mut manifest = PhpArray::new();
        manifest.insert(
            "file4.js",
            Value::from("/final-assets/file4.checksumfrommanifest.js"),
        );
        Ok(Value::Array(manifest))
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

fn create_asset_mapper(factory: &Arc<MockFactory>) -> AssetMapper {
    let dirs = paths(&[(b"dir1", ""), (b"dir2", ""), (b"dir3", "")]);
    let repository = AssetMapperRepository::new(dirs, fixture(""));
    AssetMapper::new(
        Arc::new(repository),
        Arc::clone(factory) as _,
        Arc::new(StubConfigReader),
    )
}

#[test]
fn testGetAsset() -> TestResult {
    let file1_asset = Arc::new(MappedAsset::new("file1.css"));
    let factory = MockFactory::returning(Arc::clone(&file1_asset));
    let asset_mapper = create_asset_mapper(&factory);

    let actual_asset = asset_mapper.get_asset(b"file1.css")?;
    assert!(actual_asset.is_some_and(|a| Arc::ptr_eq(&a, &file1_asset)));

    assert!(asset_mapper.get_asset(b"non-existent.js")?.is_none());
    assert_eq!(
        factory.calls(),
        [(b"file1.css".to_vec(), real_fixture("/dir1/file1.css"))]
    );
    Ok(())
}

#[test]
fn testGetPublicPath() -> TestResult {
    let file1_asset = Arc::new(MappedAsset::with(
        "file1.css",
        MappedAssetArgs {
            public_path: Some(b"/final-assets/file1-the-checksum.css".to_vec()),
            ..MappedAssetArgs::default()
        },
    ));
    let factory = MockFactory::returning(file1_asset);
    let asset_mapper = create_asset_mapper(&factory);

    assert_eq!(
        asset_mapper.get_public_path(b"file1.css")?,
        Some(b"/final-assets/file1-the-checksum.css".to_vec())
    );

    // check the manifest is used
    assert_eq!(
        asset_mapper.get_public_path(b"file4.js")?,
        Some(b"/final-assets/file4.checksumfrommanifest.js".to_vec())
    );
    assert_eq!(factory.calls().len(), 1);
    Ok(())
}

#[test]
fn testCompiledManifestIsIgnoredInDebugMode() -> TestResult {
    let dirs = paths(&[(b"dir1", ""), (b"dir2", ""), (b"dir3", "")]);
    let repository = AssetMapperRepository::new(dirs, fixture(""));

    let writable_root = ScratchDir::new("asset-mapper-manifest");
    Filesystem::new().dump_file(
        &writable_root.path("/manifest.json"),
        br#"{"file1.css":"\/from-manifest\/file1.css"}"#,
    )?;

    let factory = MockFactory::returning(Arc::new(MappedAsset::with(
        "file1.css",
        MappedAssetArgs {
            public_path: Some(b"/dynamically-computed/file1.css".to_vec()),
            ..MappedAssetArgs::default()
        },
    )));

    // debug: true -> the compiled manifest is ignored, the public path is computed dynamically
    let debug_reader =
        CompiledAssetMapperConfigReader::new(writable_root.0.clone()).with_debug(true);
    let asset_mapper = AssetMapper::new(Arc::new(repository), factory, Arc::new(debug_reader));

    assert_eq!(
        asset_mapper.get_public_path(b"file1.css")?,
        Some(b"/dynamically-computed/file1.css".to_vec())
    );
    Ok(())
}

#[test]
fn testAllAssets() -> TestResult {
    let factory = MockFactory::new(|logical_path, _file_path| {
        Some(Arc::new(MappedAsset::with(
            logical_path,
            MappedAssetArgs {
                public_path: Some([b"/final-assets/".as_slice(), logical_path].concat()),
                ..MappedAssetArgs::default()
            },
        )))
    });
    let asset_mapper = create_asset_mapper(&factory);

    let assets = asset_mapper.all_assets().collect::<Result<Vec<_>, _>>()?;
    assert_eq!(assets.len(), 8);
    assert_eq!(factory.calls().len(), 8);
    Ok(())
}

#[test]
fn testGetAssetFromFilesystemPath() -> TestResult {
    let factory = MockFactory::returning(Arc::new(MappedAsset::new("file1.css")));
    let asset_mapper = create_asset_mapper(&factory);

    let asset = asset_mapper.get_asset_from_source_path(&fixture("/dir1/file1.css"))?;
    assert_eq!(
        asset.map(|a| a.logical_path.clone()),
        Some(b"file1.css".to_vec())
    );
    assert_eq!(
        factory.calls(),
        [(b"file1.css".to_vec(), real_fixture("/dir1/file1.css"))]
    );
    Ok(())
}
