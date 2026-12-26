//! Port of Factory/CachedMappedAssetFactoryTest.php, and the recorded
//! `serialize()` text of `MappedAsset`s that the cache files hold
//! (`tests/data/serialized_assets.json`, `scripts/record.sh
//! asset-mapper-serialized`).
//!
//! Each test has its own cache directory (Rust runs tests at once).
//!
//! Upstream: symfony/asset-mapper Tests/Factory/CachedMappedAssetFactoryTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use php_value::constants::Registry;
use php_value::serialize::{Classes, unserialize};
use php_value::{Key, Value};
use symfony_asset_mapper::factory::serialized_asset::{serialize_asset, unserialize_asset};
use symfony_asset_mapper::factory::{CachedMappedAssetFactory, MappedAssetFactoryInterface};
use symfony_asset_mapper::import_map::JavaScriptImport;
use symfony_asset_mapper::{MappedAsset, MappedAssetArgs};
use symfony_config::config_cache::{ConfigCache, ConfigCacheInterface};
use symfony_config::resource::{FileResource, ResourceInterface, xxh128};

use crate::common::{MockFactory, ScratchDir, TestResult, fixture, os, real_fixture, s};

fn asset(logical_path: &str, source_path: &[u8], content: Option<&str>) -> Arc<MappedAsset> {
    Arc::new(MappedAsset::with(
        logical_path,
        MappedAssetArgs {
            source_path: Some(source_path.to_vec()),
            content: content.map(|c| c.as_bytes().to_vec()),
            ..MappedAssetArgs::default()
        },
    ))
}

/// `getConfigCachePath($mappedAsset)`.
fn get_config_cache_path(
    cache_dir: &ScratchDir,
    mapped_asset: &MappedAsset,
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let key = [
        mapped_asset.logical_path.as_slice(),
        b":",
        mapped_asset.source_path()?,
    ]
    .concat();
    Ok([cache_dir.0.as_slice(), b"/", &xxh128(&key), b".php"].concat())
}

/// `saveConfigCache($mappedAsset)`.
fn save_config_cache(cache_dir: &ScratchDir, mapped_asset: &Arc<MappedAsset>) -> TestResult {
    let mut config_cache = ConfigCache::new(
        &get_config_cache_path(cache_dir, mapped_asset)?,
        true,
        None,
        None,
    );
    let resources: [Arc<dyn ResourceInterface>; 1] =
        [Arc::new(FileResource::new(mapped_asset.source_path()?)?)];
    config_cache.write(&serialize_asset(mapped_asset), Some(&resources))?;
    Ok(())
}

/// `touch($path, $time)`.
fn touch_at(path: &[u8], time: SystemTime) -> TestResult {
    std::fs::File::options()
        .write(true)
        .open(os(path))?
        .set_modified(time)?;
    Ok(())
}

#[test]
fn testCreateMappedAssetCallsInsideWhenNoCache() -> TestResult {
    let cache_dir = ScratchDir::new("cached-factory-no-cache");
    let mapped_asset = asset("file1.css", &fixture("/dir1/file1.css"), None);
    let factory = MockFactory::returning(Arc::clone(&mapped_asset));
    let cached_factory = CachedMappedAssetFactory::new(
        Arc::clone(&factory) as Arc<dyn MappedAssetFactoryInterface>,
        cache_dir.0.clone(),
        true,
    );

    let actual = cached_factory.create_mapped_asset(b"file1.css", b"/anything/file1.css")?;
    assert!(actual.is_some_and(|actual| Arc::ptr_eq(&actual, &mapped_asset)));

    // check that calling again does not trigger the inner call
    // and, the objects will be equal, but not identical
    let second_actual_asset = cached_factory
        .create_mapped_asset(b"file1.css", b"/anything/file1.css")?
        .ok_or("no asset")?;
    assert!(!Arc::ptr_eq(&mapped_asset, &second_actual_asset));
    assert_eq!(second_actual_asset.logical_path, b"file1.css");
    assert_eq!(
        s(second_actual_asset.source_path()?),
        s(&fixture("/dir1/file1.css"))
    );
    assert_eq!(
        factory.calls(),
        vec![(b"file1.css".to_vec(), b"/anything/file1.css".to_vec())]
    );
    Ok(())
}

#[test]
fn testAssetIsNotBuiltWhenCached() -> TestResult {
    let cache_dir = ScratchDir::new("cached-factory-cached");
    let source_path = fixture("/dir1/file1.css");
    let mapped_asset = asset("file1.css", &source_path, Some("cached content"));
    save_config_cache(&cache_dir, &mapped_asset)?;

    let factory = MockFactory::new(|_, _| None);
    let cached_factory = CachedMappedAssetFactory::new(
        Arc::clone(&factory) as Arc<dyn MappedAssetFactoryInterface>,
        cache_dir.0.clone(),
        true,
    );

    let actual_asset = cached_factory
        .create_mapped_asset(b"file1.css", &source_path)?
        .ok_or("no asset")?;
    assert_eq!(factory.calls(), Vec::new());
    assert_eq!(actual_asset.logical_path, mapped_asset.logical_path);
    assert_eq!(actual_asset.content, mapped_asset.content);
    Ok(())
}

#[test]
fn testAssetCacheFreshnessIsNotMemoizedInDebugMode() -> TestResult {
    let cache_dir = ScratchDir::new("cached-factory-memoized");
    let source_path = cache_dir.path("/externally_built.css");
    std::fs::write(os(&source_path), "old content")?;

    let mapped_asset = asset("externally_built.css", &source_path, Some("cached content"));
    save_config_cache(&cache_dir, &mapped_asset)?;

    // Start with a fresh asset cache so ConfigCache memoizes a positive freshness result.
    let cache_path = get_config_cache_path(&cache_dir, &mapped_asset)?;
    let cache_timestamp = SystemTime::now() - Duration::from_secs(10);
    let source_timestamp = cache_timestamp - Duration::from_secs(10);
    let new_source_timestamp = cache_timestamp + Duration::from_secs(1);
    touch_at(&source_path, source_timestamp)?;
    touch_at(&cache_path, cache_timestamp)?;
    // symfony/config 8.2 compares the resources with the time of the meta
    // file, which upstream's 8.1 test leaves at the time it was written.
    touch_at(&[cache_path.as_slice(), b".meta"].concat(), cache_timestamp)?;

    let mut config_cache = ConfigCache::new(&cache_path, true, None, None);
    assert!(config_cache.is_fresh()?);

    // Simulate an external build tool updating a dependency while the PHP process keeps running.
    std::fs::write(os(&source_path), "new content")?;
    touch_at(&source_path, new_source_timestamp)?;

    // AssetMapper should recheck the dependency instead of reusing ConfigCache's memoized answer.
    let rebuilt_asset = asset(
        "externally_built.css",
        &source_path,
        Some("rebuilt content"),
    );

    let factory = MockFactory::returning(Arc::clone(&rebuilt_asset));
    let cached_factory = CachedMappedAssetFactory::new(
        Arc::clone(&factory) as Arc<dyn MappedAssetFactoryInterface>,
        cache_dir.0.clone(),
        true,
    );

    let actual_asset = cached_factory
        .create_mapped_asset(b"externally_built.css", &source_path)?
        .ok_or("no asset")?;
    assert_eq!(actual_asset.content, rebuilt_asset.content);
    assert_eq!(
        factory.calls(),
        vec![(b"externally_built.css".to_vec(), source_path)]
    );
    Ok(())
}

/// A resource of the meta file: its class and its `resource` property.
fn meta_resources(meta: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut classes = Classes::new();
    for class in [
        "Symfony\\Component\\Config\\Resource\\FileResource",
        "Symfony\\Component\\Config\\Resource\\DirectoryResource",
        "Symfony\\Component\\Config\\Resource\\FileExistenceResource",
    ] {
        classes.allow(class);
    }
    let Some(Value::Array(resources)) = unserialize(meta, &classes, &Registry::default()) else {
        panic!("the meta file is not a serialized array");
    };
    resources
        .values()
        .map(|resource| {
            let Value::Object(object) = resource else {
                panic!("not an object");
            };
            let path = object
                .properties()
                .iter()
                .find_map(|(key, value)| match (key, value) {
                    (Key::Str(name), Value::String(path))
                        if name.as_bytes().ends_with(b"resource") =>
                    {
                        Some(path.as_bytes().to_vec())
                    }
                    _ => None,
                })
                .unwrap_or_default();
            (object.class().to_owned(), path)
        })
        .collect()
}

#[test]
fn testAssetConfigCacheResourceContainsDependencies() -> TestResult {
    let cache_dir = ScratchDir::new("cached-factory-resources");
    let source_path = real_fixture("/dir1/file1.css");
    let mapped_asset = asset("file1.css", &source_path, Some("cached content"));

    let dependent_on_content_asset = asset("file3.css", &real_fixture("/dir2/file3.css"), None);
    let deeply_nested_asset = asset("file4.js", &real_fixture("/dir2/file4.js"), None);

    let file6_asset = asset("file6.js", &real_fixture("/dir2/subdir/file6.js"), None);
    deeply_nested_asset.add_java_script_import(JavaScriptImport::new(
        "file6",
        file6_asset.logical_path.clone(),
        file6_asset.source_path()?.to_vec(),
    ));

    dependent_on_content_asset.add_dependency(Arc::clone(&deeply_nested_asset));
    mapped_asset.add_dependency(Arc::clone(&dependent_on_content_asset));

    // just adding any file as an example
    mapped_asset.add_file_dependency(fixture("/importmap.php"));
    mapped_asset.add_file_dependency(fixture("/dir3"));

    let factory = MockFactory::returning(Arc::clone(&mapped_asset));
    let cached_factory = CachedMappedAssetFactory::new(
        Arc::clone(&factory) as Arc<dyn MappedAssetFactoryInterface>,
        cache_dir.0.clone(),
        true,
    );
    cached_factory.create_mapped_asset(b"file1.css", &source_path)?;
    assert_eq!(factory.calls().len(), 1);

    let meta_path = [
        get_config_cache_path(&cache_dir, &mapped_asset)?,
        b".meta".to_vec(),
    ]
    .concat();
    let config_cache_metadata = meta_resources(&std::fs::read(os(&meta_path))?);
    let classes: Vec<&str> = config_cache_metadata
        .iter()
        .map(|(class, _)| class.rsplit('\\').next().unwrap_or_default())
        .collect();
    assert_eq!(config_cache_metadata.len(), 6);
    assert_eq!(classes.first().copied(), Some("FileResource"));
    assert_eq!(classes.get(1).copied(), Some("DirectoryResource"));
    assert_eq!(classes.get(2).copied(), Some("FileResource"));
    let path = |index: usize| {
        config_cache_metadata
            .get(index)
            .map_or_else(String::new, |(_, path)| s(path))
    };
    assert_eq!(path(0), s(&real_fixture("/importmap.php")));
    assert_eq!(path(2), s(mapped_asset.source_path()?));
    assert_eq!(path(3), s(dependent_on_content_asset.source_path()?));
    assert_eq!(path(4), s(deeply_nested_asset.source_path()?));
    assert_eq!(classes.get(5).copied(), Some("FileExistenceResource"));
    Ok(())
}

/// An inner factory with a `reset()` method that counts its calls.
#[derive(Default)]
struct CountingFactory {
    reset_count: AtomicUsize,
}

impl MappedAssetFactoryInterface for CountingFactory {
    fn create_mapped_asset(
        &self,
        _logical_path: &[u8],
        _source_path: &[u8],
    ) -> symfony_asset_mapper::Result<Option<Arc<MappedAsset>>> {
        Ok(None)
    }

    fn reset(&self) {
        self.reset_count.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn testResetIsForwardedToTheInnerFactory() {
    let cache_dir = ScratchDir::new("cached-factory-reset");
    let inner_factory = Arc::new(CountingFactory::default());

    CachedMappedAssetFactory::new(
        Arc::clone(&inner_factory) as Arc<dyn MappedAssetFactoryInterface>,
        cache_dir.0.clone(),
        true,
    )
    .reset();

    assert_eq!(inner_factory.reset_count.load(Ordering::SeqCst), 1);
}

/// An inner factory without a `reset()` method (the trait's default).
struct PlainFactory;

impl MappedAssetFactoryInterface for PlainFactory {
    fn create_mapped_asset(
        &self,
        _logical_path: &[u8],
        _source_path: &[u8],
    ) -> symfony_asset_mapper::Result<Option<Arc<MappedAsset>>> {
        Ok(None)
    }
}

#[test]
fn testResetAcceptsAnInnerFactoryWithoutResetMethod() {
    let cache_dir = ScratchDir::new("cached-factory-reset-plain");

    // expectNotToPerformAssertions(): it must not fail
    CachedMappedAssetFactory::new(Arc::new(PlainFactory), cache_dir.0.clone(), true).reset();
}

/// The recorded `serialize()` text of each case.
fn recorded(name: &str) -> Vec<u8> {
    let json: &serde_json::Value = php2rust_test_support::vectors!("serialized_assets.json")
        .unwrap_or_else(|e| panic!("serialized_assets.json: {e}"));
    let encoded = json
        .get(name)
        .and_then(|row| row.get("base64"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_else(|| panic!("serialized_assets.json has no {name}"));
    php_value::base64::decode(encoded.as_bytes())
}

fn full(logical_path: &str, args: MappedAssetArgs) -> Arc<MappedAsset> {
    Arc::new(MappedAsset::with(logical_path, args))
}

fn text(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

#[test]
fn serialized_assets_recorded() -> TestResult {
    let nested = asset("file1.css", b"/src/file1.css", Some("cached content"));
    let dependency = full(
        "d.js",
        MappedAssetArgs {
            source_path: Some(text("/src/d.js")),
            public_path_without_digest: Some(text("/assets/d.js")),
            public_path: Some(text("/assets/d-123.js")),
            digest: Some(text("123")),
            is_predigested: Some(false),
            is_vendor: true,
            ..MappedAssetArgs::default()
        },
    );
    dependency.add_java_script_import(JavaScriptImport::new("x", "x.js", "/src/x.js").lazy(true));
    dependency.add_java_script_import(
        JavaScriptImport::new("/assets/y.js", "y.js", "/src/y.js").implicit(true),
    );
    nested.add_dependency(Arc::clone(&dependency));
    nested.add_dependency(Arc::clone(&dependency));
    nested.add_dependency(asset("e.css", b"/src/e.css", None));
    nested.add_file_dependency("/src/dir");
    nested.add_file_dependency("/src/other.txt");

    let cases = [
        ("logical path only", Arc::new(MappedAsset::new("app.js"))),
        (
            "source and content",
            asset("file1.css", b"/src/file1.css", Some("cached content")),
        ),
        (
            "every property",
            full(
                "images/foo.png",
                MappedAssetArgs {
                    source_path: Some(text("/src/images/foo.png")),
                    public_path_without_digest: Some(text("/assets/images/foo.png")),
                    public_path: Some(text("/assets/images/foo-d1g35t.png")),
                    content: Some("binary \0 content \u{e9}".as_bytes().to_vec()),
                    digest: Some(text("d1g35t")),
                    is_predigested: Some(true),
                    is_vendor: true,
                    ..MappedAssetArgs::default()
                },
            ),
        ),
        (
            "dependencies, a repeated one, file dependencies and imports",
            nested,
        ),
    ];
    let mut errors = Vec::new();
    for (name, case) in cases {
        let expected = recorded(name);
        assert_eq!(s(&serialize_asset(&case)), s(&expected), "{name}");

        // unserialize() gives the asset back, and serialize() the same text
        let restored = unserialize_asset(&expected, b"cache.php")?;
        if serialize_asset(&restored) != expected {
            errors.push(name);
        }
    }
    assert_eq!(errors, Vec::<&str>::new());
    Ok(())
}

#[test]
fn unserialized_repeated_dependency_is_one_asset() -> TestResult {
    let data = recorded("dependencies, a repeated one, file dependencies and imports");
    let restored = unserialize_asset(&data, b"cache.php")?;
    let dependencies = restored.dependencies();
    assert_eq!(dependencies.len(), 3);
    assert!(Arc::ptr_eq(&dependencies[0], &dependencies[1]));
    assert_eq!(dependencies[0].public_extension()?, b"js");
    assert_eq!(dependencies[0].java_script_imports().len(), 2);
    Ok(())
}
