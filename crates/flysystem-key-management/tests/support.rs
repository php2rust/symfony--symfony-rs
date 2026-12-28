//! What the tests share.
//!
//! Upstream: none

use std::fmt::Debug;
use std::sync::Arc;

use php2rs_rustfony_flysystem_key_management::{FilesystemReader, ReadError};
use symfony_key_management::exception::{Result, is_a};

/// The stub of a `FilesystemReader` whose `read()` is a callback.
struct Stub<F>(F);

impl<F> FilesystemReader for Stub<F>
where
    F: Fn(&[u8]) -> Result<Vec<u8>, ReadError> + Send + Sync,
{
    fn read(&self, location: &[u8]) -> Result<Vec<u8>, ReadError> {
        (self.0)(location)
    }
}

/// `$reader->method('read')->willReturnCallback($read)`.
pub fn reader(
    read: impl Fn(&[u8]) -> Result<Vec<u8>, ReadError> + Send + Sync + 'static,
) -> Arc<dyn FilesystemReader> {
    Arc::new(Stub(read))
}

/// `expectException($class)` and `expectExceptionMessage($message)`.
#[track_caller]
pub fn assert_throws<T: Debug>(class: &str, message: &str, result: Result<T>) {
    let e = result.unwrap_err();
    let given = e.message.to_string_lossy();
    assert!(
        is_a(&e, class) && given.contains(message),
        "{class}: {message:?} expected, got {e:?}"
    );
}
