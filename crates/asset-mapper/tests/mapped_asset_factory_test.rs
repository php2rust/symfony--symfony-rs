//! Port of Factory/MappedAssetFactoryTest.php.
//!
//! The stubbed `AssetMapperInterface` calls back into the factory, as
//! upstream's does; it reaches the factory through a weak reference
//! that is set once the factory exists.
//!
//! Upstream: symfony/asset-mapper Tests/Factory/MappedAssetFactoryTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock, Weak};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_rustfony_asset_mapper::compiler::{
    AssetCompilerInterface, CssAssetUrlCompiler, JavaScriptImportPathCompiler, MissingImportMode,
};
use php2rs_rustfony_asset_mapper::factory::{MappedAssetFactory, MappedAssetFactoryInterface};
use php2rs_rustfony_asset_mapper::path::PublicAssetsPathResolverInterface;
use php2rs_rustfony_asset_mapper::{
    AssetMapperCompiler, AssetMapperInterface, Class, Error, MappedAsset,
};
use symfony_filesystem::Filesystem;

use crate::common::{FnAssetMapper, FnImportMapConfig, TestResult, fixture, s};

const VENDOR_FIXTURES_DIR: &str = "/assets/vendor";

/// The stubbed path resolver: `'/final-assets/'.$logicalPath`.
struct FinalAssets;

impl PublicAssetsPathResolverInterface for FinalAssets {
    fn resolve_public_path(&self, logical_path: &[u8]) -> Vec<u8> {
        [b"/final-assets/".as_slice(), logical_path].concat()
    }
}

/// The asset mapper stub's callback: the logical path after `dir1/`,
/// `dir2/` or `circular_dir/`.
fn logical_path_of(source_path: &[u8]) -> Option<&[u8]> {
    for dir in [b"dir1".as_slice(), b"dir2", b"circular_dir"] {
        if let Some(at) = source_path.windows(dir.len()).position(|w| w == dir) {
            return source_path.get(at + dir.len() + 1..);
        }
    }
    None
}

fn create_factory(
    extra_compiler: Option<Arc<dyn AssetCompilerInterface>>,
    vendor_dir: &[u8],
) -> Arc<MappedAssetFactory> {
    let mut compilers: Vec<Arc<dyn AssetCompilerInterface>> = vec![
        Arc::new(JavaScriptImportPathCompiler::new(
            Arc::new(FnImportMapConfig::default()),
            MissingImportMode::default(),
            None,
        )),
        Arc::new(CssAssetUrlCompiler::new(MissingImportMode::default(), None)),
    ];
    compilers.extend(extra_compiler);

    let slot: Arc<OnceLock<Weak<MappedAssetFactory>>> = Arc::new(OnceLock::new());
    let mapper_slot = Arc::clone(&slot);
    let compiler = AssetMapperCompiler::new(
        compilers,
        Box::new(move || {
            // mock the AssetMapper to behave like normal: by calling back to the factory
            let factory_slot = Arc::clone(&mapper_slot);
            let mapper: Arc<dyn AssetMapperInterface> =
                Arc::new(FnAssetMapper::default().on_source_path(move |source_path| {
                    let Some(logical_path) = logical_path_of(source_path) else {
                        return Err(Error::new(
                            Class::PhpRuntime,
                            format!("Could not find asset \"{}\".", s(source_path)),
                        ));
                    };
                    let factory = factory_slot.get().and_then(Weak::upgrade);
                    factory.map_or(Ok(None), |f| {
                        f.create_mapped_asset(logical_path, source_path)
                    })
                }));
            Ok(mapper)
        }),
    );

    let factory = Arc::new(MappedAssetFactory::new(
        Arc::new(FinalAssets),
        Arc::new(compiler),
        vendor_dir,
    ));
    let _ = slot.set(Arc::downgrade(&factory));
    factory
}

fn default_factory() -> Arc<MappedAssetFactory> {
    create_factory(None, &fixture(VENDOR_FIXTURES_DIR))
}

fn create(
    factory: &MappedAssetFactory,
    logical_path: &str,
    source: &str,
) -> Result<Arc<MappedAsset>, Error> {
    factory
        .create_mapped_asset(logical_path.as_bytes(), &fixture(source))?
        .ok_or_else(|| Error::new(Class::Logic, "no asset"))
}

fn assert_digested_file2(asset: &MappedAsset) -> TestResult {
    let pattern = Pcre::new(br"/^\/final-assets\/file2-[a-zA-Z0-9]{7,128}\.js$/")?;
    assert!(
        pattern.is_match(asset.public_path()?)?,
        "{}",
        s(asset.public_path()?)
    );
    Ok(())
}

/// A compiler for every asset with a fixed `compile()`.
struct FnCompiler<F>(F);

impl<F> AssetCompilerInterface for FnCompiler<F>
where
    F: Fn(&[u8], &MappedAsset) -> php2rs_rustfony_asset_mapper::Result<Vec<u8>> + Send + Sync,
{
    fn supports(&self, _asset: &MappedAsset) -> bool {
        true
    }

    fn compile(
        &self,
        content: &[u8],
        asset: &MappedAsset,
        _asset_mapper: &dyn AssetMapperInterface,
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<u8>> {
        (self.0)(content, asset)
    }
}

#[test]
fn testCreateMappedAsset() -> TestResult {
    let factory = default_factory();

    let asset = create(&factory, "file2.js", "/dir1/file2.js")?;
    assert_eq!(asset.logical_path, b"file2.js");
    assert_digested_file2(&asset)?;
    assert_eq!(
        asset.public_path_without_digest()?,
        b"/final-assets/file2.js"
    );
    Ok(())
}

#[test]
fn testCreateMappedAssetRespectsPreDigestedPaths() -> TestResult {
    let asset_mapper = default_factory();
    let name = "already-abcdefVWXYZ0123456789.digested.css";
    let asset = create(
        &asset_mapper,
        name,
        "/dir2/already-abcdefVWXYZ0123456789.digested.css",
    )?;
    assert_eq!(asset.logical_path, name.as_bytes());
    assert_eq!(
        asset.public_path()?,
        b"/final-assets/already-abcdefVWXYZ0123456789.digested.css"
    );
    // for pre-digested files, the digest *is* part of the public path
    assert_eq!(
        asset.public_path_without_digest()?,
        b"/final-assets/already-abcdefVWXYZ0123456789.digested.css"
    );
    Ok(())
}

#[test]
fn testCreateMappedAssetWithContentThatChanged() -> TestResult {
    let file1_compiler = FnCompiler(|_: &[u8], _: &MappedAsset| Ok(b"totally changed".to_vec()));

    let asset_mapper = create_factory(
        Some(Arc::new(file1_compiler)),
        &fixture(VENDOR_FIXTURES_DIR),
    );
    let expected = Some(b"totally changed".to_vec());

    let asset = create(&asset_mapper, "file1.css", "/dir1/file1.css")?;
    assert_eq!(asset.content, expected);

    // verify internal caching doesn't cause issues
    let asset = create(&asset_mapper, "file1.css", "/dir1/file1.css")?;
    assert_eq!(asset.content, expected);
    Ok(())
}

#[test]
fn testCreateMappedAssetWithContentThatDoesNotChange() -> TestResult {
    let asset_mapper = default_factory();
    let asset = create(&asset_mapper, "file1.css", "/dir1/file1.css")?;
    // null content because the final content matches the file source
    assert_eq!(asset.content, None);
    Ok(())
}

#[test]
fn testCreateMappedAssetWithContentErrorsOnCircularReferences() {
    let factory = default_factory();

    let error = create(&factory, "circular1.css", "/circular_dir/circular1.css")
        .err()
        .unwrap_or_else(|| panic!("no exception"));
    assert_eq!(error.class(), Class::CircularAssets);
    assert_eq!(
        error.message_lossy(),
        "Circular reference detected while creating asset for \"circular1.css\": \"circular1.css -> circular2.css -> circular1.css\"."
    );
}

#[test]
fn testCreateMappedAssetReportsTheSameCircularReferencesWhenRetried() {
    let factory = default_factory();

    for (logical_path, imported_path) in [
        ("circular1.css", "circular2.css"),
        ("circular2.css", "circular1.css"),
    ] {
        for _attempt in 1..=2 {
            let source = format!("/circular_dir/{logical_path}");
            let Err(e) = create(&factory, logical_path, &source) else {
                panic!("A circular reference should be detected.");
            };
            assert_eq!(e.class(), Class::CircularAssets);
            assert_eq!(
                e.message_lossy(),
                format!(
                    "Circular reference detected while creating asset for \"{logical_path}\": \"{logical_path} -> {imported_path} -> {logical_path}\"."
                )
            );
        }
    }
}

#[test]
fn testCreateMappedAssetCanBeRetriedAfterACompilerFailed() -> TestResult {
    let calls = AtomicUsize::new(0);
    let compiler = FnCompiler(move |content: &[u8], _: &MappedAsset| {
        if calls.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(Error::new(Class::PhpRuntime, "Compilation failed."));
        }
        Ok(content.to_vec())
    });
    let factory = create_factory(Some(Arc::new(compiler)), &fixture(VENDOR_FIXTURES_DIR));

    let Err(e) = create(&factory, "file2.js", "/dir1/file2.js") else {
        panic!("The compiler failure should propagate.");
    };
    assert_eq!(e.message_lossy(), "Compilation failed.");

    let asset = create(&factory, "file2.js", "/dir1/file2.js")?;
    assert_digested_file2(&asset)
}

#[test]
fn testCreateMappedAssetWithDigest() -> TestResult {
    let file6_compiler = FnCompiler(|content: &[u8], asset: &MappedAsset| {
        if asset.logical_path == b"subdir/file6.js" {
            return Ok([content, b"/* compiled */"].concat());
        }
        Ok(content.to_vec())
    });

    let factory = default_factory();
    let asset = create(&factory, "subdir/file6.js", "/dir2/subdir/file6.js")?;
    assert_eq!(asset.digest()?, b"7f983f4053a57f07551fed6099c0da4e");
    assert!(!asset.is_predigested()?);

    // trigger the compiler, which will change file5.js
    // since file6.js imports file5.js, the digest for file6 should change,
    // because, internally, the file path in file6.js to file5.js will need to change
    let factory = create_factory(
        Some(Arc::new(file6_compiler)),
        &fixture(VENDOR_FIXTURES_DIR),
    );
    let asset = create(&factory, "subdir/file6.js", "/dir2/subdir/file6.js")?;
    assert_eq!(asset.digest()?, b"7e4f24ebddd4ab2a3bcf0d89270b9f30");
    Ok(())
}

#[test]
fn testCreateMappedAssetWithPredigested() -> TestResult {
    let asset_mapper = default_factory();
    let asset = create(
        &asset_mapper,
        "already-abcdefVWXYZ0123456789.digested.css",
        "/dir2/already-abcdefVWXYZ0123456789.digested.css",
    )?;
    assert_eq!(asset.digest()?, b"abcdefVWXYZ0123456789.digested");
    assert!(asset.is_predigested()?);
    Ok(())
}

#[test]
fn testCreateMappedAssetInVendor() -> TestResult {
    let asset_mapper = default_factory();
    let asset = create(
        &asset_mapper,
        "lodash.js",
        "/assets/vendor/lodash/lodash.index.js",
    )?;
    assert_eq!(asset.logical_path, b"lodash.js");
    assert!(asset.is_vendor);
    Ok(())
}

#[test]
fn testCreateMappedAssetInMissingVendor() -> TestResult {
    let asset_mapper = create_factory(None, b"/this-path-does-not-exist/");
    let asset = create(
        &asset_mapper,
        "lodash.js",
        "/assets/vendor/lodash/lodash.index.js",
    )?;
    assert_eq!(asset.logical_path, b"lodash.js");
    assert!(!asset.is_vendor);
    Ok(())
}

#[test]
fn testResetForgetsTheContentOfAlreadyBuiltAssets() -> TestResult {
    let dir = crate::common::ScratchDir::new("maf-reset");
    let source_path = dir.path("/file.css");
    let filesystem = Filesystem::new();
    filesystem.dump_file(&source_path, b"body { color: red; }")?;

    let factory = default_factory();
    let digest_of = |factory: &MappedAssetFactory| -> Result<Vec<u8>, Error> {
        let asset = factory
            .create_mapped_asset(b"file.css", &source_path)?
            .ok_or_else(|| Error::new(Class::Logic, "no asset"))?;
        Ok(asset.digest()?.to_vec())
    };
    let digest = digest_of(&factory)?;

    filesystem.dump_file(&source_path, b"body { color: blue; }")?;
    assert_eq!(digest_of(&factory)?, digest);

    factory.reset();
    assert_ne!(digest_of(&factory)?, digest);
    Ok(())
}

#[test]
fn testCreateMappedAssetErrorsOnCircularReferencesFoundInImportedAssets() {
    let factory = default_factory();

    let error = create(&factory, "app.js", "/circular_dir/app.js").expect_err("no exception");

    assert_eq!(Class::CircularAssets, error.class());
    assert_eq!(
        "Circular reference detected while creating asset for \"circular1.css\": \"app.js -> styles.css -> circular1.css -> circular2.css -> circular1.css\".",
        error.message_lossy()
    );
}

#[test]
fn testCreateMappedAssetAllowsCircularJavaScriptImports() -> TestResult {
    let factory = default_factory();

    let asset = create(&factory, "circular1.js", "/circular_dir/circular1.js")?;

    let imports = asset.java_script_imports();
    let paths: Vec<String> = imports.iter().map(|i| s(&i.asset_logical_path)).collect();
    assert_eq!(["circular2.js"], paths.as_slice());
    Ok(())
}
