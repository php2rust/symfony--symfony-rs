//! Catalogue test fixtures; no upstream behaviour.
//!
//! Upstream: none
#![allow(dead_code)]
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_translation::{Class, LoaderInterface, MessageCatalogue};
pub type TestResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;
pub fn messages(pairs: &[(&str, &str)]) -> PhpArray {
    let mut a = PhpArray::new();
    for (k, v) in pairs {
        a.insert(Key::from_bytes(k.as_bytes()), Value::string(*v));
    }
    a
}
pub fn catalogue(pairs: &[(&str, PhpArray)]) -> MessageCatalogue {
    let mut a = PhpArray::new();
    for (k, v) in pairs {
        a.insert(Key::from_bytes(k.as_bytes()), Value::Array(v.clone()));
    }
    MessageCatalogue::new("en", a)
}
pub fn same_catalogue(expected: &MessageCatalogue, actual: &MessageCatalogue) {
    assert_eq!(expected.get_locale(), actual.get_locale());
    let e = expected.raw();
    let a = actual.raw();
    for (e, a) in [(e.0, a.0), (e.1, a.1), (e.2, a.2)] {
        assert!(
            phpunit_equals(&Value::Array(e.clone()), &Value::Array(a.clone())),
            "expected {e:?}, got {a:?}"
        );
    }
    assert_eq!(expected.get_resources().len(), actual.get_resources().len());
    assert!(actual.get_fallback_catalogue().is_none());
}

/// A file of tests/fixtures (upstream's Tests/Fixtures, copied).
pub fn fixture(name: &str) -> Vec<u8> {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR")).into_bytes()
}

/// A file of upstream's Tests/Fixtures in the fetched `upstream/` checkout
/// (the binary `.mo` files, which this repository does not hold); `None`,
/// with a note, when it is not fetched.
pub fn upstream_fixture(name: &str) -> Option<Vec<u8>> {
    let path = format!(
        "{}/../../upstream/symfony/translation/Tests/Fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::path::Path::new(&path).is_file() {
        Some(path.into_bytes())
    } else {
        eprintln!("skipped: {path} is not fetched (scripts/fetch-upstream.sh)");
        None
    }
}

/// `assertEquals([new FileResource($resource)], $catalogue->getResources())`.
pub fn assert_file_resource(catalogue: &MessageCatalogue, resource: &[u8]) {
    use symfony_config::resource::{FileResource, ResourceInterface, file_resource};
    let resources = catalogue.get_resources();
    assert_eq!(resources.len(), 1);
    assert_eq!(resources[0].class(), file_resource::CLASS);
    assert_eq!(
        resources[0].to_string(),
        FileResource::new(resource)
            .expect("FileResource")
            .to_string()
    );
}

/// The class of a loader's error.
pub fn load_error(
    loader: &dyn LoaderInterface,
    resource: &[u8],
) -> php2rs_rustfony_translation::Error {
    match loader.load(resource, b"en", b"domain1") {
        Ok(c) => panic!("expected an exception, got {c:?}"),
        Err(e) => e,
    }
}

/// `setUp()`/`tearDown()` of the translator tests: the default locale is
/// `en` during the test.
pub struct DefaultLocale {
    previous: String,
    _lock: php2rs_compatibility_tools::test_support::GlobalLock,
}

impl DefaultLocale {
    pub fn en() -> Self {
        let lock = php2rs_compatibility_tools::test_support::global_lock("intl-default-locale");
        let previous = php2rs_compatibility_tools::intl::Locale::get_default();
        php2rs_compatibility_tools::intl::Locale::set_default("en");
        Self {
            previous,
            _lock: lock,
        }
    }
}

impl Drop for DefaultLocale {
    fn drop(&mut self) {
        php2rs_compatibility_tools::intl::Locale::set_default(&self.previous);
    }
}

/// A temporary directory, removed on drop (`sys_get_temp_dir().'/sf_translation_'.uniqid()`).
pub struct TmpDir(pub std::path::PathBuf);

impl TmpDir {
    pub fn new(prefix: &str) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "{prefix}_{}_{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }

    pub fn bytes(&self) -> Vec<u8> {
        php2rs_compatibility_tools::value::path::from_path(&self.0)
    }
}

impl Drop for TmpDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `tempnam()` with these contents: the directory, which removes the file
/// when dropped, and the file's name.
pub fn resource_file(contents: &[u8]) -> (TmpDir, Vec<u8>) {
    let dir = TmpDir::new("translation");
    std::fs::create_dir_all(&dir.0).expect("mkdir()");
    let file = dir.0.join("resource");
    std::fs::write(&file, contents).expect("file_put_contents()");
    let name = php2rs_compatibility_tools::value::path::from_path(&file);
    (dir, name)
}

/// `$loader->load($resource, 'en')->all('messages')` of these contents.
pub fn load_contents(loader: &dyn LoaderInterface, contents: &[u8]) -> PhpArray {
    let (_dir, resource) = resource_file(contents);
    loader
        .load(&resource, b"en", b"messages")
        .expect("load")
        .all(Some(b"messages"))
}

/// `Unable to load file "%s".`, thrown for these contents.
pub fn assert_unable_to_load(loader: &dyn LoaderInterface, contents: &str) {
    let (_dir, resource) = resource_file(contents.as_bytes());
    let error = load_error(loader, &resource);
    assert_eq!(Class::InvalidResource, *error.class());
    assert_eq!(
        format!(
            "Unable to load file \"{}\".",
            String::from_utf8_lossy(&resource)
        ),
        String::from_utf8_lossy(error.get_message())
    );
}
