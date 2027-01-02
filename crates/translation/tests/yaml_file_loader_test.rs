//! YamlFileLoaderTest.php at symfony/translation v8.2.3. Names and
//! assertions are PHPUnit's; the fixtures are upstream's, copied to
//! tests/fixtures.
//!
//! Upstream: symfony/translation Tests/Loader/YamlFileLoaderTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_translation::loader::file_loader::{FileLoader, load_file};
use php2rs_rustfony_translation::{Class, Error, LoaderInterface, YamlFileLoader};

use crate::common::{assert_file_resource, fixture, load_error, messages, resource_file};

#[test]
fn testLoad() {
    let resource = fixture("resources.yml");
    let catalogue = YamlFileLoader::new()
        .load(&resource, b"en", b"domain1")
        .expect("load");
    assert_eq!(catalogue.all(Some(b"domain1")), messages(&[("foo", "bar")]));
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &resource);
}

#[test]
fn testLoadNonStringMessages() {
    let catalogue = YamlFileLoader::new()
        .load(&fixture("non-string.yml"), b"en", b"domain1")
        .expect("load");
    assert_eq!(
        catalogue.all(Some(b"domain1")),
        messages(&[("root.foo2", ""), ("root.bar", "bar")])
    );
}

#[test]
fn testLoadDoesNothingIfEmpty() {
    let resource = fixture("empty.yml");
    let catalogue = YamlFileLoader::new()
        .load(&resource, b"en", b"domain1")
        .expect("load");
    assert!(catalogue.all(Some(b"domain1")).is_empty());
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &resource);
}

#[test]
fn testLoadNonExistingResource() {
    let e = load_error(&YamlFileLoader::new(), &fixture("non-existing.yml"));
    assert_eq!(*e.class(), Class::NotFoundResource);
}

#[test]
fn testLoadThrowsAnExceptionIfFileNotLocal() {
    let e = load_error(&YamlFileLoader::new(), b"http://example.com/resources.yml");
    assert_eq!(*e.class(), Class::InvalidResource);
}

#[test]
fn testLoadThrowsAnExceptionIfNotAnArray() {
    let e = load_error(&YamlFileLoader::new(), &fixture("non-valid.yml"));
    assert_eq!(*e.class(), Class::InvalidResource);
}

#[test]
fn testFileIsTrackedBeforeItIsRead() {
    /// Writes the file again after it was read.
    struct RewritingLoader(YamlFileLoader);

    impl FileLoader for RewritingLoader {
        fn load_resource(&self, resource: &[u8], path: &Path) -> Result<Value, Error> {
            let messages = self.0.load_resource(resource, path)?;
            std::fs::write(path, "key: v2").expect("file_put_contents()");
            Ok(messages)
        }
    }

    let (_dir, path) = resource_file(b"key: v1");
    let loader = RewritingLoader(YamlFileLoader::new());

    let catalogue = load_file(&loader, &path, b"en", b"messages").expect("load");

    assert_eq!(b"v1", catalogue.get(b"key", b"messages").as_bytes());
    let modified =
        std::fs::metadata(php2rs_compatibility_tools::value::path::to_path(&path).expect("a path"))
            .and_then(|file| file.modified())
            .expect("filemtime()")
            .duration_since(std::time::UNIX_EPOCH)
            .expect("a time after 1970")
            .as_secs();
    let resources = catalogue.get_resources();
    let resource = resources[0]
        .as_self_checking()
        .expect("a self-checking resource");
    assert!(
        !resource
            .is_fresh(i64::try_from(modified).expect("a timestamp"))
            .expect("is fresh")
    );
}
