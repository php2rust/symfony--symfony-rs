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

use php2rs_compatibility_tools::value::path::realpath;
use php2rs_rustfony_asset_mapper::factory::serialized_asset::{
    serialize_asset, serialize_cache, unserialize_asset, unserialize_cache,
};
use php2rs_rustfony_asset_mapper::factory::{
    CachedMappedAssetFactory, MappedAssetFactoryInterface,
};
use php2rs_rustfony_asset_mapper::import_map::JavaScriptImport;
use php2rs_rustfony_asset_mapper::{MappedAsset, MappedAssetArgs};
use rstest::rstest;
use symfony_config::resource::{
    DirectoryResource, FileExistenceResource, FileResource, ResourceInterface,
};
use symfony_filesystem::Filesystem;

use crate::common::{MockFactory, ScratchDir, TestResult, fixture, os, s};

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

/// `warmUpCache($mappedAsset, $debug)`.
fn warm_up_cache(
    cache_dir: &ScratchDir,
    mapped_asset: &Arc<MappedAsset>,
    debug: bool,
) -> TestResult {
    CachedMappedAssetFactory::new(
        MockFactory::returning(Arc::clone(mapped_asset)),
        cache_dir.0.clone(),
        debug,
    )
    .create_mapped_asset(&mapped_asset.logical_path, mapped_asset.source_path()?)?;
    Ok(())
}

/// `touch($path, time() + $seconds)`, which creates a missing file.
fn touch_at(path: &[u8], seconds: i64) -> std::io::Result<()> {
    let path = os(path);
    let duration = Duration::from_secs(seconds.unsigned_abs());
    let time = if seconds < 0 {
        SystemTime::now() - duration
    } else {
        SystemTime::now() + duration
    };
    if !path.exists() {
        std::fs::File::create(&path)?;
    }
    let mut options = std::fs::File::options();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        // FILE_WRITE_ATTRIBUTES, FILE_FLAG_BACKUP_SEMANTICS: directories too
        options.access_mode(0x100).custom_flags(0x0200_0000);
    }
    #[cfg(not(windows))]
    options.read(true);
    options.open(path)?.set_modified(time)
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

    // check that calling again after a reset does not trigger the inner call
    // and, the objects will be equal, but not identical
    cached_factory.reset();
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
    warm_up_cache(&cache_dir, &mapped_asset, true)?;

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
fn testCachedAssetIsLoadedOnceUntilReset() -> TestResult {
    let cache_dir = ScratchDir::new("cached-factory-loaded-once");
    let source_path = fixture("/dir1/file1.css");
    warm_up_cache(
        &cache_dir,
        &asset("file1.css", &source_path, Some("cached content")),
        true,
    )?;

    let factory = MockFactory::new(|_, _| None);
    let cached_factory =
        CachedMappedAssetFactory::new(Arc::clone(&factory) as _, cache_dir.0.clone(), true);
    let create = || -> Result<Arc<MappedAsset>, Box<dyn std::error::Error + Send + Sync>> {
        Ok(cached_factory
            .create_mapped_asset(b"file1.css", &source_path)?
            .ok_or("no asset")?)
    };

    let actual_asset = create()?;
    assert!(Arc::ptr_eq(&actual_asset, &create()?));

    cached_factory.reset();
    assert!(!Arc::ptr_eq(&actual_asset, &create()?));
    assert_eq!(factory.calls(), Vec::new());
    Ok(())
}

#[test]
fn testCachedAssetIsKeptAcrossResetsWhenNotInDebugMode() -> TestResult {
    let cache_dir = ScratchDir::new("cached-factory-kept");
    let source_path = fixture("/dir1/file1.css");
    warm_up_cache(
        &cache_dir,
        &asset("file1.css", &source_path, Some("cached content")),
        false,
    )?;

    let factory = MockFactory::new(|_, _| None);
    let cached_factory =
        CachedMappedAssetFactory::new(Arc::clone(&factory) as _, cache_dir.0.clone(), false);

    let actual_asset = cached_factory
        .create_mapped_asset(b"file1.css", &source_path)?
        .ok_or("no asset")?;
    Filesystem::new().remove(&[&cache_dir.0])?;

    cached_factory.reset();
    let again = cached_factory.create_mapped_asset(b"file1.css", &source_path)?;
    assert!(again.is_some_and(|again| Arc::ptr_eq(&again, &actual_asset)));
    assert_eq!(factory.calls(), Vec::new());
    Ok(())
}

#[test]
fn testAssetCacheFreshnessIsNotMemoizedInDebugMode() -> TestResult {
    let cache_dir = ScratchDir::new("cached-factory-memoized");
    let source_path = cache_dir.path("/externally_built.css");
    std::fs::write(os(&source_path), "old content")?;
    touch_at(&source_path, -10)?;

    let calls = AtomicUsize::new(0);
    let factory = MockFactory::new(move |logical_path, source_path| {
        let content = if calls.fetch_add(1, Ordering::SeqCst) == 0 {
            "cached content"
        } else {
            "rebuilt content"
        };
        Some(asset(&s(logical_path), source_path, Some(content)))
    });
    let cached_factory =
        CachedMappedAssetFactory::new(Arc::clone(&factory) as _, cache_dir.0.clone(), true);
    let content = || -> Result<Option<Vec<u8>>, Box<dyn std::error::Error + Send + Sync>> {
        Ok(cached_factory
            .create_mapped_asset(b"externally_built.css", &source_path)?
            .and_then(|asset| asset.content.clone()))
    };
    assert_eq!(content()?, Some(b"cached content".to_vec()));

    // Simulate an external build tool updating a dependency while the PHP process keeps running.
    std::fs::write(os(&source_path), "new content")?;
    touch_at(&source_path, 10)?;

    // AssetMapper should recheck the dependency on the next request instead of reusing the asset it loaded before.
    cached_factory.reset();
    assert_eq!(content()?, Some(b"rebuilt content".to_vec()));
    let call = (b"externally_built.css".to_vec(), source_path.clone());
    assert_eq!(factory.calls(), vec![call.clone(), call]);
    Ok(())
}

/// `$dir.'/assets'` with its files, and the asset built from them.
fn asset_with_resources(
    cache_dir: &ScratchDir,
) -> Result<Arc<MappedAsset>, Box<dyn std::error::Error + Send + Sync>> {
    let path = |name: &str| cache_dir.path(&format!("/assets/{name}"));
    for file in [
        "file1.css",
        "file3.css",
        "file4.js",
        "file6.js",
        "built.css",
        "dir/file.txt",
    ] {
        Filesystem::new().dump_file(&path(file), file.as_bytes())?;
        touch_at(&path(file), -10)?;
    }
    touch_at(&path("dir"), -10)?;

    let mapped_asset = asset("file1.css", &path("file1.css"), Some("cached content"));
    let dependent_on_content_asset = asset("file3.css", &path("file3.css"), None);
    let deeply_nested_asset = asset("file4.js", &path("file4.js"), None);
    deeply_nested_asset.add_java_script_import(JavaScriptImport::new(
        "file6",
        "file6.js",
        path("file6.js"),
    ));
    dependent_on_content_asset.add_dependency(deeply_nested_asset);
    mapped_asset.add_dependency(dependent_on_content_asset);
    mapped_asset.add_file_dependency(path("built.css"));
    mapped_asset.add_file_dependency(path("dir"));
    Ok(mapped_asset)
}

/// `provideResourceChanges()`: the file that is touched, or removed.
#[rstest]
#[case::source_file("file1.css", true)]
#[case::file_dependency("built.css", true)]
#[case::file_added_to_a_directory_dependency("dir/new.txt", true)]
#[case::dependency("file3.css", true)]
#[case::dependency_of_a_dependency("file4.js", true)]
#[case::removed_java_script_import("file6.js", false)]
fn testAssetIsRebuiltWhenOneOfItsResourcesChanges(
    #[case] file: &str,
    #[case] touched: bool,
) -> TestResult {
    let cache_dir = ScratchDir::new("cached-factory-changes");
    let mapped_asset = asset_with_resources(&cache_dir)?;
    warm_up_cache(&cache_dir, &mapped_asset, true)?;
    let factory = MockFactory::returning(Arc::clone(&mapped_asset));

    let changed = cache_dir.path(&format!("/assets/{file}"));
    if touched {
        touch_at(&changed, 10)?;
    } else {
        std::fs::remove_file(os(&changed))?;
    }

    CachedMappedAssetFactory::new(Arc::clone(&factory) as _, cache_dir.0.clone(), true)
        .create_mapped_asset(b"file1.css", mapped_asset.source_path()?)?;
    assert_eq!(factory.calls().len(), 1);
    Ok(())
}

/// The control of the test above: without a change the asset is not
/// rebuilt.
#[test]
fn asset_with_unchanged_resources_is_not_rebuilt() -> TestResult {
    let cache_dir = ScratchDir::new("cached-factory-unchanged");
    let mapped_asset = asset_with_resources(&cache_dir)?;
    warm_up_cache(&cache_dir, &mapped_asset, true)?;
    let factory = MockFactory::returning(Arc::clone(&mapped_asset));

    CachedMappedAssetFactory::new(Arc::clone(&factory) as _, cache_dir.0.clone(), true)
        .create_mapped_asset(b"file1.css", mapped_asset.source_path()?)?;
    assert_eq!(factory.calls(), Vec::new());
    Ok(())
}

#[test]
fn testAssetIsRebuiltWhenItsSourceChangesInTheSecondTheCacheWasWritten() -> TestResult {
    let cache_dir = ScratchDir::new("cached-factory-same-second");
    let source_path = cache_dir.path("/source.css");
    std::fs::write(os(&source_path), "content")?;
    let mapped_asset = asset("source.css", &source_path, Some("cached content"));
    warm_up_cache(&cache_dir, &mapped_asset, true)?;

    let cache_file = std::fs::read_dir(os(&cache_dir.0))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| *path != os(&source_path))
        .ok_or("no cache file")?;
    std::fs::write(os(&source_path), "new content")?;
    std::fs::File::options()
        .write(true)
        .open(os(&source_path))?
        .set_modified(cache_file.metadata()?.modified()?)?;

    let factory = MockFactory::returning(mapped_asset);
    CachedMappedAssetFactory::new(Arc::clone(&factory) as _, cache_dir.0.clone(), true)
        .create_mapped_asset(b"source.css", &source_path)?;
    assert_eq!(factory.calls().len(), 1);
    Ok(())
}

#[test]
fn testCachedAssetIsNotCheckedForFreshnessWhenNotInDebugMode() -> TestResult {
    let cache_dir = ScratchDir::new("cached-factory-not-checked");
    let source_path = cache_dir.path("/source.css");
    std::fs::write(os(&source_path), "content")?;
    touch_at(&source_path, -10)?;
    warm_up_cache(
        &cache_dir,
        &asset("source.css", &source_path, Some("cached content")),
        false,
    )?;

    touch_at(&source_path, 10)?;

    let factory = MockFactory::new(|_, _| None);
    let actual_asset =
        CachedMappedAssetFactory::new(Arc::clone(&factory) as _, cache_dir.0.clone(), false)
            .create_mapped_asset(b"source.css", &source_path)?
            .ok_or("no asset")?;
    assert_eq!(actual_asset.content, Some(b"cached content".to_vec()));
    assert_eq!(factory.calls(), Vec::new());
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
    ) -> php2rs_rustfony_asset_mapper::Result<Option<Arc<MappedAsset>>> {
        Ok(None)
    }

    fn reset(&self) {
        self.reset_count.fetch_add(1, Ordering::SeqCst);
    }
}

#[rstest]
#[case(true)]
#[case(false)]
fn testResetIsForwardedToTheInnerFactory(#[case] debug: bool) {
    let cache_dir = ScratchDir::new("cached-factory-reset");
    let inner_factory = Arc::new(CountingFactory::default());

    CachedMappedAssetFactory::new(
        Arc::clone(&inner_factory) as Arc<dyn MappedAssetFactoryInterface>,
        cache_dir.0.clone(),
        debug,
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
    ) -> php2rs_rustfony_asset_mapper::Result<Option<Arc<MappedAsset>>> {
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
    let json: &serde_json::Value =
        php2rs_compatibility_tools::test_support::vectors!("serialized_assets.json")
            .unwrap_or_else(|e| panic!("serialized_assets.json: {e}"));
    let encoded = json
        .get(name)
        .and_then(|row| row.get("base64"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_else(|| panic!("serialized_assets.json has no {name}"));
    php2rs_compatibility_tools::value::base64::decode(encoded.as_bytes())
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

/// The text with `*` for each digit of the `hash` of the directory.
fn without_directory_hash(text: &str) -> String {
    const PREFIX: &str = "s:4:\"hash\";s:32:\"";
    let Some((before, after)) = text.split_once(PREFIX) else {
        panic!("no hash of a directory: {text}");
    };
    let (hash, after) = after.split_at(32);
    assert!(hash.bytes().all(|byte| byte.is_ascii_hexdigit()), "{hash}");
    format!("{before}{PREFIX}{}{after}", "*".repeat(32))
}

/// The cache file of an asset with each kind of resource, as PHP writes
/// it: `serialize([$resources, $mappedAsset])`.
#[test]
fn serialized_cache_recorded() -> TestResult {
    let mapped_asset = asset("file1.css", b"/src/file1.css", Some("cached content"));
    let dependency = asset("d.css", b"/src/d.css", None);
    mapped_asset.add_dependency(Arc::clone(&dependency));
    mapped_asset.add_dependency(dependency);
    // the recorder's "/usr" and "/etc/passwd" are not on each computer
    let real = |path: &str| realpath(&fixture(path)).ok_or("no fixture");
    let (directory, file) = (real("/dir1")?, real("/dir1/file1.css")?);
    let resources: [Arc<dyn ResourceInterface>; 3] = [
        Arc::new(DirectoryResource::new(&directory, None)?),
        Arc::new(FileResource::new(&file)?),
        Arc::new(FileExistenceResource::new(b"/src/missing.js")),
    ];

    let string = |path: &[u8]| format!("s:{}:\"{}\"", path.len(), s(path));
    let expected = s(&recorded("cache file"))
        .replace(&string(b"/usr"), &string(&directory))
        .replace(&string(b"/etc/passwd"), &string(&file))
        .into_bytes();
    let actual = serialize_cache(&resources, &mapped_asset)?;
    // the hash of a directory says which of its entries changed last, so
    // it is different on each computer
    assert_eq!(
        without_directory_hash(&s(&actual)),
        without_directory_hash(&s(&expected))
    );

    let (resources, restored) = unserialize_cache(&expected, b"cache.ser")?;
    assert_eq!(s(&serialize_cache(&resources, &restored)?), s(&expected));

    let error = unserialize_cache(&recorded("source and content"), b"cache.ser").err();
    assert_eq!(
        error.map(|e| e.message_lossy()),
        Some("The cache file \"cache.ser\" does not hold a serialized MappedAsset".to_owned())
    );
    Ok(())
}
