//! Port of FilesLoaderTest.php, with Tests/Fixtures/FilesLoader.php (the
//! loader that counts `getFileLoaderInstance()` calls and returns the
//! loader it was given) as the closure given to [`FilesLoader::new`].
//!
//! Upstream: symfony/validator Tests/Mapping/Loader/FilesLoaderTest.php Tests/Fixtures/FilesLoader.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
use php2rs_rustfony_validator::mapping::loader::{
    FilesLoader, LoaderInterface, StaticMethodLoader,
};

use crate::class_def::{declare_fixtures, fixture};
use crate::common::TestResult;

/// `getFilesLoader($loader)`: the loader and `getTimesCalled()`.
fn get_files_loader(loader: &Arc<dyn LoaderInterface>) -> (FilesLoader, usize) {
    let dir = env!("CARGO_MANIFEST_DIR");
    let files = [
        format!("{dir}/constraint-mapping.xml"),
        format!("{dir}/constraint-mapping.yaml"),
        format!("{dir}/constraint-mapping.test"),
        format!("{dir}/constraint-mapping.txt"),
    ];
    let mut times_called = 0;
    let files_loader = FilesLoader::new(&files, |_| {
        times_called += 1;
        Arc::clone(loader)
    });
    (files_loader, times_called)
}

#[test]
fn testCallsGetFileLoaderInstanceForeachPath() {
    let (_, times_called) =
        get_files_loader(&(Arc::new(StaticMethodLoader::default()) as Arc<dyn LoaderInterface>));
    assert_eq!(times_called, 4);
}

/// The `createMock(LoaderInterface::class)` of the test: counts the calls.
#[derive(Default)]
struct CountingLoader {
    calls: AtomicUsize,
}

impl LoaderInterface for CountingLoader {
    fn load_class_metadata(&self, _metadata: &mut ClassMetadata) -> Result<bool, Error> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(false)
    }
}

#[test]
fn testCallsActualFileLoaderForMetadata() -> TestResult {
    declare_fixtures();
    let file_loader = Arc::new(CountingLoader::default());
    let (loader, _) = get_files_loader(&(file_loader.clone() as Arc<dyn LoaderInterface>));
    loader.load_class_metadata(&mut ClassMetadata::new(&fixture("NestedAttribute\\Entity")))?;
    assert_eq!(file_loader.calls.load(Ordering::SeqCst), 4);
    Ok(())
}
