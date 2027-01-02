//! ResourceCheckerConfigCacheTest.php at symfony/config v8.2.3. Names
//! and assertions are PHPUnit's; `createMock()` / `createStub()` of
//! `ResourceCheckerInterface` are `MockChecker`s that count their calls, and
//! an `\ArrayIterator` of checkers is any Rust iterator.
//!
//! Upstream: symfony/config Tests/ResourceCheckerConfigCacheTest.php

use std::sync::{Arc, Mutex, PoisonError};

use common::cache::{
    LongNameResource, MockChecker, ResourceFailingOnUnserialize, ResourceStub, classes, set_up,
    this_file,
};
use common::fs::{filemtime, os, text, time, touch, unlink};
use common::{TestResult, expect_exception};
use php2rs_compatibility_tools::value::clock;
use php2rs_rustfony_config::resource::{
    FileResource, ResourceInterface, SelfCheckingResourceChecker,
};
use php2rs_rustfony_config::{
    Class, ConfigCacheInterface, Error, ResourceCheckerConfigCache, ResourceCheckerInterface,
};

use crate::common;

fn cache(
    file: &[u8],
    checkers: Vec<Arc<dyn ResourceCheckerInterface>>,
) -> ResourceCheckerConfigCache {
    ResourceCheckerConfigCache::new(file, checkers, None).with_classes(classes())
}

fn read(path: &[u8]) -> Vec<u8> {
    std::fs::read(common::fs::os(path)).unwrap_or_default()
}

#[test]
fn testGetPath() {
    let files = set_up();
    let cache = cache(&files.cache_file, vec![]);
    assert_eq!(cache.get_path(), files.cache_file.as_slice());
}

#[test]
fn testCacheIsNotFreshIfEmpty() -> TestResult {
    let files = set_up();
    let checker = MockChecker::stub();
    unlink(&files.cache_file);
    let mut cache = cache(&files.cache_file, vec![checker.clone()]);
    assert!(!cache.is_fresh()?);
    assert_eq!(checker.supports_calls(), 0);
    Ok(())
}

#[test]
fn testCacheIsFreshIfNoCheckerProvided() -> TestResult {
    let files = set_up();
    let mut cache = cache(&files.cache_file, vec![]);
    assert!(cache.is_fresh()?);
    Ok(())
}

#[test]
fn testCacheIsFreshIfEmptyCheckerIteratorProvided() -> TestResult {
    let files = set_up();
    let mut cache = ResourceCheckerConfigCache::new(&files.cache_file, std::iter::empty(), None);
    assert!(cache.is_fresh()?);
    Ok(())
}

#[test]
fn testResourcesWithoutcheckersAreIgnoredAndConsideredFresh() -> TestResult {
    let files = set_up();
    let mut cache = cache(&files.cache_file, vec![]);
    cache.write(
        b"",
        Some(&[Arc::new(ResourceStub::new()) as Arc<dyn ResourceInterface>]),
    )?;
    assert!(cache.is_fresh()?);
    Ok(())
}

#[test]
fn testIsFreshWithchecker() -> TestResult {
    let files = set_up();
    let checker = MockChecker::returning(true, true);
    let mut cache = cache(&files.cache_file, vec![checker.clone()]);
    cache.write(
        b"",
        Some(&[Arc::new(ResourceStub::new()) as Arc<dyn ResourceInterface>]),
    )?;
    assert!(cache.is_fresh()?);
    assert_eq!(checker.supports_calls(), 1);
    assert_eq!(checker.is_fresh_calls(), 1);
    Ok(())
}

#[test]
fn testIsNotFreshWithchecker() -> TestResult {
    let files = set_up();
    let checker = MockChecker::returning(true, false);
    let mut cache = cache(&files.cache_file, vec![checker.clone()]);
    cache.write(
        b"",
        Some(&[Arc::new(ResourceStub::new()) as Arc<dyn ResourceInterface>]),
    )?;
    assert!(!cache.is_fresh()?);
    assert_eq!(checker.supports_calls(), 1);
    assert_eq!(checker.is_fresh_calls(), 1);
    Ok(())
}

#[test]
fn testCacheIsNotFreshWhenUnserializeFails() -> TestResult {
    let files = set_up();
    let mut cache = cache(&files.cache_file, vec![MockChecker::stub()]);
    let resource = FileResource::new(&this_file("resource_checker_config_cache_test.rs"))?;
    cache.write(
        b"foo",
        Some(&[Arc::new(resource) as Arc<dyn ResourceInterface>]),
    )?;

    let mut meta_file = files.cache_file;
    meta_file.extend_from_slice(b".meta");
    let content = text(&read(&meta_file)).replace("FileResource", "ClassNotHere");
    std::fs::write(common::fs::os(&meta_file), content)?;

    assert!(!cache.is_fresh()?);
    Ok(())
}

#[test]
fn testCacheKeepsContent() -> TestResult {
    let files = set_up();
    let mut cache = cache(&files.cache_file, vec![]);
    cache.write(b"FOOBAR", None)?;
    assert_eq!(read(cache.get_path()), b"FOOBAR");
    Ok(())
}

#[test]
fn testCacheIsNotFreshIfNotExistsMetaFile() -> TestResult {
    let files = set_up();
    let mut cache = cache(&files.cache_file, vec![MockChecker::stub()]);
    let resource = FileResource::new(&this_file("resource_checker_config_cache_test.rs"))?;
    cache.write(
        b"foo",
        Some(&[Arc::new(resource) as Arc<dyn ResourceInterface>]),
    )?;

    let mut meta_file = files.cache_file;
    meta_file.extend_from_slice(b".meta");
    unlink(&meta_file);

    assert!(!cache.is_fresh()?);
    Ok(())
}

fn expected_json(class: &str, file: &[u8]) -> String {
    serde_json::json!({"resources": [{"@type": class, "resource": text(file)}]}).to_string()
}

#[test]
fn testCacheWithCustomMetaFile() -> TestResult {
    let files = set_up();
    assert_eq!(read(&files.meta_file), b"");

    let file = this_file("resource_checker_config_cache_test.rs");
    let mut cache = ResourceCheckerConfigCache::new(
        &files.cache_file,
        [MockChecker::stub() as Arc<dyn ResourceCheckerInterface>],
        Some(&files.meta_file),
    );
    cache.write(
        b"foo",
        Some(&[Arc::new(FileResource::new(&file)?) as Arc<dyn ResourceInterface>]),
    )?;

    assert_ne!(read(&files.meta_file), b"");

    let mut json_file = files.meta_file;
    json_file.extend_from_slice(b".json");
    assert_eq!(
        text(&read(&json_file)),
        expected_json(
            php2rs_rustfony_config::resource::file_resource::CLASS,
            &file
        )
    );
    Ok(())
}

#[test]
fn testCacheWithResourceWithLongPropertyId() -> TestResult {
    let files = set_up();
    let file = this_file("resource_checker_config_cache_test.rs");
    let mut cache = cache(&files.cache_file, vec![MockChecker::stub()]);
    cache.write(
        b"foo",
        Some(&[Arc::new(LongNameResource::new(&file)) as Arc<dyn ResourceInterface>]),
    )?;

    let mut meta_file = files.cache_file;
    meta_file.extend_from_slice(b".meta");
    assert_ne!(read(&meta_file), b"");

    meta_file.extend_from_slice(b".json");
    assert_eq!(
        text(&read(&meta_file)),
        expected_json(common::cache::LONG_NAME, &file)
    );
    Ok(())
}

/// A checker that supports every resource and answers fresh, keeping the
/// class of the resource and the timestamp of each call.
#[derive(Debug, Default)]
struct TimestampChecker(Mutex<Vec<(String, i64)>>);

impl ResourceCheckerInterface for TimestampChecker {
    fn class(&self) -> &'static str {
        "MockObject_ResourceCheckerInterface"
    }

    fn supports(&self, _metadata: &dyn ResourceInterface) -> bool {
        true
    }

    fn is_fresh(&self, resource: &dyn ResourceInterface, timestamp: i64) -> Result<bool, Error> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((resource.class().to_owned(), timestamp));
        Ok(true)
    }
}

/// `$file.$suffix`.
fn with_suffix(file: &[u8], suffix: &str) -> Vec<u8> {
    [file, suffix.as_bytes()].concat()
}

fn file_resource(path: &[u8]) -> Result<Arc<dyn ResourceInterface>, Error> {
    Ok(Arc::new(FileResource::new(path)?))
}

#[test]
fn testCheckersReceiveTheMetadataTimestamp() -> TestResult {
    let files = set_up();
    let timestamp = time() - 100;
    let checker = Arc::new(TimestampChecker::default());
    let mut cache = ResourceCheckerConfigCache::new(
        &files.cache_file,
        [checker.clone() as Arc<dyn ResourceCheckerInterface>],
        Some(&files.meta_file),
    )
    .with_classes(classes());
    cache.write(
        b"cached",
        Some(&[Arc::new(ResourceStub::new()) as Arc<dyn ResourceInterface>]),
    )?;
    touch(&files.meta_file, Some(timestamp));

    assert!(cache.is_fresh()?);
    let calls = checker.0.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(
        *calls,
        [(common::cache::RESOURCE_STUB.to_owned(), timestamp)]
    );
    Ok(())
}

#[test]
fn testBuildDurationBackdatesOnlyMetadata() -> TestResult {
    for (clock_offset, check_before_build, custom_metadata) in provide_whole_second_build_clocks() {
        let files = set_up();
        let _clock = clock::mock(time() + clock_offset);
        let metadata = if custom_metadata {
            files.meta_file.clone()
        } else {
            with_suffix(&files.cache_file, ".meta")
        };
        let mut cache = ResourceCheckerConfigCache::new(
            &files.cache_file,
            [MockChecker::stub() as Arc<dyn ResourceCheckerInterface>],
            Some(&metadata),
        );
        if check_before_build {
            unlink(&files.cache_file);
            clock::sleep(20);
            assert!(!cache.is_fresh()?);
        }
        clock::sleep(10);
        cache.write(b"cached", Some(&[]))?;

        let restored_write_time = filemtime(&metadata) + 10;
        assert!(restored_write_time >= filemtime(&files.cache_file));
        assert!(restored_write_time <= filemtime(&with_suffix(&metadata, ".json")));
        assert_eq!(b"cached".to_vec(), read(&files.cache_file));
    }
    Ok(())
}

fn provide_whole_second_build_clocks() -> Vec<(i64, bool, bool)> {
    let mut clocks = Vec::new();
    for clock_offset in [-30, 0, 30] {
        for check_before_build in [false, true] {
            for custom_metadata in [false, true] {
                clocks.push((clock_offset, check_before_build, custom_metadata));
            }
        }
    }
    clocks
}

#[test]
fn testAFreshCheckRestartsTheBuildBoundary() -> TestResult {
    let files = set_up();
    let _clock = clock::mock(time());
    let mut cache = cache(&files.cache_file, vec![MockChecker::stub()]);
    cache.write(b"first", Some(&[]))?;
    clock::sleep(20);
    assert!(cache.is_fresh()?);
    clock::sleep(10);
    cache.write(b"second", Some(&[]))?;

    let restored_write_time = filemtime(&with_suffix(&files.cache_file, ".meta")) + 10;
    assert!(restored_write_time >= filemtime(&files.cache_file));
    assert!(restored_write_time <= filemtime(&with_suffix(&files.cache_file, ".meta.json")));
    Ok(())
}

#[test]
fn testWritingWithoutMetadataDoesNotBackdateExistingMetadata() -> TestResult {
    let files = set_up();
    let _clock = clock::mock(time());
    let mut cache = cache(&files.cache_file, vec![MockChecker::stub()]);
    cache.write(b"first", Some(&[]))?;
    let meta_file = with_suffix(&files.cache_file, ".meta");
    let timestamp = filemtime(&meta_file);
    clock::sleep(10);
    cache.write(b"second", None)?;

    assert_eq!(timestamp, filemtime(&meta_file));
    Ok(())
}

#[test]
fn testAnUnchangedGeneratedFileNeedsOnlyOneCorrectiveBuild() -> TestResult {
    let _lock = common::cache::checker_cache_lock();
    SelfCheckingResourceChecker::clear_cache();
    let files = set_up();
    let resource_file = files.dir.join("/config_generated");
    // Start the build in the past, so that the mocked clock matches the filesystem one when the resource is generated
    let _clock = clock::mock(time() - 10);
    let mut cache = cache(
        &files.cache_file,
        vec![Arc::new(SelfCheckingResourceChecker::new())],
    );
    clock::sleep(10);
    std::fs::write(os(&resource_file), "generated")?;

    cache.write(b"first", Some(&[file_resource(&resource_file)?]))?;
    assert!(filemtime(&with_suffix(&files.cache_file, ".meta")) < filemtime(&resource_file));
    assert!(!cache.is_fresh()?);

    cache.write(b"second", Some(&[file_resource(&resource_file)?]))?;
    assert!(cache.is_fresh()?);
    Ok(())
}

#[test]
fn testIsNotFreshWhenResourceIsModifiedInSameSecondAfterBeingLoaded() -> TestResult {
    let _lock = common::cache::checker_cache_lock();
    SelfCheckingResourceChecker::clear_cache();
    let files = set_up();
    let resource_file = files.dir.join("/config_resource");
    touch(&resource_file, Some(time() - 10));
    let mut cache = cache(
        &files.cache_file,
        vec![Arc::new(SelfCheckingResourceChecker::new())],
    );
    cache.write(b"", Some(&[file_resource(&resource_file)?]))?;

    let time = filemtime(&files.cache_file);
    touch(&resource_file, Some(time));
    assert!(!cache.is_fresh()?);

    touch(&files.cache_file, Some(time + 1));
    assert!(!cache.is_fresh()?);

    touch(&with_suffix(&files.cache_file, ".meta"), Some(time + 1));
    assert!(cache.is_fresh()?);
    Ok(())
}

#[test]
fn testIsFreshWhenResourceIsWrittenInSameSecondBeforeBeingLoaded() -> TestResult {
    let _lock = common::cache::checker_cache_lock();
    SelfCheckingResourceChecker::clear_cache();
    let files = set_up();
    let _clock = clock::mock(time());
    let resource_file = files.dir.join("/config_resource");
    touch(&resource_file, None);
    let mut cache = cache(
        &files.cache_file,
        vec![Arc::new(SelfCheckingResourceChecker::new())],
    );
    cache.write(b"", Some(&[file_resource(&resource_file)?]))?;

    touch(&files.cache_file, Some(filemtime(&resource_file)));
    assert!(cache.is_fresh()?);
    Ok(())
}

#[test]
fn testCacheIsNotFreshWhenMetaFileIsCorrupted() -> TestResult {
    let files = set_up();
    let mut cache = cache(&files.cache_file, vec![MockChecker::stub()]);
    let file = this_file("resource_checker_config_cache_test.rs");
    cache.write(b"foo", Some(&[file_resource(&file)?]))?;

    std::fs::write(os(&with_suffix(&files.cache_file, ".meta")), "a:1:{i:0;O:4")?;

    assert!(!cache.is_fresh()?);
    Ok(())
}

#[test]
fn testExceptionThrownWhileUnserializingMetaFileIsNotSwallowed() -> TestResult {
    let files = set_up();
    let mut cache = cache(&files.cache_file, vec![MockChecker::stub()]);
    cache.write(
        b"foo",
        Some(&[Arc::new(ResourceFailingOnUnserialize) as Arc<dyn ResourceInterface>]),
    )?;

    expect_exception(
        cache.is_fresh(),
        Class::UnexpectedValue,
        "Cannot unserialize.",
    );
    Ok(())
}

#[test]
fn testMetaFilesAreNotWrittenWithoutCheckers() -> TestResult {
    let files = set_up();
    let meta_file = with_suffix(&files.cache_file, ".meta");
    let json_file = with_suffix(&files.cache_file, ".meta.json");
    touch(&meta_file, None);
    touch(&json_file, None);

    let mut cache = ResourceCheckerConfigCache::new(&files.cache_file, std::iter::empty(), None);
    let file = this_file("resource_checker_config_cache_test.rs");
    cache.write(b"foo", Some(&[file_resource(&file)?]))?;

    assert!(!os(&meta_file).exists());
    assert!(!os(&json_file).exists());
    assert!(cache.is_fresh()?);
    Ok(())
}
